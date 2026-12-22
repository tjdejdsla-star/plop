# -*- coding: utf-8 -*-
"""첫 실행 한 장 (firstrun-1211, 2026-12-11 사용자 가 안 "한 장" 확정, 명세 ai-system/plop-빠짐없이-대조-1210/넘김/첫-실행-명세.md).

묻지 않는다: 모든 줄에 기본값이 있고 "시작하기" 한 번이면 끝난다. 다른 AI 도구의 설정 파일은 읽기만 한다(쓰지 않음).

GET  /firstrun        → {done_at, ai:[{id,name,ver?,state: ready|login|install, say}], folders:[{path,name,count30,picked}],
                         perm, notify:{asked, allowed?}, awake, view, no_ai?}
                         ai 는 detect.py 가 이미 찾아 둔 것 그대로(새로 찾지 않음).
                         folders 는 깔린 AI 의 지난 기록(~/.claude/projects 의 대화 기록 속 cwd, ~/.codex/sessions 의 첫 줄 cwd)을
                         읽기만 해서 모은 것. 지난 30일 3번 넘게 쓴 것은 picked. 없는 폴더·임시 폴더·plop 작업 자리·집 폴더는 뺌. 많이 쓴 순 5줄.
POST /firstrun        {folders:[path], perm, notify, awake, view} → 고른 폴더를 프로젝트 후보로 잇고 done_at 기록.
POST /firstrun/reset  → 다시 보기(설정 맨 아래 "처음 안내 다시 보기").
POST /firstrun/todo   {close:true} → "처음 해 볼 것" 상자 닫기.

state.firstrun = {show, todo:[{id: send|phone|schedule, done}], no_ai?}
  todo 는 끝낸 뒤에만, 실제 한 일로 저절로 끝남(첫 일 보냄·기기 하나 이어짐·예약 하나 생김). 셋 다 끝나거나 닫으면 빈 배열.
state.done[].took = 맡긴 때부터 끝난 때까지 걸린 초(화면이 "N초 걸렸어요").

기록: kv "firstrun" = {done_at, closed, notify_asked, notify_allowed, folders:[path]}.
"""
from __future__ import annotations

import oops
import glob
import json
import os
import tempfile
import threading
import time

import config
import hooks

KEY = "firstrun"
DAY = 86400
PICK_N = 3          # 지난 30일 이 횟수를 넘게 쓴 폴더는 미리 고름
MAX_FOLDERS = 5
VIEWS = ("simple", "detail")
_cache = {"at": 0, "folders": None}
_TEMPS = {tempfile.gettempdir(), "/tmp", "/private/tmp", "/var/folders", "/private/var/folders"}   # 시험은 비워서 쓴다
_lock = threading.Lock()


# ------------------------------------------------------------------ 기록
def _rec(store):
    r = store.get(KEY)
    return r if isinstance(r, dict) else {}


def _save(store, rec):
    store.set(KEY, rec)


# ------------------------------------------------------------------ AI
def _ai():
    try:
        import detect
        tools = detect.state().get("tools") or []
    except Exception as _oops_e:
        oops.note(_oops_e)
        tools = []
    out = []
    for t in tools:
        if t.get("hide"):
            continue
        st = t.get("state")
        st = st if st in ("ready", "login") else "install"
        d = {"id": t.get("id"), "name": t.get("name"), "state": st, "say": t.get("say") or ""}
        for k in ("ver", "via", "action", "busy", "note"):   # note: 설치·로그인이 안 됐을 때 까닭(firstuse-1222)
            if t.get(k):
                d[k] = t[k]
        out.append(d)
    return out


# ------------------------------------------------------------------ 지난 기록에서 폴더 찾기 (읽기만)
def _home():
    return os.path.expanduser("~")


