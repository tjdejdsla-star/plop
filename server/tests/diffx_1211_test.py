import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import _kit  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="diffx-"))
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
           FAKE_GH_DIR=GHD, HUB_SITE_ROOT=T + "/sites", HUB_GITPR_WATCH="0", HUB_DIFFX_TICK="1",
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



def thread_of(jid):
    r = db("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", (jid,))
    return r[0]["thread"] if r else None


def commit(d, rel, text, msg, mode="w"):
    os.makedirs(os.path.dirname(os.path.join(d, rel)) or d, exist_ok=True)
    with open(os.path.join(d, rel), mode + ("b" if isinstance(text, bytes) else "")) as f:
        f.write(text)
    sh("git", "add", "-A", cwd=d)
    sh("git", "commit", "-q", "-m", msg, cwd=d)


def delete(path):
    req = urllib.request.Request(BASE + path, data=b"{}", headers={"Content-Type": "application/json"}, method="DELETE")
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.status, json.loads(r.read())


# ---- 0) 서버 없이: 파일 꼴·나무·많을 때·키 이름·말 알아듣기·이슈 신호
os.environ["HUB_GH"] = T + "/gh"
import diffx  # noqa: E402
check("꼴 나누기", [diffx.kind_of(p) for p in ("a.png", "b.csv", "c.py", "d.md", "e.pdf")] == ["image", "table", "code", "text", "binary"])
o = diffx.decorate({"files": [{"site": "s", "path": "src/a.py", "add": 3, "del": 1, "binary": False},
                              {"site": "s", "path": "src/b.py", "add": 4000, "del": 0, "binary": False},
                              {"site": "s", "path": "img/logo.png", "add": 0, "del": 0, "binary": True},
                              {"site": "s", "path": "tests/test_a.py", "add": 5, "del": 0, "binary": False},
                              {"site": "s", "path": "package-lock.json", "add": 9, "del": 0, "binary": False}], "sites": []})
f = {x["path"]: x for x in o["files"]}
check("hard: 글 아닌 파일·너무 긴 파일", f["img/logo.png"].get("hard") and f["src/b.py"].get("hard") and not f["src/a.py"].get("hard")
      and f["img/logo.png"]["say"].startswith("보기 어려운 파일"), f)
check("시험·생성 표시", f["tests/test_a.py"]["test"] and f["package-lock.json"]["gen"] and not f["src/a.py"]["test"])
t = {x["dir"]: x for x in o["tree"]}
check("폴더 나무", t["src"]["files"] == 2 and t["src"]["add"] == 4003 and t["."]["files"] == 1, o["tree"])
check("200개 이하는 warn 없음", "warn" not in o)
many = diffx.decorate({"files": [{"site": "s", "path": "f%d.txt" % i, "add": 1, "del": 0} for i in range(201)], "sites": []})
check("200개 넘으면 warn", "201개" in many.get("warn", ""), many.get("warn"))
ed = T + "/envtest"
os.makedirs(ed)
open(ed + "/.env.example", "w").write("# 보기\nAPI_TOKEN=\nexport MAP_KEY=abc\nPLOP_T_HAVE=1\n")
open(ed + "/.env", "w").write("API_TOKEN=secret-value-123\n")
os.environ["PLOP_T_HAVE"] = "x"
check("빠진 키 이름만", diffx.missing_keys(ed) == ["MAP_KEY"], diffx.missing_keys(ed))
po = T + "/keysorigin"   # diffx-plain-keys
os.makedirs(po)
json.dump({"keys": ["PLOP_T_RULE"]}, open(po + "/plop.json", "w"))
check("규칙 keys 가 있으면 그것만", diffx.missing_keys(ed, po) == ["PLOP_T_RULE"], diffx.missing_keys(ed, po))
check("값은 안 돌려줌", "secret" not in json.dumps(sorted(diffx.env_names(ed + "/.env"))))
check("설명 말 알아듣기", all(diffx.ASK_DIFF.search(x) and diffx.ASK_SAY.search(x) for x in
                          ("무엇이 바뀌었는지 설명해 줘", "뭐가 바뀐 건지 알려 줘", "어디를 고쳤는지 설명해줘"))
      and not (diffx.ASK_DIFF.search("버튼 색 바꿔 줘") and diffx.ASK_SAY.search("버튼 색 바꿔 줘")))
