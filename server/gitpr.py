# -*- coding: utf-8 -*-
"""gh 와 PR 의 한살이 (gitpr-1211, 대조표 2a: 38·41·42·410·427·430·432·437·438·439·440·442~450·453·460·461·591·886·995).

expert.py 의 POST /site/N/pr 를 이 조각의 것으로 바꾸고(같은 주소, 같은 답 칸 ok·url·made + 더한 칸), 나머지 PR 주소를 더한다.
밖으로 나가는 일(PR 만들기·합치기·닫기·다시 열기·댓글·gh 설치·로그인)은 confirm 이 있어야 한다. 앱이 한 번 묻고 부른다.
프로젝트 규칙(GET /project/<이름>/rules)의 pr 칸이 "never" 면 PR 을 내지 않고 PR 단추도 뺀다(규칙이 없으면 "ask").

GET  /gh[?repos=1]                       → {state: ready|login|install, user, rate, repos?: [{repo, name}]}   rate = 남은 한도 한 줄
POST /gh/setup {action: install|login, confirm} → install: {ok, started} (brew 로 뒤에서) · login: {ok, code, url}
POST /site/N/pr {confirm, title?, body?, draft?, to?: parent|fork, auto?} → {ok, url, made, number, prs: [자리마다]}
       포크인데 to 가 없으면 409 {ask: "원본 저장소로 낼까요?", fork, parent}. GitHub 이 아니면 합쳐 달라는 요청 만드는 주소만(made false).
GET  /site/N/pr                          → {number, url, state: open|merged|closed|draft, checks: pass|fail|running|none,
                                            review: approved|changes|commented|none, mergeable, title, jobs: [{name, state}],
                                            count: {pass, fail, running, talk}, say, behind, auto: {merge, fix}, back?, prs}
POST /site/N/pr/merge {method?, confirm} · /close {confirm} · /reopen {confirm} · /ready · /rerun
POST /site/N/pr/edit {title?, body?, reviewers?, labels?}
GET  /site/N/pr/comments                 → {comments: [{id, kind: comment|review|line, who, body, at, taken?, state?, path?, line?}]}
POST /site/N/pr/comment {body, path?, line?, confirm}
GET  /signals/log                        → {items: [{at, source, what, why}]} 받은 신호·지켜보기에서 넘긴 까닭 (최근 200)
state.tools.gh = {state, user}, state.done[].x.pr = {number, state, checks}

지켜보기: plop 이 만든 열린 PR 을 5분마다 gh 로 본다(처음 볼 땐 기준만). 바뀌면 그 일의 줄에 한 줄을 남기고,
검사 실패·리뷰는 그 줄의 내 차례 카드(신호 표를 그대로 씀: 고쳐서 올리기·다시 돌리기 / 반영해서 올리기). 누르면 같은 일에 이어 맡기고,
끝나면 다음 차례에 새 커밋을 올린다(PR 이 새 커밋으로 다시 검사됨). 그렇게 누르지 않은 새 커밋은 올릴지 카드로 묻는다. 합쳐지면 작업 자리를 치운다.
PR 올리기가 실패하면 그 출력을 붙여 같은 일에 '고쳐 줘'를 한 번만 맡긴다(되풀이 없음).
끄기: config "gitpr": {"off": true}. 합치는 방식: "merge_method": squash|merge|rebase (기본 squash). 지켜보기 간격: "watch_min" (기본 5).
"""
from __future__ import annotations
from contextlib import suppress

import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time

import config
import hooks
import oops

SRV = None
LOG_KEY = "gitpr_log"
FIXED_KEY = "gitpr_autofix:%d"
CHECK_FAIL = ("FAILURE", "ERROR", "TIMED_OUT", "CANCELLED", "ACTION_REQUIRED", "STARTUP_FAILURE")
CHECK_OK = ("SUCCESS", "NEUTRAL", "SKIPPED")
_gh_state = {"at": 0.0, "v": {"state": "install", "user": ""}, "busy": False}
_lock = threading.Lock()


def conf():
    return config.section("gitpr")


def gh_bin():
    p = os.environ.get("PLOP_GH")
    if p:
        return p if os.path.exists(p) else None
    found = shutil.which("gh")
    if found:
        return found
    try:
        import detect
        return detect.find_bin(("gh",))
    except Exception:
        return None


def run(cmd, cwd=None, timeout=60, stdin=None, env=None):
    """(rc, 표준 출력, 오류 출력). 못 띄우면 rc 127."""
    try:
        p = subprocess.run(cmd, cwd=cwd, input=stdin, capture_output=True, text=True, timeout=timeout,
                           env=env, stdin=None if stdin is not None else subprocess.DEVNULL)
    except (OSError, subprocess.TimeoutExpired) as e:
        return 127, "", type(e).__name__
    return p.returncode, p.stdout or "", p.stderr or ""


def gh(args, cwd=None, timeout=60):
    b = gh_bin()
    if not b:
        return 127, "", "gh 가 없어요"
    return run([b] + list(args), cwd=cwd, timeout=timeout)


def gh_json(args, cwd=None, timeout=60):
    rc, out, err = gh(args, cwd=cwd, timeout=timeout)
    if rc != 0:
        raise RuntimeError((err or out or "gh 실패").strip()[:300])
    try:
        return json.loads(out or "null")
    except ValueError:
        raise RuntimeError("gh 답을 읽지 못했어요")


def git(cwd, *a, timeout=60):
    return run(["git", "-C", cwd] + list(a), timeout=timeout)


# ------------------------------------------------------------ gh 상태
def gh_check():
    if not gh_bin():
        return {"state": "install", "user": ""}
    rc, _, _ = gh(["auth", "status"], timeout=20)
    if rc != 0:
        return {"state": "login", "user": ""}
    rc, out, _ = gh(["api", "user", "--jq", ".login"], timeout=20)
    return {"state": "ready", "user": out.strip() if rc == 0 else ""}


def gh_state(fresh=False):
    """화면용: 10분 묶음. 막히지 않게 오래됐으면 뒤에서 다시 본다(fresh 면 지금)."""
    if fresh:
        v = gh_check()
        with _lock:
            _gh_state.update(at=time.time(), v=v)
        return dict(v)
    with _lock:
        old = time.time() - _gh_state["at"] > 600
        if old and not _gh_state["busy"]:
            _gh_state["busy"] = True
            threading.Thread(target=_refresh, daemon=True, name="gh-state").start()
        return dict(_gh_state["v"])