def _skip(path):
    p = os.path.realpath(path)
    home = os.path.realpath(_home())
    if p in ("/", home) or not os.path.isdir(p):
        return True
    for t in _TEMPS:
        t = os.path.realpath(t)
        if p == t or p.startswith(t.rstrip("/") + "/"):
            return True
    try:
        import worker as wk
        mine = [getattr(wk, "DATA", ""), getattr(wk, "HERE", "")]
        if getattr(wk, "WORK_DIR", "") and p == os.path.realpath(wk.WORK_DIR):
            return True   # plop 의 작업실 자체(그 안 프로젝트 폴더는 그대로)
    except Exception:
        mine = []
    mine += [os.path.join(config.workshop_dir(), "projects", "plop-일자리"), os.path.join(config.workshop_dir(), "tmp"),
             os.path.join(home, "Library"), os.path.join(home, ".claude"), os.path.join(home, ".codex")]
    for m in mine:
        if not m:
            continue
        m = os.path.realpath(m)
        if p == m or p.startswith(m.rstrip("/") + "/"):
            return True
    return False


def _cwd_of_jsonl(path, lines=40):
    """대화 기록 파일 앞부분에서 cwd 를 찾는다. 앞 몇 줄만 읽는다."""
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            for _ in range(lines):
                ln = f.readline()
                if not ln:
                    break
                if '"cwd"' not in ln:
                    continue
                try:
                    o = json.loads(ln)
                except ValueError:
                    continue
                for c in (o.get("cwd"), (o.get("payload") or {}).get("cwd") if isinstance(o.get("payload"), dict) else None):
                    if isinstance(c, str) and c.startswith("/"):
                        return c
    except OSError:
        pass
    return None


def _claude_counts(since, counts):
    root = os.path.join(_home(), ".claude", "projects")
    try:
        dirs = [os.path.join(root, d) for d in os.listdir(root)]
    except OSError:
        return
    for d in dirs:
        try:
            files = [os.path.join(d, f) for f in os.listdir(d) if f.endswith(".jsonl")]
        except OSError:
            continue
        recent = []
        for f in files:
            try:
                mt = os.path.getmtime(f)
            except OSError:
                continue
            if mt >= since:
                recent.append((mt, f))
        if not recent:
            continue
        recent.sort(reverse=True)
        cwd = None
        for _, f in recent[:3]:
            cwd = _cwd_of_jsonl(f)
            if cwd:
                break
        if cwd:
            counts[cwd] = counts.get(cwd, 0) + len(recent)


def _codex_counts(since, counts):
    root = os.path.join(_home(), ".codex", "sessions")
    if not os.path.isdir(root):
        return
    for n in range(31):
        day = time.localtime(time.time() - n * DAY)
        d = os.path.join(root, "%04d" % day.tm_year, "%02d" % day.tm_mon, "%02d" % day.tm_mday)
        for f in glob.glob(os.path.join(d, "*.jsonl"))[:200]:
            try:
                if os.path.getmtime(f) < since:
                    continue
            except OSError:
                continue
            cwd = _cwd_of_jsonl(f, lines=3)
            if cwd:
                counts[cwd] = counts.get(cwd, 0) + 1


def folders(fresh=False):
    """[{path, name, count30, picked}] 많이 쓴 순 MAX_FOLDERS 줄. 10분 기억."""
    with _lock:
        if not fresh and _cache["folders"] is not None and time.time() - _cache["at"] < 600:
            return [dict(x) for x in _cache["folders"]]
    since = time.time() - 30 * DAY
    counts = {}
    for fn in (_claude_counts, _codex_counts):
        try:
            fn(since, counts)
        except Exception as _oops_e:
            oops.note(_oops_e)
    merged = {}
    for p, n in counts.items():
        rp = os.path.realpath(p)
        merged[rp] = merged.get(rp, 0) + n
    rows = [(n, p) for p, n in merged.items() if not _skip(p)]
    rows.sort(key=lambda x: (-x[0], x[1]))
    out = [{"path": p, "name": os.path.basename(p.rstrip("/")) or p, "count30": n, "picked": n > PICK_N} for n, p in rows[:MAX_FOLDERS]]
    with _lock:
        _cache.update(at=time.time(), folders=out)
    return [dict(x) for x in out]


# ------------------------------------------------------------------ 지금 값
def _perm():
    try:
        import permmode
        return permmode.stored()
    except Exception as _oops_e:
        oops.note(_oops_e)
        return "basic"


def _awake_on():
    a = config.get().get("awake")
    return not (isinstance(a, dict) and a.get("on") is False)


