# -*- coding: utf-8 -*-
"""다른 곳에서 한 AI 대화 (chats-1211, 대조 2차: 226·301·351·352·619).

터미널에서 쓴 Claude Code(~/.claude/projects)·Codex(~/.codex/sessions) 대화 기록을 읽기만 해서 찾기에 보여 주고,
고르면 그 흐름(폴더·처음 부탁·마지막 몇 마디)을 붙여 plop 새 줄로 이어 맡긴다.
  - 쓰지 않는다(사용자 전역 폴더는 읽기만). plop 이 스스로 돌린 세션(jobs.session_id)·plop 작업 자리 폴더는 뺀다.
  - 남의 세션을 그대로 --resume 하지 않는다(그 대화가 다른 곳에서 이어지는 중일 수 있어서). 요약을 들고 새로 시작한다.
  - 보여 주는 글은 handoff.scrub 로 키·토큰을 가린다.
  - firstrun.py 가 같은 폴더에서 cwd 만 읽는 것과 같은 자리.

API
  GET  /chats?q=                          → {"items": [{engine, id, first, cwd, at}]}
  GET  /chats/<engine>/<id>            → {..., "tail": [{who, text}]}
  POST /chats/<engine>/<id>/continue {text?}   → {"ok", "thread", "parts"}
"""
from __future__ import annotations

import oops  # c1-1210
import glob, json, os, re, time

HOME = os.path.expanduser("~")
_cache = {"at": 0.0, "v": None}
ID_RE = re.compile(r"^[A-Za-z0-9-]{8,80}$")


def _roots():
    return (os.environ.get("PLOP_SESS_CLAUDE") or os.path.join(HOME, ".claude", "projects"),
            os.environ.get("PLOP_SESS_CODEX") or os.path.join(HOME, ".codex", "sessions"))


def _scrub(t):
    try:
        import handoff
        return handoff.scrub(t)
    except Exception:
        return t


def _text_of(content):
    if isinstance(content, str):
        return content
    out = []
    for c in content or []:
        if isinstance(c, dict) and c.get("type") in ("text", "input_text", "output_text") and c.get("text"):
            out.append(str(c["text"]))
    return "\n".join(out)


def _human(t):
    t = (t or "").strip()
    return bool(t) and not t.startswith("<") and not t.startswith("Caveat:") and "[Request interrupted" not in t


def _lines(path, head=True, n=400, tail_bytes=96_000):
    try:
        with open(path, "rb") as f:
            if head:
                for i, l in enumerate(f):
                    if i >= n:
                        break
                    yield l
            else:
                f.seek(0, 2)
                size = f.tell()
                f.seek(max(0, size - tail_bytes))
                if size > tail_bytes:
                    f.readline()
                for l in f:
                    yield l
    except OSError:
        return


def _headless(path, engine):
    """사람이 붙어 쓰지 않은 세션(claude -p·SDK 의 entrypoint sdk-*, codex exec). plop·다른 도구가 부른 것이라 뺀다."""
    try:
        with open(path, "rb") as f:
            for i, raw in enumerate(f):
                if i > 30:
                    break
                try:
                    m = json.loads(raw.decode("utf-8", "replace"))
                except ValueError:
                    continue
                if not isinstance(m, dict):
                    continue
                if engine == "claude" and m.get("entrypoint"):
                    return str(m["entrypoint"]).startswith("sdk")
                if engine == "codex" and m.get("type") == "session_meta":
                    pl = m.get("payload") or {}
                    return pl.get("originator") == "codex_exec" or pl.get("source") == "exec"
    except OSError:
        return False
    return False


def _turns(path, engine, head=True):
    """(누가, 글) 차례와 cwd·id."""
    turns, cwd, sid = [], None, None
    for raw in _lines(path, head):
        try:
            m = json.loads(raw.decode("utf-8", "replace"))
        except ValueError:
            continue
        if not isinstance(m, dict):
            continue
        if engine == "claude":
            cwd = cwd or m.get("cwd")
            sid = sid or m.get("sessionId")
            if m.get("type") in ("user", "assistant") and not m.get("isSidechain"):
                t = _text_of((m.get("message") or {}).get("content"))
                if _human(t):
                    turns.append(("me" if m["type"] == "user" else "ai", t))
        else:
            p = m.get("payload") or {}
            if m.get("type") == "session_meta":
                cwd, sid = p.get("cwd") or cwd, p.get("id") or sid
            elif p.get("type") == "message" and p.get("role") in ("user", "assistant"):
                t = _text_of(p.get("content"))
                if _human(t):
                    turns.append(("me" if p["role"] == "user" else "ai", t))
    return turns, cwd, sid


def _mine(store):
    try:
        return {r[0] for r in store.q("SELECT session_id FROM jobs WHERE session_id IS NOT NULL")}
    except Exception:
        return set()


def _plop_dir(cwd):
    c = str(cwd or "")
    return "/plop-일자리/" in c or "/plop-고치기사본/" in c or "/projects/plop/" in c.rstrip("/") + "/" or "/tmp/" in c or c.startswith("/private/var/")