def _refresh():
    try:
        v = gh_check()
        with _lock:
            _gh_state.update(at=time.time(), v=v)
    finally:
        _gh_state["busy"] = False


@oops.give('', RuntimeError, ValueError, TypeError, AttributeError)
def rate_line():
    d = gh_json(["api", "rate_limit"], timeout=20)
    c = (d.get("resources") or {}).get("core") or d.get("rate") or {}
    when = time.strftime("%H:%M", time.localtime(int(c.get("reset") or 0))) if c.get("reset") else ""
    return "남은 한도 %s/%s%s" % (format(int(c.get("remaining") or 0), ","), format(int(c.get("limit") or 0), ","),
                                 " · %s에 다시 차요" % when if when else "")


def gh_install():
    brew = shutil.which("brew") or next((p for p in ("/opt/homebrew/bin/brew", "/usr/local/bin/brew") if os.path.exists(p)), None)
    if not brew:
        return None
    log = open(os.path.join(SRV.DATA, "gh-install.log"), "a")
    subprocess.Popen([brew, "install", "gh"], stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
    with _lock:
        _gh_state["at"] = 0.0
    return True


def gh_login(wait=20):
    """gh auth login --web 의 기기 코드. 브라우저는 열지 않는다(BROWSER=true). 사람이 주소에서 코드를 넣으면 gh 가 뒤에서 마친다."""
    b = gh_bin()
    if not b:
        return None
    env = dict(os.environ, BROWSER="true", GH_BROWSER="true")
    p = subprocess.Popen([b, "auth", "login", "--web", "--hostname", "github.com", "--git-protocol", "https"],
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=env)
    found = {}

    def read():
        for line in p.stdout:
            m = re.search(r"\b([A-Z0-9]{4}-[A-Z0-9]{4})\b", line)
            if m and "code" not in found:
                found["code"] = m.group(1)
                with suppress(OSError):
                    p.stdin.write("\n")
                    p.stdin.flush()
            u = re.search(r"https://github\.com/login/device\S*", line)
            if u:
                found["url"] = u.group(0)
        with _lock:
            _gh_state["at"] = 0.0

    threading.Thread(target=read, daemon=True, name="gh-login").start()
    end = time.time() + wait
    while time.time() < end and "code" not in found and p.poll() is None:
        time.sleep(0.1)
    if "code" not in found:
        return {}
    return {"code": found["code"], "url": found.get("url") or "https://github.com/login/device"}


# ------------------------------------------------------------ 자리·규칙·요약
def sites(jid):
    import worksite
    return [s for s in worksite.load(int(jid)).get("sites") or []
            if s.get("kind", "git") == "git" and s.get("branch") and os.path.isdir(s.get("origin") or "")]


def save_site(jid, origin, **kv):
    import worksite
    with worksite._flock():
        rec = worksite.load(int(jid))
        for s in rec.get("sites") or []:
            if s.get("origin") == origin:
                s.update(kv)
        worksite.save(rec)


def thread_of(store, jid):
    try:
        r = store.q("SELECT i.thread, t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=?", (int(jid),))
    except Exception:
        return None, None
    return (r[0]["thread"], r[0]["project"]) if r else (None, None)


def pr_rule(store, jid):
    """프로젝트 규칙의 pr 칸. expert 의 PR 단추와 같은 곳(siteopts.pr_mode, 작업 자리 원본 폴더 기준)을 먼저 본다.
    자리가 없으면 그 줄의 프로젝트 규칙 주소. 모르면 ask."""
    with oops.quiet():
        import siteopts
        for s in sites(jid):
            if s.get("origin"):
                return "never" if siteopts.pr_mode(s["origin"]) == "never" else "ask"
    _, proj = thread_of(store, jid)
    if not proj:
        return "ask"
    from urllib.parse import quote
    path = "/project/%s/rules" % quote(proj, safe="")
    for pat, m, f in list(SRV.ROUTES):
        mt = re.match("^" + pat + "$", path)
        if mt and m == "GET":
            try:
                out = f(None, {}, *mt.groups()) or {}
                v = out.get("pr") if "pr" in out else (out.get("rules") or {}).get("pr")
                return "never" if v == "never" else "ask"
            except Exception:
                return "ask"
    return "ask"


def summary_of(store, jid, limit=3000):
    """일의 결과 요약(달라진 것). AI 를 더 부르지 않는다."""
    j = store.job(int(jid)) or {}
    text = str(j.get("summary") or "").strip()
    rt = str(j.get("result_text") or "")
    m = re.search(r"(?ms)^#+\s*(달라진 것|바뀐 것|고친 것)[^\n]*\n(.+?)(?=^#+\s|\Z)", rt)
    if m:
        text = (text + "\n\n" + m.group(2).strip()).strip()
    elif not text:
        text = rt.strip()[:1200]
    return text[:limit]


def _outward(jid, text):
    """바깥에 나갈 글: 이 Mac 의 폴더 이름(사용자 이름이 들었다)과 비밀값을 걷어 낸다."""
    import handoff
    for s in sites(jid):
        for p in (s.get("dir"), s.get("origin")):
            if p:
                text = text.replace(p + "/", "").replace(p, s.get("name") or "")
    return handoff.scrub(text.replace(os.path.expanduser("~"), "~"))


def pr_body(store, jid):
    lines = [summary_of(store, jid) or "plop 이 일 #%d 에서 만든 바뀜이에요." % int(jid)]
    with oops.quiet():
        import expert
        fs = expert.diff(jid)["files"]
        if fs:
            lines += ["", "바뀐 파일 %d개" % len(fs)] + ["- %s (+%d -%d)" % (f["path"], f["add"], f["del"]) for f in fs[:30]]
    lines += ["", "plop 일 #%d" % int(jid)]
    return _outward(jid, "\n".join(lines))


@oops.give('')
def commit_body(jid):
    return _outward(jid, summary_of(SRV.STORE, jid, 1500))


# ------------------------------------------------------------ 저장소 주소
def remote(origin):
    rc, url, _ = git(origin, "remote", "get-url", "origin")
    url = url.strip()
    m = re.search(r"(github\.com|gitlab\.com|bitbucket\.org)[:/]+(.+?)(?:\.git)?/?$", url)
    if m:
        return {"host": m.group(1), "path": m.group(2), "url": url}
    m = re.search(r"^(?:https?://|git@)([^/:]+)[:/]+(.+?)(?:\.git)?/?$", url)
    return {"host": m.group(1) if m else "", "path": m.group(2) if m else "", "url": url}


def request_url(r, base, branch):
    from urllib.parse import quote
    if r["host"] == "gitlab.com" or "gitlab" in r["host"]:
        return "https://%s/%s/-/merge_requests/new?merge_request%%5Bsource_branch%%5D=%s&merge_request%%5Btarget_branch%%5D=%s" % (
            r["host"], r["path"], quote(branch), quote(base))
    if r["host"] == "bitbucket.org":
        return "https://bitbucket.org/%s/pull-requests/new?source=%s&dest=%s" % (r["path"], quote(branch), quote(base))
    return ""


# ------------------------------------------------------------ 이어 맡기기
def continue_job(jid, text):
    """같은 일에 이어 맡긴다(끝난·멈춘 일은 다시 줄에 세움). 하는 중이면 None."""
    store, w = SRV.STORE, SRV.WORKER
    j = store.job(int(jid))
    if not j or j["status"] in ("planning", "queued", "running"):
        return None
    text = text.strip()[:7900]
    if not store.requeue_followup(j, text, error=None):
        return None
    with oops.quiet():
        import dispatch
        dispatch.touch_job_thread(store, j["id"])
    store.changed()
    w.wake.set()
    return j["id"]


def auto_fix(jid, what, output):
    """430: 실패 출력을 붙여 한 번만 '고쳐 줘'. 맡겼으면 True."""
    store = SRV.STORE
    k = FIXED_KEY % int(jid)
    if store.get(k, None):
        return False
    store.set(k, time.time())
    tail = "\n".join(str(output or "").strip().splitlines()[-25:])[:3000]
    ok = continue_job(jid, "%s 실패했어요. 아래 출력을 보고 원인을 고쳐 주세요(가지에 커밋까지). GitHub 에 올리거나 PR 을 만들지는 마세요. "
                           "plop 이 다시 올려요.\n----- 출력 -----\n%s\n----- 끝 -----" % (what, tail))
    if ok:
        log("pr", "#%d %s 실패" % (int(jid), what), "같은 일에 '고쳐 줘'를 한 번 맡겼어요")
    return bool(ok)


# ------------------------------------------------------------ PR 만들기
def _pr_one(jid, s, d, title, body):
    r = remote(s["origin"])
    base, br = s.get("base_branch") or "main", s["branch"]
    res = {"site": s.get("name"), "branch": br, "ok": False}
    rc, out, err = git(s["origin"], "push", "-u", "origin", br, timeout=180)
    if rc != 0:
        res.update(error="가지를 올리지 못했어요.", output=(err or out)[-2000:], step="push")
        return res
    if r["host"] != "github.com":
        url = request_url(r, base, br)
        res.update(ok=bool(url), url=url, made=False)
        if not url:
            res["error"] = "GitHub·GitLab·Bitbucket 이 아니라 합쳐 달라는 요청 주소를 만들 수 없어요."
        return res
    repo, head = r["path"], br
    if not d.get("to"):
        try:
            v = gh_json(["repo", "view", repo, "--json", "isFork,parent"], timeout=30) or {}
        except RuntimeError:
            v = {}
        if v.get("isFork") and v.get("parent"):
            p = v["parent"]
            res.update(fork=True, parent="%s/%s" % ((p.get("owner") or {}).get("login") or "", p.get("name") or ""), step="fork")
            return res
    if d.get("to") == "parent":
        try:
            v = gh_json(["repo", "view", repo, "--json", "parent"], timeout=30) or {}
            p = v.get("parent") or {}
            head = "%s:%s" % (repo.split("/")[0], br)
            repo = "%s/%s" % ((p.get("owner") or {}).get("login"), p.get("name"))
        except RuntimeError as e:
            res.update(error="원본 저장소를 찾지 못했어요.", output=str(e))
            return res
    args = ["pr", "create", "--repo", repo, "--head", head, "--base", base, "--title", title[:120], "--body", body]
    if d.get("draft"):
        args.append("--draft")
    rc, out, err = gh(args, cwd=s["origin"], timeout=90)
    m = re.search(r"https://github\.com/\S+/pull/(\d+)", out + err)
    if not m:
        compare = "https://github.com/%s/compare/%s...%s?expand=1" % (repo, base, head)
        res.update(url=compare, made=False, ok=True)
        if gh_bin():
            res.update(ok=False, error="PR 을 만들지 못했어요.", output=(err or out)[-2000:], step="create", url=compare)
        return res
    res.update(ok=True, made=True, url=m.group(0), number=int(m.group(1)), repo=repo)
    save_site(jid, s["origin"], pr=res["url"], pr_number=res["number"], pr_repo=repo, pr_last=None)
    if d.get("auto"):
        meth = conf().get("merge_method") or "squash"
        rc, out, err = gh(["pr", "merge", str(res["number"]), "--repo", repo, "--auto", "--" + meth], cwd=s["origin"], timeout=60)
        res["auto"] = rc == 0
        if rc != 0:
            res["auto_error"] = (err or out).strip()[-300:]
    return res


def make_pr(jid, d):
    store = SRV.STORE
    ss = sites(jid)
    if not ss:
        return 409, {"ok": False, "error": "이 일에는 올릴 작업 자리가 없어요."}
    if pr_rule(store, jid) == "never":
        return 409, {"ok": False, "error": "이 프로젝트는 PR 을 내지 않게 정해져 있어요."}
    made = [s for s in pr_sites(jid) if (s.get("pr_last") or {}).get("state") not in ("merged", "closed")]
    if made:   # 이미 만든 PR 에는 그 뒤에 고친 것만 올린다
        if not all([_push(jid, s) for s in made if _fresh(s)]):
            return 409, {"ok": False, "error": "PR 에 올리지 못했어요. 인터넷과 GitHub 로그인을 확인하고 다시 눌러 주세요."}
        return 200, {"ok": True, "url": made[0]["pr"], "made": False, "number": made[0]["pr_number"], "prs": []}
    j = store.job(int(jid)) or {}
    title = str(d.get("title") or "").strip() or ("plop #%d %s" % (int(jid), j.get("title") or "")).strip()
    body = str(d.get("body") or "").strip() or pr_body(store, jid)
    prs = [_pr_one(jid, s, d, title, body) for s in ss]
    fork = next((p for p in prs if p.get("fork")), None)
    if fork:
        return 409, {"ok": False, "ask": "원본 저장소로 낼까요?", "fork": True, "parent": fork.get("parent"),
                     "choices": [{"to": "parent", "label": "원본에 내기"}, {"to": "fork", "label": "내 포크에 내기"}],
                     "error": "포크 저장소예요. 어디에 낼지 골라 주세요."}
    bad = [p for p in prs if not p.get("ok")]
    for p in bad:
        if p.get("output"):
            p["fix_job"] = auto_fix(jid, "PR 올리기(%s)" % (p.get("step") or ""), p["output"])
            p.pop("output", None)
    ok = [p for p in prs if p.get("ok")]
    if not ok:
        return 409, {"ok": False, "error": bad[0].get("error") or "PR 을 만들지 못했어요.", "prs": prs}
    first = ok[0]
    for p in ok:
        store.note(int(jid), "PR 을 %s: %s" % ("만들었어요" if p.get("made") else "만들 주소를 열었어요", p["url"]), quiet=True)
    return 200, {"ok": True, "url": first["url"], "made": bool(first.get("made")), "number": first.get("number"), "prs": prs}


# ------------------------------------------------------------ PR 보기·다루기
def _jobs(rollup):
    out = []
    for c in rollup or []:
        concl = str(c.get("conclusion") or c.get("state") or "").upper()
        status = str(c.get("status") or "").upper()
        st = ("fail" if concl in CHECK_FAIL else "pass" if concl in CHECK_OK
              else "running" if status != "COMPLETED" or not concl or concl in ("PENDING", "EXPECTED") else "pass")
        out.append({"name": str(c.get("name") or c.get("context") or ""), "state": st})
    return out


def _checks(rollup):
    st = [j["state"] for j in _jobs(rollup)]
    return next((k for k in ("fail", "running") if k in st), "pass" if st else "none")


def view(s):
    fields = "number,url,state,isDraft,mergeable,reviewDecision,statusCheckRollup,latestReviews,headRefOid,headRefName,title,comments,reviews"
    v = gh_json(["pr", "view", str(s["pr_number"]), "--repo", s["pr_repo"], "--json", fields], timeout=40) or {}
    state = str(v.get("state") or "").lower()
    if state == "open" and v.get("isDraft"):
        state = "draft"
    rd = str(v.get("reviewDecision") or "").upper()
    review = {"APPROVED": "approved", "CHANGES_REQUESTED": "changes"}.get(rd) or ("commented" if v.get("latestReviews") else "none")
    mg = str(v.get("mergeable") or "").upper()
    jobs = _jobs(v.get("statusCheckRollup"))
    count = {k: sum(j["state"] == k for j in jobs) for k in ("pass", "fail", "running")}
    # 줄에 단 댓글은 따로 물어야 해서, 볼 때마다 세지 않고 댓글을 읽을 때(r_pr_comments) 함께 센다
    talk = sum(bool(str(c.get("body") or "").strip()) for c in (v.get("comments") or []) + (v.get("reviews") or []))
    count["talk"] = max(talk, ((s.get("pr_last") or {}).get("count") or {}).get("talk") or 0)
    return {"title": v.get("title") or "", "jobs": jobs, "count": count, "number": v.get("number") or s["pr_number"], "url": v.get("url") or s.get("pr"), "state": state or "open",
            "checks": _checks(v.get("statusCheckRollup")), "review": review,
            "mergeable": True if mg == "MERGEABLE" else False if mg == "CONFLICTING" else None,
            "reviews": len(v.get("latestReviews") or []), "head": v.get("headRefOid") or "", "site": s.get("name"),
            "repo": s["pr_repo"]}


def pr_sites(jid):
    return [s for s in sites(jid) if s.get("pr_number") and s.get("pr_repo")]


def short(v):
    return {"number": v["number"], "state": v["state"], "checks": v["checks"]}


def keep(jid, s, v):
    """보고 온 것을 자리에 적어 둔다. 목록과 카드는 이것을 본다."""
    save_site(jid, s["origin"], pr_last=dict(short(v), **{k: v[k] for k in ("review", "reviews", "head", "count")}))
    if v["state"] != "open" or v["checks"] != "fail":
        drop_cards(jid, "fix")


def merge_at(number, repo, cwd, method=None):
    """합치고, 못 했으면 까닭."""
    meth = method if method in ("squash", "merge", "rebase") else conf().get("merge_method") or "squash"
    rc, out, err = gh(["pr", "merge", str(number), "--repo", repo, "--" + meth], cwd=cwd, timeout=90)
    return "" if rc == 0 else (err or out).strip()[-300:] or "합치지 못했어요."


def other_number(d, sites):
    """화면이 보고 있던 PR 번호를 보냈는데(number) 지금 이 일의 PR 이 아니면 막는 말. 번호가 없으면 예전처럼 지나간다."""
    n = d.get("number")
    if n is None or str(n) in [str(s["pr_number"]) for s in sites]:
        return None
    return "보고 있던 PR 이 지금 것과 달라요. 화면을 새로 연 뒤 다시 해 주세요."


def merge(jid, s, method=None):
    err = merge_at(s["pr_number"], s["pr_repo"], s["origin"], method)
    if not err:
        save_site(jid, s["origin"], pr_last=dict(s.get("pr_last") or {}, state="merged"))
        _clean(jid, s)
    return err


def failed_detail(s, v):
    """실패한 잡 이름과 로그 끝 몇 줄."""
    try:
        runs = gh_json(["run", "list", "--repo", s["pr_repo"], "--branch", s["branch"], "--limit", "5",
                        "--json", "databaseId,conclusion,name,headSha"], timeout=40) or []
    except RuntimeError:
        return {"jobs": [], "tail": ""}
    bad = next((r for r in runs if str(r.get("conclusion") or "").lower() in ("failure", "timed_out", "startup_failure")), None)
    if not bad:
        return {"jobs": [], "tail": ""}
    rc, out, _ = gh(["run", "view", str(bad["databaseId"]), "--repo", s["pr_repo"], "--log-failed"], timeout=60)
    lines = (out or "").strip().splitlines()
    jobs = []
    for ln in lines:
        name = ln.split("\t", 1)[0].strip()
        if name and name not in jobs:
            jobs.append(name)
    return {"run": bad["databaseId"], "name": bad.get("name") or "", "jobs": jobs[:5], "tail": "\n".join(lines[-15:])[-2500:]}


def comments(s):
    out = []
    try:
        v = gh_json(["pr", "view", str(s["pr_number"]), "--repo", s["pr_repo"], "--json", "comments,reviews"], timeout=40) or {}
    except RuntimeError:
        v = {}
    for c in v.get("comments") or []:
        out.append({"kind": "comment", "id": str(c.get("id") or ""), "url": c.get("url"), "who": (c.get("author") or {}).get("login") or "", "body": c.get("body") or "", "at": c.get("createdAt") or ""})
    for c in v.get("reviews") or []:
        out.append({"kind": "review", "id": str(c.get("id") or ""), "who": (c.get("author") or {}).get("login") or "", "body": c.get("body") or "",
                    "at": c.get("submittedAt") or "", "state": str(c.get("state") or "").lower()})
    with suppress(RuntimeError):
        for c in gh_json(["api", "repos/%s/pulls/%d/comments" % (s["pr_repo"], int(s["pr_number"]))], timeout=40) or []:
            out.append({"kind": "line", "id": "line:%s" % c.get("id"), "url": c.get("html_url"), "who": (c.get("user") or {}).get("login") or "", "body": c.get("body") or "",
                        "at": c.get("created_at") or "", "path": c.get("path") or "", "line": c.get("line") or c.get("original_line")})
    out.sort(key=lambda c: c["at"])
    return out


# ------------------------------------------------------------ 줄·카드·기록
def log(source, what, why):
    store = SRV.STORE
    with oops.quiet():
        items = store.get(LOG_KEY, None) or []
        items.append({"at": round(time.time(), 1), "source": source, "what": str(what)[:200], "why": str(why)[:200]})
        store.set(LOG_KEY, items[-200:])


def say(jid, text):
    store = SRV.STORE
    tid, _ = thread_of(store, jid)
    store.note(int(jid), text, quiet=True)
    if not tid:
        return None
    with oops.quiet():
        import dispatch
        dispatch.attach(store, "talk", store.add_talk("hub", text, extra={"pr": int(jid)}), tid, at=time.time())
    return tid


def card(jid, key, title, ask, task, text, detail):
    """그 일의 줄에 내 차례 카드(신호 표의 한 줄, 같은 key 는 한 번만)."""
    import signals
    store = SRV.STORE
    signals.ensure(store)
    if store.q("SELECT 1 FROM signals WHERE key=?", (key,)):
        return None
    tid, proj = thread_of(store, jid)
    if not tid:
        return None
    now = time.time()
    detail = dict(detail, gitpr=int(jid))
    nid = store.x("INSERT INTO signals(source,key,title,text,who,trusted,state,ask,task,project,at,updated,detail,thread) "
                  "VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                  ("github", key, title[:40], str(text or "")[:6000], "", 1, "new", ask, task, proj, now, now,
                   json.dumps(detail, ensure_ascii=False), tid))
    say(jid, ask)
    try:
        import flow
        flow.bump()
        flow.add_news(store, tid, flow.phase(store, signals_thread(store, tid)))
        flow._send(store, "turn", title, ask, {"level": 1, "open": "thread:%d" % tid, "nid": "sig-%d" % nid, "thread": tid, "flow": True})
    except Exception as e:
        sys.stderr.write("[plop] gitpr card: %s %s\n" % (type(e).__name__, str(e)[:120]))
    store.changed()
    return nid