def _view():
    v = config.get().get("view")
    return v if v in VIEWS else "simple"


def _no_ai(ai):
    return not any(a.get("state") == "ready" for a in ai)


def get(store):
    import workfolders
    rec = _rec(store)
    ai = _ai()
    out = {"done_at": rec.get("done_at"), "ai": ai, "storage": workfolders.public_home(), "folders": folders(), "perm": _perm(),
           "notify": {"asked": bool(rec.get("notify_asked"))}, "awake": _awake_on(), "view": _view()}
    if rec.get("notify_asked") and rec.get("notify_allowed") is not None:
        out["notify"]["allowed"] = bool(rec["notify_allowed"])
    if _no_ai(ai):
        out["no_ai"] = True
    return out


# ------------------------------------------------------------------ 끝내기
def _link_projects(store, paths):
    """고른 폴더를 프로젝트 후보로: 같은 이름 프로젝트가 없으면 만들고, 폴더 자리를 about 에 적는다."""
    made = []
    now = time.time()
    for p in paths:
        name = os.path.basename(p.rstrip("/"))[:40]
        if not name:
            continue
        try:
            have = bool(store.q("SELECT 1 FROM projects WHERE name=?", (name,)))
            if not have:
                store.x("INSERT INTO projects(name, about, state, created, updated) VALUES(?,?,?,?,?)", (name, "폴더 " + p, "on", now, now))
                made.append(name)
            try:   # proj2-1211(225) 그 폴더를 프로젝트에 묶기(이미 묶은 폴더가 없을 때)
                import siteopts
                if not (siteopts.all_rules().get(name) or {}).get("dir"):
                    siteopts.save_rules(name, {"dir": p})
            except Exception as _oops_e:
                oops.note(_oops_e)
        except Exception as _oops_e:
            oops.note(_oops_e)
    return made


def finish(store, d):
    """POST /firstrun. 틀리면 ValueError."""
    d = d if isinstance(d, dict) else {}
    paths = d.get("folders")
    if paths is None:
        paths = [f["path"] for f in folders() if f["picked"]]
    if not isinstance(paths, list) or not all(isinstance(x, str) for x in paths):
        raise ValueError("folders 는 폴더 경로 목록이어야 해요.")
    paths = [os.path.realpath(os.path.expanduser(x)) for x in paths if x.strip()][:20]
    bad = [x for x in paths if not os.path.isdir(x)]
    if bad:
        raise ValueError("없는 폴더예요: %s" % bad[0])
    patch = {}
    if d.get("perm") is not None:
        import permmode
        patch.update(permmode.patch({"level": d["perm"]}, config.get()))
    if d.get("awake") is not None:
        if not isinstance(d["awake"], bool):
            raise ValueError("awake 는 true 또는 false 여야 해요.")
        cur = config.get().get("awake")
        patch["awake"] = dict(cur if isinstance(cur, dict) else {}, on=d["awake"])   # 'plop 켜진 동안 늘' 은 그대로
    if d.get("view") is not None:
        if d["view"] not in VIEWS:
            raise ValueError("view 는 simple 또는 detail 이에요.")
        patch["view"] = d["view"]
    if d.get("notify") is not None and not isinstance(d["notify"], bool):
        raise ValueError("notify 는 true 또는 false 여야 해요.")
    if patch:
        config.save(patch)
    rec = _rec(store)
    rec.update(done_at=int(time.time()), closed=False, folders=paths)
    if d.get("notify") is not None:
        rec.update(notify_asked=True, notify_allowed=bool(d["notify"]))
    _save(store, rec)
    made = _link_projects(store, paths)
    store.changed()
    out = get(store)
    out["projects"] = made
    return out


def reset(store):
    rec = _rec(store)
    rec.pop("done_at", None)
    rec.update(closed=False, reset=True)
    _save(store, rec)
    store.changed()
    return get(store)