rt = diffx.redo_text({"dir": "/s/1", "base_branch": "main"}, ["a.txt"])
check("다시 맡기기 지시", "git merge main" in rt and "a.txt" in rt and "/s/1" in rt, rt)
nt = diffx.notes_text([{"at": {"kind": "line", "path": "a.txt", "line": 2}, "say": "짧게"}, {"at": {"kind": "shot", "x": 1, "y": 2}, "say": "크다"}])
check("메모 지시 줄", "1. [a.txt 2줄] 짧게" in nt and "2. [화면 (1, 2)] 크다" in nt, nt)
import signals  # noqa: E402
fired, real_fire = [], signals.fire
signals.fire = lambda store, *a, **k: fired.append((a, k))


class KV:
    def __init__(self):
        self.d = {}

    def get(self, k, default=None):
        return self.d.get(k, default)

    def set(self, k, v):
        self.d[k] = v


kv, U1, U2 = KV(), "https://github.com/me/app/issues/1", "https://github.com/me/app/issues/2"
gh_state(issues=[U1])
diffx.tick_issues(kv, {})
check("이슈 신호 처음은 기준만", fired == [])
gh_state(issues=[U1, U2])
diffx.tick_issues(kv, {})
check("새 이슈만 맡길까요", len(fired) == 1 and fired[0][0][1] == "gh-issue:" + U2 and "맡길까요" in fired[0][0][3], fired)
signals.fire = real_fire

