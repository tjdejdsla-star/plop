"""expert (x-1210): 전문가 모드 자료. 초보 화면이 받는 것은 바꾸지 않고, 전문가 화면이 물을 때만 준다.

같은 plop, 보이는 양만 다르게(Paseo·Orca 참고). 모드는 기기마다(서버에 모드 칸 없음). 새 저장 자리는 만들지 않고
이미 있는 기록(작업 자리 data/site·쓴 양 otel·고른 까닭 jobs.pick·넘김 파일·출력 run/live)을 모아 보여 주기만 한다.

GET  /jobs/N/diff  → {"files": [{"site","path","add","del"}], "sites": [{"name","branch","base_branch","state","range","patch"}]}
GET  /jobs/N/trace → {"steps": [{"n","engine","model","kind","started","finished","tokens","cost","cmds":[{"cmd","out","error"}],"files"}],
                      "pick": {...}, "meter": {...}|None, "handoff": 경로|None}
POST /site/N/pr {"confirm": true} → {"ok", "url"} 가지를 올리고 PR (밖으로 나가는 일: 앱이 늘 한 번 묻고 부른다)
state.done[].x = {"files", "add", "del"}  (작업 자리가 있는 일만, 숫자 셋)
결과 단추에 level "expert" 단추 둘(바뀐 것 보기·PR 만들기). 초보 화면은 level 이 expert 인 단추를 그리지 않는다.
끄기: config "expert": {"off": true}. 결과 단추는 config "expert": {"buttons": true} 일 때만(앱이 level 을 거르게 된 뒤).
"""
import oops  # c1-1210
import json
import os
import re
import shutil
import subprocess
import threading
import time

import hooks

STORE = None
DATA = None
PATCH_MAX = 200_000
_xcache = {}
_xlock = threading.Lock()


def _conf():
    try:
        import config
        return config.get().get("expert") or {}
    except Exception:
        return {}


def _off():
    return bool(_conf().get("off"))


def _git(cwd, *a, timeout=30):
    try:
        r = subprocess.run(["git", "-C", cwd] + list(a), capture_output=True, text=True, timeout=timeout)
    except (OSError, subprocess.TimeoutExpired):
        return 1, ""
    return r.returncode, r.stdout


def _range(s):
    """합쳤으면 마지막 합치기 전·후, 아직이면 원본 가지...일 가지."""
    if s.get("rounds"):
        r = s["rounds"][-1]
        if r.get("before") and r.get("merge"):
            return "%s..%s" % (r["before"], r["merge"])
    if s.get("base") and s.get("branch"):
        return "%s...%s" % (s["base"], s["branch"])
    return "%s...%s" % (s.get("base_branch") or "HEAD", s.get("branch") or "HEAD")


def _numstat(s):
    out = []
    origin = s.get("origin") or ""
    if not os.path.isdir(origin):
        return out
    rc, txt = _git(origin, "diff", "--numstat", _range(s))
    for line in (txt or "").splitlines():
        parts = line.split("\t", 2)
        if len(parts) == 3:
            add, dele, path = parts
            out.append({"site": s.get("name"), "path": path, "add": int(add) if add.isdigit() else 0,
                        "del": int(dele) if dele.isdigit() else 0, "binary": add == "-"})
    return out


def _sites(jid):
    try:
        import worksite
        return (worksite.load(int(jid)) or {}).get("sites") or []
    except Exception:
        return []


def diff(jid):
    import handoff
    files, sites = [], []
    for s in _sites(jid):
        if s.get("kind", "git") != "git":
            continue
        files += _numstat(s)
        patch = ""
        if os.path.isdir(s.get("origin") or ""):
            rc, patch = _git(s["origin"], "diff", _range(s), timeout=60)
        cut = len(patch) > PATCH_MAX
        sites.append({"name": s.get("name"), "branch": s.get("branch"), "base_branch": s.get("base_branch"), "state": s.get("state"),
                      "range": _range(s), "patch": handoff.scrub(patch[:PATCH_MAX]), "cut": cut})
    return {"files": files, "sites": sites}


def x_of(jid):
    """state.done[].x 숫자 셋. 기록 파일이 바뀌지 않았으면 셈을 다시 하지 않는다."""
    try:
        import worksite
        p = worksite.rec_path(int(jid))
        mt = os.path.getmtime(p)
    except (OSError, Exception):
        return None
    with _xlock:
        hit = _xcache.get(jid)
        if hit and hit[0] == mt:
            return hit[1]
    fs = []
    for s in _sites(jid):
        if s.get("kind", "git") == "git":
            fs += _numstat(s)
    x = {"files": len(fs), "add": sum(f["add"] for f in fs), "del": sum(f["del"] for f in fs)} if fs else None
    with _xlock:
        _xcache[jid] = (mt, x)
        if len(_xcache) > 500:
            _xcache.pop(next(iter(_xcache)))
    return x


