#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""gitpr-1211 gh 와 PR 의 한살이 시험.  python3 tests/gitpr_1211_test.py
가짜 gh(tests/fake_gh.py)와 임시 git 저장소만 쓴다. 'GitHub' 주소는 pushInsteadOf 로 임시 bare 저장소에 올라간다."""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import _kit  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="gitpr-"))
DATA, PORT = T + "/data", _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
GHD = T + "/ghdata"
for d in (DATA, T + "/Work", T + "/home", GHD, T + "/sites"):
    os.makedirs(d)
json.dump({}, open(DATA + "/config.json", "w"))
for name, body in (("claude", '#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE)),
                   ("gh", '#!/bin/sh\nexec "%s" "%s/fake_gh.py" "$@"\n' % (sys.executable, HERE))):
    with open(T + "/" + name, "w") as f:
        f.write(body)
    os.chmod(T + "/" + name, 0o755)
G = dict(GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t", HOME=T + "/home")
env = dict(os.environ, HOME=T + "/home", HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_WORK_DIR=T + "/Work",
           HUB_PORT=str(PORT), HUB_CLAUDE=T + "/claude", HUB_CODEX=T + "/none", HUB_AGY=T + "/none", HUB_GH=T + "/gh",
           FAKE_GH_DIR=GHD, HUB_SITE_ROOT=T + "/sites", HUB_GITPR_TICK="1",
           HUB_PROBE="0", HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0", HUB_AWAKE="0", HUB_RAM_GATE="0",
           PLOP_LINK_OFF="1", PYTHONDONTWRITEBYTECODE="1", **{k: v for k, v in G.items() if k != "HOME"})
for k in ("HUB_PARALLEL", "PLOP_INSIDE"):
    env.pop(k, None)
os.environ.update(FAKE_GH_DIR=GHD, HUB_DATA=DATA, HUB_SITE_ROOT=T + "/sites")
bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:900]), flush=True)
    if not ok:
        bad.append(name)


def sh(*cmd, cwd=None):
    r = subprocess.run(list(cmd), cwd=cwd, capture_output=True, text=True, env=dict(os.environ, **G))
    assert r.returncode == 0, (cmd, r.stderr)
    return r.stdout.strip()


def gh_state(**kw):
    json.dump(kw, open(GHD + "/state.json", "w"))


def gh_calls():
    try:
        return [json.loads(l) for l in open(GHD + "/calls.jsonl")]
    except OSError:
        return []


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=40):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.3)
    return None


def repo(name, url):
    """bare 저장소 + 원본 클론(주소는 url 로 보이고 올리기는 bare 로)."""
    bare, origin = T + "/%s.git" % name, T + "/" + name
    sh("git", "init", "-q", "--bare", "-b", "main", bare)
    sh("git", "init", "-q", "-b", "main", origin)
    open(origin + "/a.txt", "w").write("하나\n")
    sh("git", "add", "-A", cwd=origin)
    sh("git", "commit", "-q", "-m", "처음", cwd=origin)
    sh("git", "remote", "add", "origin", url, cwd=origin)
    sh("git", "config", "url.%s.pushInsteadOf" % bare, url, cwd=origin)
    sh("git", "config", "url.%s.insteadOf" % bare, url + "-fetch", cwd=origin)
    sh("git", "push", "-q", "origin", "main", cwd=origin)
    return origin, bare


def site(jid, origin, name):
    wt = T + "/sites/%d/%s" % (jid, name)
    br = "plop-%d" % jid
    sh("git", "-C", origin, "worktree", "add", "-q", "-b", br, wt)
    open(wt + "/a.txt", "a").write("둘 #%d\n" % jid)
    sh("git", "add", "-A", cwd=wt)
    sh("git", "commit", "-q", "-m", "plop #%d" % jid, cwd=wt)
    base = sh("git", "-C", origin, "rev-parse", "main")
    return {"name": name, "origin": origin, "dir": wt, "branch": br, "base_branch": "main", "base": base,
            "state": "open", "kind": "git", "opened": time.time(), "rounds": []}


def put_sites(jid, ss):
    os.makedirs(DATA + "/site", exist_ok=True)
    json.dump({"job": jid, "sites": ss, "hub": []}, open(DATA + "/site/%d.json" % jid, "w"))


def rec(jid):
    return json.load(open(DATA + "/site/%d.json" % jid))


def db(sql, args=()):
    c = sqlite3.connect(DATA + "/hub.db")
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(sql, args)]
    finally:
        c.close()


def job_done(text):
    c, d = call("/capture", {"text": text, "mode": "task"})
    jid = d["parts"][0]["id"]
    ok = wait_for(lambda: call("/jobs/%d" % jid)[1]["job"]["status"] == "done", 90)
    return jid if ok else None


# ---- 0) 서버 없이: gh 상태·규칙·요청 주소·커밋 본문
import gitpr  # noqa: E402
os.environ["HUB_GH"] = T + "/none"
check("gh 없으면 install", gitpr.gh_check()["state"] == "install")
os.environ["HUB_GH"] = T + "/gh"
gh_state(auth=False)
check("로그인 안 됐으면 login", gitpr.gh_check()["state"] == "login")
gh_state()
check("되면 ready·user", gitpr.gh_check() == {"state": "ready", "user": "me"})
check("한도 한 줄", gitpr.rate_line().startswith("남은 한도 4,987/5,000"), gitpr.rate_line())
r = {"host": "gitlab.com", "path": "me/lab", "url": ""}
check("GitLab 합쳐 달라는 요청 주소", gitpr.request_url(r, "main", "plop-3").startswith("https://gitlab.com/me/lab/-/merge_requests/new?"))
check("Bitbucket 주소", "pull-requests/new?source=plop-3" in gitpr.request_url({"host": "bitbucket.org", "path": "me/b"}, "main", "plop-3"))
check("모르는 곳은 빈 주소", gitpr.request_url({"host": "git.example.com", "path": "x"}, "main", "b") == "")
check("검사 묶기", gitpr._checks([]) == "none" and gitpr._checks([{"conclusion": "SUCCESS"}]) == "pass"
      and gitpr._checks([{"status": "IN_PROGRESS"}]) == "running" and gitpr._checks([{"conclusion": "SUCCESS"}, {"conclusion": "FAILURE"}]) == "fail")


class FakeSrv:
    ROUTES = []


class FakeStore:
    def q(self, sql, a=()):
        return [{"thread": 5, "project": "앱"}]


gitpr.SRV = FakeSrv
check("규칙 주소 없으면 ask", gitpr.pr_rule(FakeStore(), 1) == "ask")
FakeSrv.ROUTES = [(r"/project/([^/]+)/rules", "GET", lambda h, qs, p: {"pr": "never"})]
check("규칙 pr never", gitpr.pr_rule(FakeStore(), 1) == "never")
FakeSrv.ROUTES = [(r"/project/([^/]+)/rules", "GET", lambda h, qs, p: {"rules": {"pr": "ask"}})]
check("규칙 rules.pr ask", gitpr.pr_rule(FakeStore(), 1) == "ask")
import worksite  # noqa: E402
if hasattr(worksite, "COMMIT_BODY"):
    o, _ = repo("cb", "https://github.com/me/cb.git")
    s = {"dir": o}
    open(o + "/b.txt", "w").write("x")
    worksite.COMMIT_BODY = lambda j: "달라진 것: b.txt 를 더했어요"
    worksite._commit_site(s, 9, "본문 시험")
    worksite.COMMIT_BODY = None
    check("커밋 본문에 결과 요약", "달라진 것: b.txt" in sh("git", "-C", o, "log", "-1", "--format=%B"))
else:
    check("worksite.COMMIT_BODY 자리", False, "앵커가 안 들어감")

gh_state()
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "w"))
srv.stdout.readline()
try:
    # ---- 1) gh 상태·설치·로그인
    c, d = call("/gh")
    check("GET /gh", c == 200 and d["state"] == "ready" and d["user"] == "me" and "4,987" in d["rate"], d)
    check("setup confirm 없으면 400", call("/gh/setup", {"action": "login"})[0] == 400)
    c, d = call("/gh/setup", {"action": "login", "confirm": True})
    check("login 기기 코드·주소", c == 200 and d.get("code") == "ABCD-1234" and d["url"].startswith("https://github.com/login/device"), d)
    c, d = call("/gh/setup", {"action": "install", "confirm": True})
    check("이미 있으면 설치 안 함", c == 200 and d["started"] is False, d)
    check("모르는 action 400", call("/gh/setup", {"action": "x", "confirm": True})[0] == 400)
    c, st = call("/state")
    check("state.tools.gh", (st.get("tools") or {}).get("gh", {}).get("state") in ("ready", "install", "login"), st.get("tools"))

    # ---- 2) PR 만들기: 포크 → 고르기 → 만들기·자동 합치기
    j1 = job_done("앱 a.txt 고치기")
    check("일 하나 끝남", j1)
    app, bare = repo("app", "https://github.com/me/app.git")
    put_sites(j1, [site(j1, app, "app")])
    check("PR confirm 없으면 400", call("/site/%d/pr" % j1, {})[0] == 400)
    gh_state(fork=True)
    c, d = call("/site/%d/pr" % j1, {"confirm": True})
    check("포크면 409 + 묻기", c == 409 and d.get("ask") == "원본 저장소로 낼까요?" and d.get("parent") == "up/app", d)
    gh_state(fork=True)
    open(GHD + "/calls.jsonl", "w").close()
    c, d = call("/site/%d/pr" % j1, {"confirm": True, "to": "parent", "draft": True, "auto": True, "title": "내 제목"})
    cr = next((x for x in gh_calls() if x[:2] == ["pr", "create"]), [])
    check("원본에 내기", c == 200 and d["made"] and d["number"] == 7 and cr[cr.index("--repo") + 1] == "up/app"
          and cr[cr.index("--head") + 1] == "me:plop-%d" % j1 and "--draft" in cr and cr[cr.index("--title") + 1] == "내 제목", (d, cr))
    check("본문은 결과 요약 + 바뀐 파일", "plop 일 #%d" % j1 in cr[cr.index("--body") + 1] and "a.txt" in cr[cr.index("--body") + 1], cr)
    check("자동 합치기 --auto --squash", any(x[:2] == ["pr", "merge"] and "--auto" in x and "--squash" in x for x in gh_calls()) and d["prs"][0].get("auto"), gh_calls())
    check("가지가 올라감", "plop-%d" % j1 in sh("git", "--git-dir", bare, "branch"))
    r1 = rec(j1)["sites"][0]
    check("자리에 PR 기록", r1.get("pr_number") == 7 and r1.get("pr_repo") == "up/app", r1)
    # 같은 일은 내 포크에서 지켜보게 바꿔 둔다(가짜 gh 는 저장소를 가리지 않음)
    gh_state(checks=[{"status": "IN_PROGRESS"}])

    # ---- 3) PR 보기·다루기
    c, d = call("/site/%d/pr" % j1)
    check("GET PR 꼴", c == 200 and d["state"] == "open" and d["checks"] == "running" and d["review"] == "none" and d["mergeable"] is True
          and isinstance(d["prs"], list), d)
    c, st = call("/state")
    x = next((dd.get("x") for dd in st.get("done") or [] if dd.get("id") == j1), None)
    check("state.done[].x.pr", isinstance(x, dict) and x.get("pr") == {"number": 7, "state": "open", "checks": "running"}, x)
    check("합치기 confirm 없으면 400", call("/site/%d/pr/merge" % j1, {})[0] == 400)
    check("닫기 confirm 없으면 400", call("/site/%d/pr/close" % j1, {})[0] == 400)
    c, d = call("/site/%d/pr/ready" % j1, {})
    check("ready", c == 200 and d["ok"] and any(x[:2] == ["pr", "ready"] for x in gh_calls()), d)
    c, d = call("/site/%d/pr/edit" % j1, {"title": "새 제목", "reviewers": ["kim"], "labels": ["plop"]})
    ed = next((x for x in gh_calls() if x[:2] == ["pr", "edit"]), [])
    check("edit", c == 200 and "새 제목" in ed and "kim" in ed and "plop" in ed, ed)
    check("edit 빈 것 400", call("/site/%d/pr/edit" % j1, {})[0] == 400)
    c, d = call("/site/%d/pr/comments" % j1)
    kinds = sorted({x["kind"] for x in d.get("comments") or []})
    check("댓글 읽기(댓글·줄 댓글)", c == 200 and "comment" in kinds and "line" in kinds, d)
    c, d = call("/site/%d/pr/comment" % j1, {"body": "확인했어요", "path": "a.txt", "line": 2, "confirm": True})
    lc = next((x for x in gh_calls() if x[:1] == ["api"] and "-f" in x), [])
    check("줄 댓글", c == 200 and "path=a.txt" in lc and "line=2" in lc and "commit_id=abc123def456" in lc, lc)
    c, d = call("/site/%d/pr/comment" % j1, {"body": "그냥 댓글", "confirm": True})
    check("댓글", c == 200 and any(x[:2] == ["pr", "comment"] for x in gh_calls()), d)
    c, d = call("/site/%d/pr/rerun" % j1, {})
    check("rerun → gh run rerun --failed", c == 200 and any(x[:3] == ["run", "rerun", "99"] and "--failed" in x for x in gh_calls()), d)
    check("PR 없는 일 404", call("/site/99999/pr")[0] == 404)

    # ---- 4) 지켜보기: 기준 → 실패 카드 → 고치기 → 리뷰 카드 → 통과 → 합쳐짐
    tid = db("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", (j1,))
    tid = tid[0]["thread"] if tid else None
    check("일의 줄", tid)
    sites = rec(j1)
    sites["sites"][0]["pr_last"] = None
    json.dump(sites, open(DATA + "/site/%d.json" % j1, "w"))
    check("처음 볼 땐 기준만", wait_for(lambda: any("기준" in i["why"] for i in call("/signals/log")[1]["items"]), 20), call("/signals/log")[1])
    check("새 기준을 잡음", wait_for(lambda: rec(j1)["sites"][0].get("pr_last"), 20))   # 기준을 잡은 뒤에 실패로 바꿔야 바뀜으로 보임
    gh_state(checks=[{"conclusion": "FAILURE", "name": "build"}], head="ffff0001")
    card = wait_for(lambda: db("SELECT * FROM signals WHERE title='검사가 실패했어요'"), 20)
    check("검사 실패 카드", card and card[0]["thread"] == tid and "FAIL: test_add" in card[0]["text"],
          (card, call("/signals/log")[1]["items"][:6], rec(j1)["sites"][0].get("pr_last")))
    c, ib = call("/inbox")
    me = next((t for t in ib.get("me") or [] if t.get("id") == tid), {})
    labels = [a["label"] for a in ((me.get("need") or {}).get("acts") or [])]
    check("카드 단추 고치기·다시 돌려 보기", labels[:2] == ["고치기", "다시 돌려 보기"], me.get("need"))
    c, d = call("/signals/%d/go" % card[0]["id"], {})
    check("고치기 → 같은 일에 이어 맡김", c == 200 and d.get("job") == j1, d)
    check("실패 로그가 지시에", "FAIL: test_add" in (db("SELECT followup FROM jobs WHERE id=?", (j1,))[0]["followup"] or ""))
    wait_for(lambda: call("/jobs/%d" % j1)[1]["job"]["status"] == "done", 90)
    gh_state(checks=[{"conclusion": "FAILURE"}], head="ffff0001", reviews=["변수 이름을 바꿔 주세요"])
    rc = wait_for(lambda: db("SELECT * FROM signals WHERE title='리뷰가 달렸어요'"), 20)
    check("리뷰 카드", rc and "변수 이름을 바꿔 주세요" in rc[0]["text"], rc)
    # 줄의 내 차례는 그 일의 다른 확인(가짜 claude 의 '끝까지 못 감' 등)이 먼저일 수 있어 카드 꼴은 직접 본다
    nd = gitpr._need_of(lambda r: None, rc[0]) if rc else {}
    check("리뷰 단추 반영하기", [a["label"] for a in (nd or {}).get("acts") or []][:1] == ["반영하기"], nd)
    call("/signals/%d/skip" % rc[0]["id"], {})
    gh_state(checks=[{"conclusion": "SUCCESS"}], head="ffff0002", reviews=["변수 이름을 바꿔 주세요"])
    talk = lambda w: db("SELECT text FROM talk WHERE text LIKE ?", ("%" + w + "%",))
    check("통과 한 줄", wait_for(lambda: talk("검사를 통과했어요"), 20))
    # 고친 일이 가지에 새 커밋을 남기면 올린다
    wt = rec(j1)["sites"][0]["dir"]
    open(wt + "/a.txt", "a").write("셋\n")
    sh("git", "add", "-A", cwd=wt)
    sh("git", "commit", "-q", "-m", "고침", cwd=wt)
    head = sh("git", "-C", wt, "rev-parse", "HEAD")
    check("새 커밋을 올림", wait_for(lambda: head in sh("git", "--git-dir", bare, "rev-parse", "plop-%d" % j1), 20))
    gh_state(state="MERGED", checks=[{"conclusion": "SUCCESS"}], reviews=["변수 이름을 바꿔 주세요"])
    check("합쳐졌어요 한 줄", wait_for(lambda: talk("합쳐졌어요"), 20))
    check("작업 자리 치움", wait_for(lambda: not os.path.isdir(wt), 10), wt)
    c, d = call("/signals/log")
    check("GET /signals/log", c == 200 and len(d["items"]) <= 200 and any(i["source"] == "github" for i in d["items"]), d)

    # ---- 5) 실패하면 한 번만 고쳐 줘 · GitLab · 자리 여럿
    j2 = job_done("앱 두 번째")
    gh_state(create_fail=True)
    lab, _ = repo("lab", "https://gitlab.com/me/lab.git")
    app2, _ = repo("app2", "https://github.com/me/app2.git")
    put_sites(j2, [site(j2, app2, "app2"), site(j2, lab, "lab")])
    c, d = call("/site/%d/pr" % j2, {"confirm": True})
    prs = d.get("prs") or []
    check("자리마다 PR", c == 200 and len(prs) == 2, d)
    gl = next((p for p in prs if p["site"] == "lab"), {})
    check("GitLab 은 요청 주소만", gl.get("ok") and gl.get("made") is False and "merge_requests/new" in gl.get("url", ""), gl)
    gp = next((p for p in prs if p["site"] == "app2"), {})
    check("만들기 실패 → 고쳐 줘 한 번", gp.get("ok") is False and gp.get("fix_job") is True, gp)
    check("같은 일이 다시 줄에", db("SELECT status FROM jobs WHERE id=?", (j2,))[0]["status"] in ("queued", "running", "planning", "done"))
    wait_for(lambda: call("/jobs/%d" % j2)[1]["job"]["status"] == "done", 90)
    c, d = call("/site/%d/pr" % j2, {"confirm": True})
    gp = next((p for p in d.get("prs") or [] if p["site"] == "app2"), {})
    check("두 번째 실패는 되풀이 안 함", gp.get("fix_job") is False, gp)
    check("자리 없는 일 409", call("/site/99999/pr", {"confirm": True})[0] == 409)
finally:
    srv.terminate()
    try:
        srv.wait(10)
    except Exception:
        srv.kill()

print("\n%d개 실패" % len(bad) if bad else "\n모두 통과")
sys.exit(1 if bad else 0)