def drop_cards(jid, act):
    """다른 데서 눌러 더 물을 것이 없어진 내 차례 카드를 거둔다."""
    store = SRV.STORE
    with oops.quiet():
        import signals
        signals.ensure(store)
        for r in store.q("SELECT id, detail FROM signals WHERE state='new' AND source='github'"):
            if {"gitpr": int(jid), "act": act}.items() <= (_detail(r) or {}).items():
                store.x("UPDATE signals SET state='skip', updated=? WHERE id=?", (time.time(), r["id"]))
        signals._bump(store)


def signals_thread(store, tid):
    import dispatch
    return dispatch.thread(store, tid)


@oops.give(None, ValueError, TypeError, KeyError, IndexError)
def _detail(r):
    d = json.loads(r["detail"] or "{}")
    return d if isinstance(d, dict) and d.get("gitpr") else None


def _need_of(nxt, r):
    d = _detail(r)
    if not d:
        return nxt(r)
    n, jid = r["id"], d["gitpr"]
    if d.get("act") == "fix":
        acts = [{"id": "go", "label": "고쳐서 올리기", "call": {"path": "/signals/%d/go" % n, "body": {}}},
                {"id": "rerun", "label": "다시 돌리기", "call": {"path": "/site/%d/pr/rerun" % jid, "body": {}}},
                {"id": "skip", "label": "넘어가기", "call": {"path": "/signals/%d/skip" % n, "body": {}}}]
        step = "검사 실패"
    elif d.get("act") == "push":
        acts = [{"id": "go", "label": "올리기", "call": {"path": "/signals/%d/go" % n, "body": {}}},
                {"id": "skip", "label": "나중에", "call": {"path": "/signals/%d/skip" % n, "body": {}}}]
        step = "올리기"
    else:
        acts = [{"id": "go", "label": "반영해서 올리기", "call": {"path": "/signals/%d/go" % n, "body": {}}},
                {"id": "skip", "label": "넘어가기", "call": {"path": "/signals/%d/skip" % n, "body": {}}}]
        step = "리뷰"
    need = {"kind": "signal", "text": r["ask"], "sub": r["ask"], "acts": acts, "ref": "signal:%d" % n, "step": step, "source": "github"}
    if d.get("jobs") or d.get("tail"):   # 까닭 한 줄이 먼저, 기록은 접어 둔다
        log = ("실패한 잡: %s\n" % ", ".join(d.get("jobs") or []) if d.get("jobs") else "") + (d.get("tail") or "")[-600:]
        need.update({"note": d["why"], "detail": log, "detail_label": "검사 기록"} if d.get("why") else {"note": log})
    elif d.get("rows"):
        need["note"] = "\n".join(d["rows"])
    return need