def _cmds(data_dir, jid, limit=40):
    """출력(run/live/N/out.jsonl)에서 돌린 명령과 결과, 고친 파일."""
    p = os.path.join(data_dir, "run", "live", str(int(jid)), "out.jsonl")
    cmds, by_id, files = [], {}, []
    try:
        size = os.path.getsize(p)
        with open(p, "rb") as f:
            if size > 3_000_000:
                f.seek(size - 3_000_000)
                f.readline()
            raw = f.read().decode("utf-8", "replace")
    except OSError:
        return [], []
    import handoff
    for line in raw.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if not isinstance(m, dict):
            continue
        for c in ((m.get("message") or {}).get("content") or []):
            if not isinstance(c, dict):
                continue
            if m.get("type") == "assistant" and c.get("type") == "tool_use":
                inp = c.get("input") or {}
                name = str(c.get("name") or "")
                if name == "Bash":
                    cmd = str(inp.get("command") or "")
                elif name in ("Write", "Edit", "MultiEdit", "NotebookEdit"):
                    cmd = "%s %s" % (name, inp.get("file_path") or "")
                    if inp.get("file_path"):
                        files.append(str(inp["file_path"]))
                else:
                    cmd = "%s %s" % (name, " ".join(str(v) for v in list(inp.values())[:1]))
                item = {"cmd": handoff.scrub(cmd[:400]), "out": "", "error": False}
                cmds.append(item)
                if c.get("id"):
                    by_id[c["id"]] = item
            elif m.get("type") == "user" and c.get("type") == "tool_result":
                item = by_id.get(c.get("tool_use_id"))
                if item is not None:
                    body = c.get("content")
                    if isinstance(body, list):
                        body = "\n".join(str(x.get("text") or "") for x in body if isinstance(x, dict))
                    item["out"] = handoff.scrub(str(body or "")[:600])
                    item["error"] = bool(c.get("is_error"))
    return cmds[-limit:], list(dict.fromkeys(files))[-30:]


def trace(jid):
    jid = int(jid)
    steps = []
    try:
        rows = STORE.q("SELECT * FROM runs WHERE job_id=? ORDER BY id", (jid,))
    except Exception:
        rows = []
    for i, r in enumerate(rows, 1):
        r = dict(r)
        steps.append({"n": i, "engine": r.get("engine"), "model": r.get("model"), "kind": r.get("kind"),
                      "started": r.get("started"), "finished": r.get("finished"),
                      "tokens": int(r.get("input_tokens") or 0) + int(r.get("output_tokens") or 0),
                      "cost": round(float(r.get("cost") or 0), 4), "cmds": [], "files": []})
    cmds, files = _cmds(DATA, jid)
    if cmds or files:
        if not steps:
            steps.append({"n": 1, "cmds": [], "files": []})
        steps[-1]["cmds"], steps[-1]["files"] = cmds, files   # 출력 파일은 마지막 차례 것이다
    pick = None
    try:
        j = STORE.job(jid) or {}
        pick = j.get("pick") if isinstance(j.get("pick"), dict) else None
    except Exception as _oops_e:
        oops.note(_oops_e)
    meter = None
    try:
        import otel
        meter = otel.job_meter([jid])
    except Exception as _oops_e:
        oops.note(_oops_e)
    hp = None
    try:
        import handoff
        p = handoff.md_path(DATA, jid)
        hp = p if os.path.exists(p) else None
    except Exception as _oops_e:
        oops.note(_oops_e)
    return {"steps": steps, "pick": pick, "meter": meter, "handoff": hp}


def _gh_repo(origin):
    rc, url = _git(origin, "remote", "get-url", "origin")
    m = re.search(r"github\.com[:/]+([^/\s]+)/([^/\s]+?)(?:\.git)?\s*$", url or "")
    return (m.group(1), m.group(2)) if m else None


