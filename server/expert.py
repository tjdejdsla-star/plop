"""expert (x-1210): 전문가 모드 자료. 초보 화면이 받는 것은 바꾸지 않고, 전문가 화면이 물을 때만 준다.

같은 plop, 보이는 양만 다르게(Paseo·Orca 참고). 모드는 기기마다(서버에 모드 칸 없음). 새 저장 자리는 만들지 않고
이미 있는 기록(작업 자리 data/site·쓴 양 otel·고른 까닭 jobs.pick·넘김 파일·출력 run/live)을 모아 보여 주기만 한다.

GET  /jobs/N/diff  → {"files": [{"site","path","add","del"}], "sites": [{"name","branch","base_branch","state","range","patch"}]}
GET  /jobs/N/live  → {"tools_say", "counts", "todos", "todo_say", "bg", "bg_running", "compacted"}  (trace2-1211, 하는 중 한 장)
GET  /jobs/N/trace/out?i=k → {"cmd", "out"(전부), "error", "secs"}  (trace2-1211)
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
import calendar
import config

STORE = None
DATA = None
PATCH_MAX = 200_000
_xcache = {}   # 일 번호 → (작업 자리 기록이 바뀐 때, 바뀐 파일들)
_xtodo = {}    # 뒤에서 셀 일 번호
_xlock = threading.Lock()


@oops.give(dict)
def _conf():
    return config.get().get("expert") or {}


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


@oops.give(list)
def _sites(jid):
    import worksite
    return (worksite.load(int(jid)) or {}).get("sites") or []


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


def changed(jid, wait=True):
    """그 일이 바꾼 파일 목록. 작업 자리가 없거나 아직 모르면 None. 기록 파일이 그대로면 다시 세지 않는다.
    wait=False(화면 상태)면 git 을 기다리지 않는다: 지난 값을 주고 뒤에서 센 다음 화면에 다시 알린다."""
    try:
        import worksite
        jid = int(jid)
        mt = os.path.getmtime(worksite.rec_path(jid))
    except Exception:
        return None
    with _xlock:
        hit = _xcache.get(jid)
        if hit and hit[0] == mt:
            return hit[1]
        if not wait:
            if not _xtodo:
                threading.Thread(target=_count_behind, daemon=True, name="expert-count").start()
            _xtodo[jid] = True
            return hit[1] if hit else None
    fs = []
    for s in _sites(jid):
        if s.get("kind", "git") == "git":
            fs += _numstat(s)
    with _xlock:
        _xcache[jid] = (mt, fs)
        if len(_xcache) > 100:
            _xcache.pop(next(iter(_xcache)))
    return fs


def _count_behind():
    left = True
    while left:
        with _xlock:
            jid = next(iter(_xtodo))
        with oops.quiet():
            changed(jid)
        with _xlock:
            _xtodo.pop(jid)
            left = bool(_xtodo)
    STORE.changed()   # 센 것을 열린 화면에


def x_of(jid, wait=True):
    """state.done[].x 숫자 셋."""
    fs = changed(jid, wait)
    return {"files": len(fs), "add": sum(f["add"] for f in fs), "del": sum(f["del"] for f in fs)} if fs else None


READ_T = ("Read", "Glob", "Grep", "LS", "NotebookRead")
EDIT_T = ("Write", "Edit", "MultiEdit", "NotebookEdit")
WEB_T = ("WebFetch", "WebSearch")
AGENT_T = ("Task", "Agent")
_pcache = {}


@oops.give(None, ValueError, TypeError)
def _ts(v):
    """'2026-12-11T01:03:15.162Z' → epoch 초(못 읽으면 None)."""
    v = str(v or "")
    base, _, frac = v.rstrip("Z").partition(".")
    return calendar.timegm(time.strptime(base, "%Y-%m-%dT%H:%M:%S")) + (float("0." + frac) if frac.isdigit() else 0)


def _kind(name):
    n = str(name or "")
    nl = n.lower()
    if n == "Bash" or nl in ("run_command", "command_execution", "execute", "shell", "exec"):
        return "run"
    if n in READ_T or nl in ("read_file", "read", "find_by_name", "grep_search", "list_dir", "view_file", "search"):
        return "read"
    if n in EDIT_T or nl in ("write_file", "edit_file", "file_change", "edit", "write"):
        return "edit"
    if n in WEB_T or nl in ("web_search", "search_web", "web_fetch", "fetch"):
        return "web"
    if n in AGENT_T or nl in ("invoke_subagent", "subagent"):
        return "agent"
    if n == "TodoWrite":
        return "todo"
    return "other"


def tools_say(counts, reads=0, edits=0):
    """321: 쉬운 묶음 한 줄 "파일 5개 살펴봄 · 명령 3번 돌림"."""
    bits = []
    if reads:
        bits.append("파일 %d개 살펴봄" % reads)
    if counts.get("run"):
        bits.append("명령 %d번 돌림" % counts["run"])
    if edits:
        bits.append("파일 %d개 고침" % edits)
    if counts.get("web"):
        bits.append("웹 %d번 찾아봄" % counts["web"])
    if counts.get("agent"):
        bits.append("도우미 %d번 부름" % counts["agent"])
    return " · ".join(bits)


def _parse(data_dir, jid):
    """trace2-1211: 출력(run/live/N/out.jsonl) 끝 3MB 를 한 번 읽어 명령·고친 파일·생각·할 일·배경 작업·압축을 뽑는다(파일이 그대로면 캐시)."""
    p = os.path.join(data_dir, "run", "live", str(int(jid)), "out.jsonl")
    try:
        st = os.stat(p)
    except OSError:
        return None
    key = (p, st.st_size, st.st_mtime)
    hit = _pcache.get(p)
    if hit and hit[0] == key:
        return hit[1]
    try:
        with open(p, "rb") as f:
            if st.st_size > 3_000_000:
                f.seek(st.st_size - 3_000_000)
                f.readline()
            raw = f.read().decode("utf-8", "replace")
    except OSError:
        return None
    import handoff
    cmds, by_id, files, reads, thinking, todos, compact, bg = [], {}, [], [], [], None, [], {}
    page, screen = None, False   # flowb-1211(378) 지금 보는 페이지·화면을 쓰는지
    counts = {}
    for line in raw.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if not isinstance(m, dict):
            continue
        typ, at = m.get("type"), _ts(m.get("timestamp") or m.get("written_at"))
        if typ == "system":
            sub = m.get("subtype")
            if sub == "compact_boundary":   # 337
                meta = m.get("compact_metadata") or {}
                compact.append({"at": at, "trigger": meta.get("trigger"), "tokens": meta.get("pre_tokens")})
            elif sub == "task_started":     # 323·322
                bg[m.get("task_id")] = {"id": m.get("task_id"), "desc": handoff.scrub(str(m.get("description") or "")[:120]),
                                        "status": "running", "started": at, "background": bool(m.get("is_backgrounded"))}
            elif sub in ("task_notification", "task_updated"):
                t = bg.get(m.get("task_id"))
                if t is not None:
                    stt = m.get("status") or (m.get("patch") or {}).get("status")
                    if stt:
                        t["status"] = stt
                        t["ended"] = at
            elif sub == "background_tasks_changed":
                for t in m.get("tasks") or []:
                    x = bg.setdefault(t.get("task_id"), {"id": t.get("task_id"), "desc": handoff.scrub(str(t.get("description") or "")[:120]),
                                                         "status": "running", "started": at})
                    x["background"] = True
            continue
        for c in ((m.get("message") or {}).get("content") or []):
            if not isinstance(c, dict):
                continue
            if typ == "assistant" and c.get("type") == "thinking" and c.get("thinking"):   # 324
                thinking.append({"at": at, "text": handoff.scrub(str(c["thinking"])[:1500])})
            elif typ == "assistant" and c.get("type") == "tool_use":
                inp = c.get("input") or {}
                name = str(c.get("name") or "")
                k = _kind(name)
                counts[k] = counts.get(k, 0) + 1
                u = inp.get("url") if isinstance(inp, dict) else None
                if isinstance(u, str) and u.startswith(("http://", "https://")) and re.search(r"navigate|fetch|browser|goto|visit|open", name, re.I):
                    page = {"url": handoff.scrub(u[:500]), "at": at, "via": name}
                if re.search(r"screenshot|computer|screen", name, re.I):
                    screen = True
                if name == "TodoWrite":   # 325
                    todos = [{"text": handoff.scrub(str(t.get("content") or t.get("activeForm") or "")[:120]), "status": t.get("status") or "pending"}
                             for t in (inp.get("todos") or []) if isinstance(t, dict)]
                    continue
                if name == "Bash":
                    cmd = str(inp.get("command") or "")
                elif name in EDIT_T:
                    cmd = "%s %s" % (name, inp.get("file_path") or "")
                    if inp.get("file_path"):
                        files.append(str(inp["file_path"]))
                else:
                    cmd = "%s %s" % (name, " ".join(str(v) for v in list(inp.values())[:1]))
                    if name in READ_T and (inp.get("file_path") or inp.get("path") or inp.get("pattern")):
                        reads.append(str(inp.get("file_path") or inp.get("path") or inp.get("pattern")))
                item = {"cmd": handoff.scrub(cmd[:400]), "out": "", "error": False, "kind": k, "_at": at, "_full": ""}
                cmds.append(item)
                if c.get("id"):
                    by_id[c["id"]] = item
            elif typ == "user" and c.get("type") == "tool_result":
                item = by_id.get(c.get("tool_use_id"))
                if item is not None:
                    body = c.get("content")
                    if isinstance(body, list):
                        body = "\n".join(str(x.get("text") or "") for x in body if isinstance(x, dict))
                    full = str(body or "")
                    item["out"] = handoff.scrub(full[:600])
                    item["_full"] = full[:200_000]
                    item["error"] = bool(c.get("is_error"))
                    if at and item.get("_at"):
                        item["secs"] = round(max(0.0, at - item["_at"]), 1)   # 322
                    if len(full) > 600:
                        item["more"] = len(full)
    done_n = sum(1 for t in todos or [] if t["status"] == "completed")
    out = {"cmds": cmds, "files": list(dict.fromkeys(files)), "counts": counts,
           "tools_say": tools_say(counts, len(set(reads)), len(set(files))),
           "thinking": thinking[-20:], "todos": todos, "todo_say": ("%d/%d 마침" % (done_n, len(todos))) if todos else "",
           "compacted": compact, "bg": list(bg.values())[-20:], "page": page, "screen": screen}
    _pcache[p] = (key, out)
    if len(_pcache) > 50:
        _pcache.pop(next(iter(_pcache)))
    return out


def _pub(c):
    return {k: v for k, v in c.items() if not k.startswith("_")}


def _db_trace(jid):
    """plopfix-659: out.jsonl 이 없거나(Gemini ACP·3일 경과) 형식이 다른 엔진(Codex)은 store.tool_calls 에서 뽑는다."""
    if STORE is None or not hasattr(STORE, "tool_calls"):
        return None
    try:
        rows = STORE.tool_calls(int(jid), limit=200)
    except Exception:
        return None
    if not rows:
        return None
    cmds, files, reads, counts = [], [], [], {}
    for r in rows:
        name = str(r.get("tool") or "")
        k = _kind(name)
        counts[k] = counts.get(k, 0) + 1
        if name == "TodoWrite":
            continue
        inp = str(r.get("input") or "").strip()
        cmd = inp if k == "run" and inp else ("%s %s" % (name, inp)).strip()
        fp = str(r.get("file_path") or "").strip()
        if k == "edit" and fp:
            files.append(fp)
        elif k == "read" and (fp or inp):
            reads.append(fp or inp)
        res = str(r.get("result") or "")
        item = {"cmd": cmd[:400], "out": res[:600], "error": r.get("ok") is False, "kind": k, "_full": res}
        if r.get("duration_ms"):
            item["secs"] = round(float(r["duration_ms"]) / 1000.0, 1)
        if len(res) > 600:
            item["more"] = len(res)
        cmds.append(item)
    return {"cmds": cmds, "files": list(dict.fromkeys(files)), "counts": counts,
            "tools_say": tools_say(counts, len(set(reads)), len(set(files))),
            "thinking": [], "todos": None, "todo_say": "", "compacted": [], "bg": [], "page": None, "screen": False}


def _cmds(data_dir, jid, limit=40):
    """출력(run/live/N/out.jsonl) 또는 통합 도구 로그에서 돌린 명령과 결과, 고친 파일."""
    d = _parse(data_dir, jid)
    if not d or not d.get("cmds"):
        d = _db_trace(jid)
    if not d:
        return [], []
    return [_pub(c) for c in d["cmds"][-limit:]], d["files"][-30:]


def cmd_output(jid, i):
    """322 전체 출력 보기: trace 의 명령 i(0부터, 마지막 40개 기준) 의 출력 전부(비밀값 가림)."""
    d = _parse(DATA, jid)
    if not d or not d.get("cmds"):
        d = _db_trace(jid)
    if not d:
        raise KeyError(jid)
    cs = d["cmds"][-40:]
    if not 0 <= int(i) < len(cs):
        raise KeyError(i)
    import handoff
    c = cs[int(i)]
    return {"cmd": c["cmd"], "out": handoff.scrub(c.get("_full") or c.get("out") or ""), "error": c["error"], "secs": c.get("secs")}


def live(jid):
    """321·325·323 하는 중 화면용 가벼운 한 장(초보 화면도 씀)."""
    d = _parse(DATA, jid)
    if not d or (not d.get("tools_say") and not d.get("counts")):
        d = _db_trace(jid) or d or {}
    bg = [b for b in d.get("bg") or [] if b.get("background")]
    return {"tools_say": d.get("tools_say") or "", "counts": d.get("counts") or {}, "todos": d.get("todos") or [],
            "todo_say": d.get("todo_say") or "", "bg": bg, "bg_running": sum(1 for b in bg if b.get("status") == "running"),
            "compacted": len(d.get("compacted") or []), "page": d.get("page"), "screen": bool(d.get("screen"))}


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
    d = _parse(DATA, jid) or _db_trace(jid) or {}
    if steps and d:   # trace2-1211 생각(접힌 블록)·할 일·배경 작업·압축·묶음 한 줄
        steps[-1].update({k: d[k] for k in ("thinking", "todos", "todo_say", "compacted", "bg", "tools_say") if d.get(k)})
    pick = None
    plan_steps = []
    with oops.quiet():
        j = STORE.job(jid) or {}
        pick = j.get("pick") if isinstance(j.get("pick"), dict) else None
        for idx, p in enumerate(j.get("plan") or []):
            if not isinstance(p, dict):
                continue
            ps = {"index": idx, "t": p.get("t") or "", "s": p.get("s") or "w"}
            for k in ("engine", "model", "started", "finished", "dur_ms", "failed_at", "fail_reason"):
                if p.get(k) is not None:
                    ps[k] = p[k]
            plan_steps.append(ps)
    tool_calls = []
    with oops.quiet():
        if STORE is not None and hasattr(STORE, "tool_calls"):
            tool_calls = STORE.tool_calls(jid, limit=200)
    meter = None
    with oops.quiet():
        import otel
        meter = otel.job_meter([jid])
    hp = None
    with oops.quiet():
        import handoff
        p = handoff.md_path(DATA, jid)
        hp = p if os.path.exists(p) else None
    return {"steps": steps, "plan_steps": plan_steps, "tool_calls": tool_calls, "pick": pick, "meter": meter, "handoff": hp}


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
    with oops.quiet():
        import worksite
        rec = worksite.load(int(jid))
        for x in rec.get("sites") or []:
            if x.get("origin") == s["origin"]:
                x["pr"] = url or compare
        worksite.save(rec)
    return {"ok": True, "url": url or compare, "made": bool(url)}


@oops.give(True)
def _pr_ask(origin):   # site-1211 프로젝트 규칙 pr:"never" 면 PR 단추를 내지 않는다(직접 부르는 /site/N/pr 은 그대로)
    import siteopts
    return siteopts.pr_mode(origin) != "never"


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
    if s.get("origin") and _gh_repo(s["origin"]) and _pr_ask(s["origin"]):
        items.append({"id": "x_pr", "label": "PR 만들기", "do": "post", "url": "/site/%d/pr" % n, "body": {"confirm": True},
                      "place": "row", "level": "expert", "ask": "GitHub 에 이 일의 PR 을 만들까요?"})
    return items


def _state(out):
    if _off() or not isinstance(out, dict):
        return None
    for d in out.get("done") or []:
        if isinstance(d, dict) and d.get("id") is not None and "x" not in d:
            x = x_of(d["id"], wait=False)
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

    def r_live(h, qs, jid):   # trace2-1211 초보 화면도 쓰는 하는 중 한 장
        return live(int(jid))

    def r_out(h, qs, jid):
        if _off():
            raise srv.Bad(404, "전문가 모드가 꺼져 있어요.")
        try:
            return cmd_output(int(jid), int((qs.get("i") or ["-1"])[0]))
        except (KeyError, ValueError):
            raise srv.Bad(404, "그 명령의 출력이 없어요.")

    srv.ROUTES += [(r"/jobs/(\d+)/live", "GET", r_live), (r"/jobs/(\d+)/trace/out", "GET", r_out)]
    srv.ROUTES += [(r"/jobs/(\d+)/diff", "GET", r_diff), (r"/jobs/(\d+)/trace", "GET", r_trace),
                   (r"/site/(\d+)/pr", "POST", r_pr)]
    import nextact
    hooks.post(nextact, "for_done", _more, by="expert")
    hooks.post(srv.STORE, "state", _state, by="expert")