def _go(nxt, store, nid):
    import signals
    r = signals.row(store, nid)
    d = _detail(r) if r else None
    if not d:
        return nxt(store, nid)
    if r["state"] != "new":
        return None
    store.x("UPDATE signals SET state='go', updated=? WHERE id=?", (time.time(), int(nid)))
    if d.get("act") == "push":
        if not all([_push(d["gitpr"], s) for s in pr_sites(d["gitpr"]) if _fresh(s)]):
            store.x("UPDATE signals SET state='new', updated=? WHERE id=?", (time.time(), int(nid)))
            raise SRV.Bad(409, "PR 에 올리지 못했어요. 인터넷과 GitHub 로그인을 확인하고 다시 눌러 주세요.")
        store.changed()
        return {"ok": True, "job": d["gitpr"], "thread": r["thread"]}
    body = "%s\n\n%s\n----- 바깥 글 -----\n%s\n----- 끝 -----" % (r["task"], signals.DATA_NOTE, (r["text"] or "").strip())
    jid = continue_job(d["gitpr"], body)
    if not jid:
        store.x("UPDATE signals SET state='new', updated=? WHERE id=?", (time.time(), int(nid)))
        return None
    store.x("UPDATE signals SET job=? WHERE id=?", (jid, int(nid)))
    for s in pr_sites(jid):
        save_site(jid, s["origin"], pr_push=True)   # 고친 것을 PR 에 올리기까지 누른 것
    log("github", "카드 %d" % int(nid), "같은 일 #%d 에 이어 맡겼어요" % jid)
    store.changed()
    return {"ok": True, "job": jid, "thread": r["thread"]}