def pr(jid, title=""):
    """가지를 올리고 PR 을 만든다. gh 가 없거나 안 되면 PR 만드는 GitHub 주소를 돌려준다(누르면 그 자리에서 만듦)."""
    sites = [s for s in _sites(jid) if s.get("kind", "git") == "git" and s.get("branch") and os.path.isdir(s.get("origin") or "")]
    if not sites:
        return {"ok": False, "error": "이 일에는 올릴 작업 자리가 없어요."}
    s = sites[-1]
    repo = _gh_repo(s["origin"])
    if not repo:
        return {"ok": False, "error": "GitHub 저장소가 아니라 PR 을 만들 수 없어요."}
    rc, _ = _git(s["origin"], "push", "-u", "origin", s["branch"], timeout=120)
    if rc != 0:
        return {"ok": False, "error": "가지를 GitHub 에 올리지 못했어요. Mac 의 git 로그인을 확인해 주세요."}
    base = s.get("base_branch") or "main"
    compare = "https://github.com/%s/%s/compare/%s...%s?expand=1" % (repo[0], repo[1], base, s["branch"])
    url = ""
    gh = shutil.which("gh")
    if gh:
        try:
            r = subprocess.run([gh, "pr", "create", "--head", s["branch"], "--base", base, "--title", ("plop #%d %s" % (int(jid), title or s.get("title") or "")).strip()[:120],
                                "--body", "plop 이 일 #%d 에서 만든 바뀜이에요." % int(jid)], cwd=s["origin"], capture_output=True, text=True, timeout=60)
            m = re.search(r"https://github\.com/\S+/pull/\d+", (r.stdout or "") + (r.stderr or ""))
            url = m.group(0) if m else ""
        except (OSError, subprocess.TimeoutExpired):
            url = ""
    try:
        import worksite
        rec = worksite.load(int(jid))
        for x in rec.get("sites") or []:
            if x.get("origin") == s["origin"]:
                x["pr"] = url or compare
        worksite.save(rec)
    except Exception as _oops_e:
        oops.note(_oops_e)
    return {"ok": True, "url": url or compare, "made": bool(url)}


def _more(items, done, rep, ctx):
    """결과 단추에 전문가용을 '표시'만 해서 더한다."""
    try:
        n = int(done.get("id"))
    except (TypeError, ValueError):
        return items
    if _off() or not _conf().get("buttons") or not _sites(n):   # COMPAT(앱이 level expert 를 거르면 buttons 켜고 이 조건 지움)
        return items   # 단추는 앱이 level expert 를 거르게 된 뒤에 켠다(config expert.buttons true). 그 전엔 옛 앱 초보 화면에 보이니까
    items = list(items or [])
    items.append({"id": "x_diff", "label": "바뀐 것 보기", "do": "open", "url": "/jobs/%d/diff" % n, "place": "row", "level": "expert"})
    s = _sites(n)[-1]
    if s.get("origin") and _gh_repo(s["origin"]):
        items.append({"id": "x_pr", "label": "PR 만들기", "do": "post", "url": "/site/%d/pr" % n, "body": {"confirm": True},
                      "place": "row", "level": "expert", "ask": "GitHub 에 이 일의 PR 을 만들까요?"})
    return items


def _state(out):
    if _off() or not isinstance(out, dict):
        return None
    for d in out.get("done") or []:
        if isinstance(d, dict) and d.get("id") is not None and "x" not in d:
            x = x_of(d["id"])
            if x:
                d["x"] = x
    return None


def install(srv):
    global STORE, DATA
    STORE, DATA = srv.STORE, srv.DATA

    def r_diff(h, qs, jid):
        if _off():
            raise srv.Bad(404, "전문가 모드가 꺼져 있어요.")
        return diff(jid)

    def r_trace(h, qs, jid):
        if _off():
            raise srv.Bad(404, "전문가 모드가 꺼져 있어요.")
        return trace(jid)

    def r_pr(h, qs, jid):
        d = h.body() or {}
        if not d.get("confirm"):
            raise srv.Bad(400, "PR 은 한 번 묻고 만들어요(confirm 이 없어요).")
        j = STORE.job(int(jid)) or {}
        out = pr(jid, j.get("title") or "")
        if not out.get("ok"):
            raise srv.Bad(409, out.get("error") or "PR 을 만들지 못했어요.")
        STORE.note(int(jid), "PR 을 %s: %s" % ("만들었어요" if out.get("made") else "만들 주소를 열었어요", out["url"]), quiet=True)
        return out

    srv.ROUTES += [(r"/jobs/(\d+)/diff", "GET", r_diff), (r"/jobs/(\d+)/trace", "GET", r_trace),
                   (r"/site/(\d+)/pr", "POST", r_pr)]
    import nextact
    hooks.post(nextact, "for_done", _more, by="expert")
    hooks.post(srv.STORE, "state", _state, by="expert")