PLOP_HEAD = ("[지시문]", "[plop 작업 안내]", "[이번 말에 덧붙는 지시]")


def _plop_text(t):
    """plop 이 일 AI 에 보낸 글(Codex 는 jobs.session_id 가 없을 때가 있어 글 머리로도 거른다)."""
    s = str(t or "").lstrip()
    if s.startswith(PLOP_HEAD) or "[plop 작업 안내]" in s[:200]:
        return True
    return s.startswith("[") and 0 < s.find("]") <= 25   # plop 글 머리 꼴 "[검토 맡은 일]"·"[넘겨받은 일]" 등


def listing(store, q="", fresh=False, n=40):
    if fresh or _cache["v"] is None or time.time() - _cache["at"] > 60:
        mine = _mine(store)
        cr, xr = _roots()
        files = [("claude", p) for p in glob.glob(os.path.join(cr, "*", "*.jsonl"))]
        files += [("codex", p) for p in glob.glob(os.path.join(xr, "*", "*", "*", "*.jsonl"))]
        files.sort(key=lambda x: -os.path.getmtime(x[1]) if os.path.exists(x[1]) else 0)
        items = []
        t0 = time.time()
        for eng, p in files[:1500]:   # plop 이 돌린 세션이 위를 채워도 사람 대화까지 닿게(4초 안)
            if time.time() - t0 > 4:
                break
            if _headless(p, eng):
                continue
            turns, cwd, sid = _turns(p, eng)
            sid = sid or os.path.splitext(os.path.basename(p))[0]
            first = next((t for w, t in turns if w == "me"), "")
            if not first or sid in mine or _plop_dir(cwd) or _plop_text(first) or (len(first.strip()) <= 3 and sum(1 for w, _ in turns if w == "me") <= 1):   # 'ok' 같은 한 마디 시험 호출
                continue
            items.append({"engine": eng, "id": sid, "first": _scrub(" ".join(first.split()))[:140], "cwd": cwd or "",
                          "at": os.path.getmtime(p), "_path": p})
            if len(items) >= n:
                break
        _cache.update(at=time.time(), v=items)
    out = _cache["v"]
    if q:
        k = q.lower()
        out = [x for x in out if k in x["first"].lower() or k in x["cwd"].lower()]
    return {"items": [{k2: v for k2, v in x.items() if not k2.startswith("_")} for x in out]}


def _find(store, engine, sid):
    if engine not in ("claude", "codex") or not ID_RE.match(str(sid)):
        raise KeyError(sid)
    if _cache["v"] is None:
        listing(store)
    for x in _cache["v"]:
        if x["engine"] == engine and x["id"] == sid:
            return x
    raise KeyError(sid)


def detail(store, engine, sid):
    x = _find(store, engine, sid)
    turns, _, _ = _turns(x["_path"], engine, head=False)
    tail = [{"who": w, "text": _scrub(" ".join(t.split()))[:300]} for w, t in turns[-6:]]
    return dict({k: v for k, v in x.items() if not k.startswith("_")}, tail=tail)


def carry(store, worker, engine, sid, text=None):
    d = detail(store, engine, sid)
    ask = " ".join(str(text or "").split()) or "이어서 해 줘"
    who = {"claude": "터미널 Claude", "codex": "터미널 Codex"}[engine]
    flow = "\n".join("  %s: %s" % ("사용자" if t["who"] == "me" else "AI", t["text"]) for t in d["tail"])
    body = ("%s\n\n[%s 에서 하던 대화를 plop 에서 이어 한다. 그 대화 기록 자체는 없으니 아래 흐름과 폴더를 보고 이어 간다]\n"
            "- 폴더: %s\n- 처음 부탁: %s\n- 마지막 흐름:\n%s" % (ask, who, d["cwd"] or "(모름)", d["first"], flow))
    import dispatch
    import siteopts
    tid = dispatch.new_thread(store, d["first"][:40] or "이어 하기", siteopts.project_of_dir(d["cwd"]) if d["cwd"] else None)
    out = worker.capture(body, "hub", "task", None)
    dispatch.bind_capture(store, tid, out)
    store.changed()
    return {"ok": True, "thread": tid, "parts": out.get("parts") or []}


def install(srv):
    store, Bad, worker = srv.STORE, srv.Bad, srv.WORKER

    def g(fn):
        def r(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except KeyError:
                raise Bad(404, "그 대화를 찾지 못했어요.")
        return r

    srv.ROUTES += [
        (r"/chats", "GET", lambda h, qs, *a: listing(store, (qs.get("q") or [""])[0], fresh=(qs.get("fresh") or ["0"])[0] == "1")),
        (r"/chats/(claude|codex)/([A-Za-z0-9-]+)", "GET", g(lambda h, qs, e, s: detail(store, e, s))),
        (r"/chats/(claude|codex)/([A-Za-z0-9-]+)/continue", "POST", g(lambda h, qs, e, s: carry(store, worker, e, s, (h.body() or {}).get("text")))),
    ]
    return True