gh_state()
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "w"))
srv.stdout.readline()
try:
    c, d = call("/signals")
    check("github_issues 줄은 GitHub 줄(내게 배정)에 합쳐 따로 안 보임(tidyauto-1217)",
          "github_issues" not in json.dumps(d.get("sources"), ensure_ascii=False) and any(x.get("id") == "github" for x in d.get("sources") or []), str(d)[:300])

    # ---- 1) 바뀐 것 꾸미기
    j1 = job_done("앱 a.txt 고치기")
    check("일 하나 끝남", j1)
    app, bare = repo("app", "https://github.com/me/app.git")
    s1 = site(j1, app, "app")
    commit(s1["dir"], "tests/test_a.py", "a\nb\nc\n", "plop #%d 시험" % j1)
    commit(s1["dir"], "package-lock.json", "{\n}\n", "plop #%d 잠금" % j1)
    commit(s1["dir"], "logo.png", b"\x89PNG\x00\x01\x02", "plop #%d 그림" % j1)
    put_sites(j1, [s1])
    c, d = call("/jobs/%d/diff" % j1)
    k = {x["path"]: x for x in d.get("files") or []}
    check("diff 에 kind·hard·tree", c == 200 and k["a.txt"]["kind"] == "text" and k["logo.png"]["kind"] == "image"
          and k["logo.png"].get("hard") and d.get("tree"), d)
    c, st = call("/state")
    x1 = [x for x in st.get("done") or [] if x.get("id") == j1]
    check("state x.test_add·gen_add", x1 and x1[0].get("x", {}).get("test_add") == 3 and x1[0]["x"].get("gen_add") == 2,
          x1[0].get("x") if x1 else st.get("done"))

    # ---- 2) 쉬운 말 설명·줄에서 묻기
    c, d = call("/jobs/%d/explain" % j1, {})
    check("explain 글", c == 200 and d.get("text") and d["cached"] is False, d)
    c, d2 = call("/jobs/%d/explain" % j1, {})
    check("두 번째는 저장된 것", c == 200 and d2["cached"] is True and d2["text"] == d["text"], d2)
    check("자리 없는 일 404", call("/jobs/99999/explain", {})[0] == 404)
    tid = thread_of(j1)
    c, d = call("/capture", {"text": "무엇이 바뀌었는지 설명해 줘", "thread": tid})
    check("줄에서 물으면 일 안 만듦", c == 200 and d.get("explain", {}).get("job") == j1 and d["parts"] == [], d)
    rid = d.get("talk", {}).get("reply_id")
    got = wait_for(lambda: (db("SELECT text, done FROM talk WHERE id=?", (rid,)) or [{}])[0].get("done") == 1, 30)
    row = db("SELECT text FROM talk WHERE id=?", (rid,))
    check("설명 말풍선 채워짐", got and row and row[0]["text"] != "바뀐 것을 살펴보고 있어요.", row)

    # ---- 3) 겹침 보이기·풀기
    commit(app, "a.txt", "하나\n원본 쪽 줄\n", "원본에서 바꿈")
    c, d = call("/site/%d" % j1)
    check("GET /site/N conflicts", c == 200 and d.get("conflicts") == ["a.txt"], d.get("conflicts"))
    check("choice 틀리면 400", call("/site/%d/resolve" % j1, {"choice": "x"})[0] == 400)
    c, d = call("/site/%d/resolve" % j1, {"choice": "theirs"})
    check("theirs = 일 쪽으로 합침", c == 200 and d["ok"] and "둘 #%d" % j1 in open(app + "/a.txt").read(), (d, open(app + "/a.txt").read()))
    check("합친 뒤 conflicts 비었음", call("/site/%d" % j1)[1].get("conflicts") == [])

    # ---- 4) 누가 바꿨나
    c, d = call("/site/blame?path=%s&line=2" % urllib.request.quote(app + "/a.txt"))
    check("blame → 일 번호", c == 200 and d and d["job"] == j1, d)
    c, d = call("/site/blame?path=%s&line=1" % urllib.request.quote(app + "/a.txt"))
    check("plop 커밋 아니면 null", c == 200 and d is None, d)
    check("blame line 없으면 400", call("/site/blame?path=x")[0] == 400)

    # ---- 5) 파일 하나 되돌리기(합친 뒤)
    check("revert confirm 없으면 400", call("/site/%d/revert-file" % j1, {"path": "a.txt"})[0] == 400)
    c, d = call("/site/%d/revert-file" % j1, {"path": "a.txt", "confirm": True})
    check("합친 뒤 되돌림 커밋", c == 200 and d["how"] == "commit" and open(app + "/a.txt").read() == "하나\n원본 쪽 줄\n", (d, open(app + "/a.txt").read()))
    check("다른 파일은 그대로", os.path.exists(app + "/tests/test_a.py"))
    check("안 바꾼 파일 404", call("/site/%d/revert-file" % j1, {"path": "zzz.txt", "confirm": True})[0] == 404)

    # ---- 6) 겹침 mine·redo, 합치기 전 되돌리기
    j2 = job_done("앱 둘째")
    s2 = site(j2, app, "app")
    commit(s2["dir"], "new.txt", "새 파일\n", "plop #%d 새" % j2)
    put_sites(j2, [s2])
    c, d = call("/site/%d/revert-file" % j2, {"path": "new.txt", "confirm": True})
    check("합치기 전 자리에서 되돌림", c == 200 and d["how"] == "site" and not os.path.exists(s2["dir"] + "/new.txt"), d)
    commit(app, "a.txt", "하나\n원본 둘째\n", "원본 또 바꿈")
    c, d = call("/site/%d/resolve" % j2, {"choice": "mine"})
    check("mine = 원본 쪽 살림", c == 200 and d["ok"] and open(app + "/a.txt").read() == "하나\n원본 둘째\n", (d, open(app + "/a.txt").read()))
    j3 = job_done("앱 셋째")
    put_sites(j3, [site(j3, app, "app")])
    commit(app, "a.txt", "하나\n원본 셋째\n", "원본 셋째")
    c, d = call("/site/%d/resolve" % j3, {"choice": "redo"})
    check("redo = 다시 맡김", c == 200 and d["ok"] and d["job"] == j3, d)
    check("다시 맡긴 일에 이어하기 단계", any(p.get("followup") for p in call("/jobs/%d" % j3)[1]["job"].get("plan") or []))
    wait_for(lambda: call("/jobs/%d" % j3)[1]["job"]["status"] == "done", 60)

    # ---- 7) plop 자기 코드 되돌리기(백업)
    here, snap = T + "/here", T + "/snap"
    for p, v in ((here + "/m.py", "새"), (snap + "/new/m.py", "새"), (snap + "/old/m.py", "옛"), (here + "/n.py", "만듦"), (snap + "/new/n.py", "만듦")):
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w").write(v)
    r2 = rec(j2)
    r2["hub"] = [{"at": time.time(), "dir": snap, "here": here, "state": "merged", "files": [{"rel": "m.py", "created": False}, {"rel": "n.py", "created": True}]}]
    json.dump(r2, open(DATA + "/site/%d.json" % j2, "w"))
    c, d = call("/site/%d/revert-file" % j2, {"path": "m.py", "confirm": True})
    check("백업에서 되돌림", c == 200 and d["how"] == "backup" and open(here + "/m.py").read() == "옛", d)
    c, d = call("/site/%d/revert-file" % j2, {"path": "n.py", "confirm": True})
    check("새로 만든 파일은 백업 자리로 옮김", c == 200 and not os.path.exists(here + "/n.py") and os.path.exists(snap + "/reverted/n.py"), d)

    # ---- 7b) git 아닌 폴더(plain_snap 사본)에서 파일 하나
    pf = T + "/plain/docs"
    os.makedirs(pf)
    open(pf + "/a.txt", "w").write("옛")
    sh("tar", "czf", T + "/plain.tgz", "-C", T + "/plain", "docs")
    open(pf + "/a.txt", "w").write("새")
    open(pf + "/b.txt", "w").write("일이 만듦")
    r2 = rec(j2)
    r2["plain"] = [{"path": pf, "tgz": T + "/plain.tgz", "at": time.time(), "state": "kept"}]
    json.dump(r2, open(DATA + "/site/%d.json" % j2, "w"))
    c, d = call("/site/%d/revert-file" % j2, {"path": pf + "/a.txt", "confirm": True})
    check("plain 사본에서 되돌림", c == 200 and d["how"] == "plain" and open(pf + "/a.txt").read() == "옛", d)
    kept = [os.path.join(dp, f) for dp, dn, fs in os.walk(T + "/home/Work/_정리대기") for f in fs]
    check("되돌리기 전 파일은 정리대기로", any(k.endswith("/a.txt") and open(k).read() == "새" for k in kept), kept)
    c, d = call("/site/%d/revert-file" % j2, {"path": pf + "/b.txt", "confirm": True})
    check("사본에 없던 파일은 옮기기만", c == 200 and not os.path.exists(pf + "/b.txt"), d)

    # ---- 8) 메모 쌓아 다시 맡기기
    check("메모 kind 틀리면 400", call("/jobs/%d/notes" % j1, {"at": {"kind": "x"}, "say": "a"})[0] == 400)
    c, d = call("/jobs/%d/notes" % j1, {"at": {"kind": "line", "path": "a.txt", "line": 2}, "say": "이 줄 문구를 짧게"})
    c, d = call("/jobs/%d/notes" % j1, {"at": {"kind": "shot", "x": 10, "y": 20}, "say": "버튼이 너무 커요"})
    check("메모 둘", c == 200 and len(d["notes"]) == 2 and d["note"]["id"] == 2, d)
    check("GET 메모", len(call("/jobs/%d/notes" % j1)[1]["notes"]) == 2)
    c, d = call("/jobs/%d/notes/send" % j1, {})
    check("한 번에 보내기", c == 200 and d["job"] == j1 and all(n["state"] == "sent" for n in d["notes"]), d)
    check("이어 맡긴 일에 이어하기 단계", any(p.get("followup") for p in call("/jobs/%d" % j1)[1]["job"].get("plan") or []))
    check("보낼 것 없으면 409", call("/jobs/%d/notes/send" % j1, {})[0] == 409)
    check("끝나면 done", wait_for(lambda: all(n["state"] == "done" for n in call("/jobs/%d/notes" % j1)[1]["notes"]), 60),
          call("/jobs/%d/notes" % j1)[1])
    check("DELETE 메모", delete("/jobs/%d/notes" % j1)[1]["notes"] == [])

    # ---- 9) 이슈 링크
    ISS = "https://github.com/me/app/issues/7"
    c, d = call("/capture", {"text": "%s 이거 고쳐 줘" % ISS, "mode": "task"})
    j4 = d["parts"][0]["id"]
    check("gh 로 이슈 읽음", wait_for(lambda: any(x[:2] == ["issue", "view"] for x in gh_calls()), 30))
    t4 = wait_for(lambda: thread_of(j4), 30)
    check("줄에 링크", wait_for(lambda: ISS in (call("/threads/%d" % t4)[1].get("links") or []), 30), call("/threads/%d" % t4)[1].get("links"))
    check("GET /links?url=", t4 in call("/links?url=" + urllib.request.quote(ISS))[1]["threads"])
    wait_for(lambda: call("/jobs/%d" % j4)[1]["job"]["status"] == "done", 90)
    sg = wait_for(lambda: db("SELECT id, detail FROM signals WHERE key LIKE 'issue:%'"), 20)
    check("끝나면 이슈 카드", sg and '"act": "issue"' in sg[0]["detail"], sg)
    if sg:
        import importlib  # noqa: F401
        r = db("SELECT * FROM signals WHERE id=?", (sg[0]["id"],))[0]
        need = diffx._need_of(lambda r: None, r)
        check("카드 단추 셋", [a["id"] for a in need["acts"]] == ["comment", "close", "skip"], need)
    check("이슈 글 confirm 없으면 400", call("/links/issue", {"url": ISS, "act": "comment"})[0] == 400)
    c, d = call("/links/issue", {"url": ISS, "act": "comment", "job": j4, "confirm": True})
    check("이슈에 결과 남김", c == 200 and any(x[:3] == ["issue", "comment", "7"] for x in gh_calls()), d)
    c, d = call("/links/issue", {"url": ISS, "act": "close", "job": j4, "confirm": True})
    check("이슈 닫기", c == 200 and any(x[:3] == ["issue", "close", "7"] for x in gh_calls()), d)
    check("링크 떼기", call("/threads/%d/links" % t4, {"url": ISS, "on": False})[1]["links"] == [])
    check("이상한 주소 400", call("/threads/%d/links" % t4, {"url": "https://example.com/x"})[0] == 400)

    # ---- 10) 필요한 키
    j5 = job_done("앱 다섯째")
    s5 = site(j5, app, "app")
    open(s5["dir"] + "/.env.example", "w").write("API_TOKEN=\nPLOP_T_NEED=\n")
    open(app + "/.env", "w").write("API_TOKEN=secret-value-123\n")
    put_sites(j5, [s5])
    n5 = wait_for(lambda: [n for n in json.loads(db("SELECT notes FROM jobs WHERE id=?", (j5,))[0]["notes"] or "[]") if "키가 필요해요" in n["t"]], 20)
    check("이 일에는 OO 키가 필요해요", n5 and "PLOP_T_NEED" in n5[0]["t"] and "API_TOKEN" not in n5[0]["t"], n5)
    check("값은 어디에도 안 남음", "secret-value" not in json.dumps(db("SELECT notes FROM jobs"), ensure_ascii=False) + json.dumps(db("SELECT text FROM talk"), ensure_ascii=False))
finally:
    srv.terminate()
    srv.wait(10)
print("\n%s  (실패 %d)" % ("모두 통과" if not bad else "실패: " + ", ".join(bad), len(bad)))
sys.exit(1 if bad else 0)