# ------------------------------------------------------------ 지켜보기
def watch_once():
    import worksite
    sd = os.path.join(worksite.data_dir(), "site")
    try:
        names = [x for x in os.listdir(sd) if x.endswith(".json") and x[:-5].isdigit()]
    except OSError:
        return 0
    n = 0
    for x in names:
        jid = int(x[:-5])
        for s in pr_sites(jid):
            last = s.get("pr_last") or {}
            if last.get("state") in ("merged", "closed"):
                continue
            try:
                v = view(s)
            except RuntimeError as e:
                log("github", "#%d PR %s" % (jid, s.get("pr_number")), "gh 로 보지 못해 넘겼어요: %s" % str(e)[:120])
                continue
            n += 1
            _push_new(jid, s)
            keep(jid, s, v)
            import prmore
            fixing = prmore.run_auto(jid, next((x for x in pr_sites(jid) if x["origin"] == s["origin"]), s), v)
            if not last:
                log("github", "#%d PR %d" % (jid, v["number"]), "처음 봐서 기준만 잡았어요")
                continue
            changed = False
            if v["state"] == "merged":
                say(jid, "합쳐졌어요 · PR #%d" % v["number"])
                _clean(jid, s)
                changed = True
            elif v["state"] == "closed":
                say(jid, "PR #%d 이 닫혔어요" % v["number"])
                changed = True
            if v["checks"] != last.get("checks") and v["state"] not in ("merged", "closed"):
                if v["checks"] == "pass":
                    say(jid, "검사를 통과했어요 · PR #%d" % v["number"])
                    changed = True
                elif v["checks"] == "fail" and not fixing:
                    det = failed_detail(s, v)
                    card(jid, "pr:%s#%d:fail:%s" % (s["pr_repo"], v["number"], v["head"][:12] or int(time.time())), "검사가 실패했어요",
                         "검사가 실패했어요 · PR #%d" % v["number"],
                         "이 일의 PR #%d (%s) 검사가 실패했어요. 아래 실패 로그를 보고 원인을 고쳐 가지에 커밋해 주세요. "
                         "GitHub 에 올리지는 마세요(plop 이 올려요)." % (v["number"], s["pr_repo"]),
                         "실패한 잡: %s\n%s" % (", ".join(det.get("jobs") or []) or "-", det.get("tail") or ""),
                         {"act": "fix", "jobs": det.get("jobs"), "tail": det.get("tail"), "run": det.get("run"),
                          "why": prmore.why(jid, next((x for x in pr_sites(jid) if x["origin"] == s["origin"]), s), det.get("tail") or "")})
                    changed = True
            if v["reviews"] > int(last.get("reviews") or 0) or (v["review"] != last.get("review") and v["review"] in ("changes", "commented")):
                got = [c for c in comments(s)[-12:] if c.get("body")]
                text = "\n\n".join("%s (%s%s): %s" % (c["who"], c["kind"], " %s:%s" % (c["path"], c["line"]) if c.get("path") else "", c["body"]) for c in got)
                rows = ["%s%s: %s" % (c["who"], " · %s %s줄" % (c["path"], c["line"]) if c.get("path") else "", " ".join(c["body"].split())[:160]) for c in got[-3:]]
                card(jid, "pr:%s#%d:review:%d:%s" % (s["pr_repo"], v["number"], v["reviews"], v["review"]), "리뷰가 달렸어요",
                     "리뷰가 달렸어요 · PR #%d" % v["number"],
                     "이 일의 PR #%d (%s) 에 리뷰가 달렸어요. 아래 리뷰 글을 반영해 고치고 가지에 커밋해 주세요. "
                     "GitHub 에 올리지는 마세요(plop 이 올려요)." % (v["number"], s["pr_repo"]), text[-5000:], {"act": "review", "rows": rows})
                changed = True
            if not changed:
                log("github", "#%d PR %d" % (jid, v["number"]), "바뀐 것이 없어 넘겼어요")
    return n