# ------------------------------------------------------------------ 처음 해 볼 것
def _todo(store, rec):
    if not rec.get("done_at") or rec.get("closed"):
        return []
    since = rec["done_at"]
    sent = phone = sched = False
    try:
        sent = bool(store.q("SELECT 1 FROM jobs WHERE created>=? LIMIT 1", (since,))) or \
            bool(store.q("SELECT 1 FROM talk WHERE role='me' AND at>=? LIMIT 1", (since,)))
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        from channels import apns
        phone = bool(apns.PUSH.devices()) or bool(getattr(apns, "_link_count", lambda: 0)())
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        sched = bool(store.q("SELECT 1 FROM sched WHERE created>=? AND IFNULL(src,'')!='plop' LIMIT 1", (since,)))   # plop 이 스스로 둔 예약(하루 정리 등)은 치지 않는다
    except Exception:
        sched = False
    todo = [{"id": "send", "done": sent}, {"id": "phone", "done": phone}, {"id": "schedule", "done": sched}]
    return [] if all(t["done"] for t in todo) else todo


def _took(store, ids):
    """끝난 일에 걸린 시간(초) {일 번호: [새 결과부터]}. 맡긴 때부터 끝난 때까지이고, 이어 시킨 결과는 그 말을 한 때부터 센다
    (firstuse-1222: 처음 맡긴 때부터 세면 결과를 보고 쉬던 시간까지 들어가고, 앞 결과의 시간도 함께 늘어났다)."""
    import talkreply
    marks = ",".join("?" * len(ids))
    begun = {r["id"]: [float(r["created"])] for r in store.q("SELECT id, created FROM jobs WHERE id IN (%s)" % marks, tuple(ids)) if r["created"]}
    recs = store.get(talkreply.ROUNDS) or {}
    for jid, at in begun.items():
        at += [float(r["at"]) for r in recs.get(str(jid)) or [] if isinstance(r, dict) and r.get("at")]
    out = {}
    for r in store.q("SELECT job_id, at FROM done WHERE job_id IN (%s) ORDER BY at DESC, id DESC" % marks, tuple(ids)):
        first = [a for a in begun.get(r["job_id"], ()) if a <= float(r["at"] or 0)]
        out.setdefault(r["job_id"], []).append(int(round(float(r["at"]) - max(first))) if first else None)
    return out


def state_part(store, out):
    try:
        rec = _rec(store)
        fr = {"show": not rec.get("done_at"), "todo": _todo(store, rec)}
        try:   # 첫 안내가 끝난 뒤에도 알린다: 화면이 'AI 를 하나 이어 주세요' 띠를 띄운다
            import detect
            if not detect.ready_names():
                fr["no_ai"] = True
        except Exception as _oops_e:
            oops.note(_oops_e)
        out["firstrun"] = fr
        ids = [d["id"] for d in out.get("done") or [] if d.get("id")]
        if ids:
            took = _took(store, ids)
            for d in out["done"]:
                left = took.get(d.get("id"))
                if left:
                    sec = left.pop(0)
                    if sec is not None:
                        d["took"] = sec
    except Exception as _oops_e:
        oops.note(_oops_e)
    return out


def install(srv):
    store, Bad = srv.STORE, srv.Bad
    try:   # 이미 써 온 plop(일 기록이 있음)은 첫 실행을 끝낸 것으로 친다. 다시 보기는 설정 맨 아래에서
        rec = _rec(store)
        if "done_at" not in rec and not rec.get("reset") and store.q("SELECT 1 FROM jobs LIMIT 1"):
            rec.update(done_at=int(time.time()), closed=True, auto=True)
            _save(store, rec)
    except Exception as _oops_e:
        oops.note(_oops_e)
    hooks.post(store, "state", lambda out: state_part(store, out), by="firstrun")

    def r_get(h, qs):
        return get(store)

    def r_post(h, qs):
        try:
            return finish(store, h.body() or {})
        except ValueError as e:
            raise Bad(400, str(e))

    def r_reset(h, qs):
        return reset(store)

    def r_todo(h, qs):
        d = h.body() or {}
        rec = _rec(store)
        rec["closed"] = bool(d.get("close", True))
        _save(store, rec)
        store.changed()
        return {"ok": True, "todo": _todo(store, rec)}

    srv.ROUTES += [(r"/firstrun", "GET", r_get), (r"/firstrun", "POST", r_post),
                   (r"/firstrun/reset", "POST", r_reset), (r"/firstrun/todo", "POST", r_todo)]
    return True