def _fresh(s):
    """PR 에 아직 올리지 않은 커밋이 있나."""
    rc, out, _ = git(s["origin"], "rev-list", "--count", "origin/%s..%s" % (s["branch"], s["branch"]))
    return rc == 0 and out.strip() not in ("", "0")


def _push(jid, s):
    rc, out, err = git(s["origin"], "push", "origin", s["branch"], timeout=180)
    log("github", "#%d 가지 %s" % (jid, s["branch"]), "새 커밋을 올렸어요" if rc == 0 else "올리지 못했어요: %s" % (err or out)[-120:])
    say(jid, ("새로 고친 것을 PR #%d 에 올렸어요" if rc == 0 else "PR #%d 에 올리지 못했어요") % s["pr_number"])
    return rc == 0


def _push_new(jid, s):
    """고친 일이 가지에 새 커밋을 남겼을 때: 카드에서 올리기까지 누른 것이면 올리고, 아니면 올릴지 묻는다(바깥으로 나가는 일)."""
    import signals
    store, n = SRV.STORE, s["pr_number"]
    if (store.job(jid) or {}).get("status") in ("planning", "queued", "running"):
        return   # 아직 고치는 중
    if s.get("pr_push"):
        save_site(jid, s["origin"], pr_push=None)
    fresh, key = _fresh(s), "pr:%s#%d:push:" % (s["pr_repo"], n)
    tip = git(s["origin"], "rev-parse", s["branch"])[1].strip()[:12]
    signals.ensure(store)
    store.x("UPDATE signals SET state='gone', updated=? WHERE state='new' AND key LIKE ? AND key!=?", (time.time(), key + "%", key + tip if fresh else ""))
    if fresh and s.get("pr_push"):
        _push(jid, s)
    elif fresh:
        card(jid, key + tip, "새로 고친 것이 있어요", "새로 고친 것을 PR #%d 에 올릴까요?" % n, "", "", {"act": "push"})


def _clean(jid, s):
    import worksite
    with worksite._flock():
        rec = worksite.load(jid)
        for x in rec.get("sites") or []:
            if x.get("origin") == s["origin"] and os.path.isdir(x.get("dir") or ""):
                worksite._remove_worktree(x)
                x["state"] = "merged" if x.get("state") in ("open", "held") else x.get("state")
        worksite.save(rec)


def _loop():
    while True:
        tick = os.environ.get("PLOP_GITPR_TICK")   # 시험에서만 짧게
        time.sleep(float(tick) if tick else max(30, float(conf().get("watch_min") or 5) * 60))
        try:
            if not conf().get("off") and gh_bin():
                watch_once()
        except Exception as e:
            sys.stderr.write("[plop] gitpr watch: %s %s\n" % (type(e).__name__, str(e)[:160]))


# ------------------------------------------------------------ state·단추
def _state(out):
    if not isinstance(out, dict):
        return None
    tools = out.get("tools")
    if tools is None or isinstance(tools, dict):
        out["tools"] = dict(tools or {}, gh=gh_state())
    for d in out.get("done") or []:
        if not isinstance(d, dict) or not isinstance(d.get("x"), dict) or d.get("id") is None:
            continue
        with oops.quiet():
            for s in pr_sites(d["id"]):
                if s.get("pr_last"):
                    d["x"]["pr"] = {k: s["pr_last"].get(k) for k in ("number", "state", "checks")}
                elif s.get("pr_number"):
                    d["x"]["pr"] = {"number": s["pr_number"], "state": "open", "checks": "none"}
    return None


def _buttons(items, done, rep, ctx):
    try:
        n = int(done.get("id"))
    except (TypeError, ValueError):
        return items
    if any(i.get("id") == "x_pr" for i in items or []) and pr_rule(SRV.STORE, n) == "never":
        return [i for i in items if i.get("id") != "x_pr"]
    return items


# ------------------------------------------------------------ 주소
def install(srv):
    global SRV
    if conf().get("off"):
        return False
    SRV = srv
    Bad, store = srv.Bad, srv.STORE

    def need_confirm(d, what):
        if d.get("confirm") is not True:
            raise Bad(400, "%s 은 한 번 묻고 해요(confirm 이 없어요)." % what)

    def one(jid):
        ss = pr_sites(jid)
        if not ss:
            raise Bad(404, "이 일에는 만든 PR 이 없어요.")
        return ss

    def r_gh(h, qs):
        v = gh_state(fresh=True)
        v["rate"] = rate_line() if v["state"] == "ready" else ""
        if (qs.get("repos") or [""])[0] == "1":
            import prmore
            v["repos"] = prmore.repos(store)
        return v

    def r_gh_setup(h, qs):
        d = h.body()
        need_confirm(d, "gh 설치·로그인")
        if d.get("action") == "install":
            if gh_bin():
                return {"ok": True, "started": False, "say": "gh 가 이미 있어요."}
            if not gh_install():
                raise Bad(409, "Homebrew 가 없어서 깔 수 없어요. https://cli.github.com 에서 받아 주세요.")
            return {"ok": True, "started": True, "say": "뒤에서 gh 를 깔고 있어요."}
        if d.get("action") == "login":
            out = gh_login()
            if out is None:
                raise Bad(409, "gh 가 없어요. 먼저 깔아 주세요.")
            if not out:
                raise Bad(502, "로그인 코드를 받지 못했어요. 잠시 뒤 다시 해 주세요.")
            return dict(out, ok=True, say="주소를 열고 코드를 넣어 주세요.")
        raise Bad(400, "action 은 install 또는 login 이에요.")

    def r_pr_make(h, qs, jid):
        d = h.body()
        need_confirm(d, "PR 만들기")
        code, out = make_pr(int(jid), d)
        if code != 200:
            h.send_json(out, code)
            return None
        return out

    def r_pr_get(h, qs, jid):
        import prmore
        prs = []
        for s in one(int(jid)):
            try:
                v = view(s)
            except RuntimeError as e:
                raise Bad(502, "PR 을 보지 못했어요: %s" % str(e)[:160])
            keep(int(jid), s, v)
            prs.append(dict(v, say=prmore.told(v), behind=_fresh(s), auto=prmore.auto_of(s), back=prmore.own(s).get("back")))
        store.changed()
        return dict(prs[0], prs=prs)

    def r_pr_act(h, qs, jid, act):
        d = h.body()
        jid = int(jid)
        if act in ("merge", "close", "reopen", "comment"):
            need_confirm(d, {"merge": "PR 합치기", "close": "PR 닫기", "reopen": "PR 다시 열기", "comment": "댓글 달기"}[act])
        if act == "merge" and pr_rule(store, jid) == "never":
            raise Bad(409, "이 프로젝트는 PR 을 내지 않게 정해져 있어요.")
        res, sites = [], one(jid)
        if act == "merge" and other_number(d, sites):
            raise Bad(409, other_number(d, sites))
        for s in sites:
            num, repo = str(s["pr_number"]), s["pr_repo"]
            if act == "merge":
                err = merge(jid, s, d.get("method"))
                res.append({"site": s.get("name"), "number": int(num), "ok": not err, "error": err or None})
                if not err:
                    store.note(jid, "PR #%s 합쳤어요" % num, quiet=True)
                continue
            if act in ("close", "reopen", "ready"):
                args = ["pr", act, num, "--repo", repo]
            elif act == "edit":
                args = ["pr", "edit", num, "--repo", repo]
                if isinstance(d.get("title"), str) and d["title"].strip():
                    args += ["--title", d["title"].strip()[:200]]
                if isinstance(d.get("body"), str):
                    args += ["--body", d["body"][:20000]]
                for k, flag in (("reviewers", "--add-reviewer"), ("labels", "--add-label")):
                    v = d.get(k)
                    if isinstance(v, list) and v:
                        args += [flag, ",".join(str(x) for x in v if str(x).strip())]
                if len(args) == 5:
                    raise Bad(400, "바꿀 것(title·body·reviewers·labels)을 주세요.")
            elif act == "comment":
                body = str(d.get("body") or "").strip()
                if not body:
                    raise Bad(400, "댓글(body)이 비어 있어요.")
                if d.get("path") and isinstance(d.get("line"), int):
                    try:
                        head = view(s)["head"]
                    except RuntimeError as e:
                        raise Bad(502, "PR 을 보지 못했어요: %s" % str(e)[:160])
                    args = ["api", "repos/%s/pulls/%s/comments" % (repo, num), "-f", "body=" + body, "-f", "path=" + str(d["path"]),
                            "-F", "line=%d" % d["line"], "-f", "commit_id=" + head, "-f", "side=RIGHT"]
                else:
                    args = ["pr", "comment", num, "--repo", repo, "--body", body]
            elif act == "rerun":
                det = failed_detail(s, None)
                if not det.get("run"):
                    res.append({"site": s.get("name"), "ok": False, "say": "다시 돌릴 실패한 실행이 없어요."})
                    continue
                args = ["run", "rerun", str(det["run"]), "--repo", repo, "--failed"]
            else:
                raise Bad(404, "그런 동작은 없어요.")
            rc, out, err = gh(args, cwd=s["origin"], timeout=90)
            res.append({"site": s.get("name"), "number": int(num), "ok": rc == 0, "error": None if rc == 0 else (err or out).strip()[-300:]})
            if rc == 0:
                store.note(jid, "PR #%s %s" % (num, {"close": "닫았어요", "reopen": "다시 열었어요", "ready": "검토 받을 준비로 바꿨어요",
                                                      "edit": "고쳤어요", "comment": "에 댓글을 달았어요", "rerun": "실패한 검사를 다시 돌려요"}[act]), quiet=True)
                if act == "rerun" and s.get("pr_last"):
                    save_site(jid, s["origin"], pr_last=dict(s["pr_last"], checks="running"))
        if act == "rerun":
            drop_cards(jid, "fix")
        store.changed()
        ok = all(r["ok"] for r in res) and bool(res)
        out = {"ok": ok, "results": res}
        if not ok:
            h.send_json(dict(out, error=next((r.get("error") or r.get("say") for r in res if not r["ok"]), "") or "하지 못했어요."), 409)
            return None
        return out

    def r_pr_comments(h, qs, jid):
        out = []
        for s in one(int(jid)):
            got = comments(s)
            n, last = sum(bool(c["body"].strip()) for c in got), s.get("pr_last") or {}
            if last and (last.get("count") or {}).get("talk") != n:
                save_site(int(jid), s["origin"], pr_last=dict(last, count=dict(last.get("count") or {}, talk=n)))
            out += [dict(c, site=s.get("name")) for c in got]
        import prmore
        done = prmore.taken(store, int(jid))
        return {"comments": [dict(c, taken=done.get(c["id"])) for c in out]}

    def r_signals_log(h, qs):
        items = list(store.get(LOG_KEY, None) or [])
        with oops.quiet():
            import signals
            signals.ensure(store)
            why = {"new": "답을 기다려요", "go": "맡겼어요", "skip": "넘겼어요", "gone": "저절로 풀렸어요"}
            for r in store.q("SELECT source, title, state, at FROM signals ORDER BY id DESC LIMIT 200"):
                items.append({"at": r["at"], "source": r["source"], "what": r["title"], "why": why.get(r["state"], r["state"])})
        items.sort(key=lambda x: -float(x.get("at") or 0))
        return {"items": items[:200]}

    replaced = False
    for i, (pat, m, f) in enumerate(srv.ROUTES):
        if pat == r"/site/(\d+)/pr" and m == "POST":
            srv.ROUTES[i] = (pat, m, r_pr_make)
            replaced = True
    adds = [(r"/gh", "GET", r_gh), (r"/gh/setup", "POST", r_gh_setup),
            (r"/site/(\d+)/pr", "GET", r_pr_get), (r"/site/(\d+)/pr/comments", "GET", r_pr_comments),
            (r"/site/(\d+)/pr/(merge|close|reopen|ready|edit|comment|rerun)", "POST", r_pr_act)]
    if not replaced:
        adds.append((r"/site/(\d+)/pr", "POST", r_pr_make))
    if not any(p == r"/signals/log" for p, _, _ in srv.ROUTES):
        adds.append((r"/signals/log", "GET", r_signals_log))
    srv.ROUTES += adds

    hooks.post(store, "state", _state, by="gitpr")
    with oops.quiet():
        import nextact
        hooks.post(nextact, "for_done", _buttons, by="gitpr")
    import signals
    hooks.around(signals, "need_of", lambda nxt, r: _need_of(nxt, r), by="gitpr")
    hooks.around(signals, "go", lambda nxt, st, nid: _go(nxt, st, nid), by="gitpr")
    with oops.quiet():
        import worksite
        if hasattr(worksite, "COMMIT_BODY"):
            worksite.COMMIT_BODY = commit_body
    if os.environ.get("PLOP_GITPR_WATCH") != "0":
        threading.Thread(target=_loop, daemon=True, name="gitpr-watch").start()
    return True
