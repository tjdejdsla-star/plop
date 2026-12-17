# -*- coding: utf-8 -*-
"""room-1217 프로젝트 대화방: 프로젝트마다 하나 있는 메인 대화.

사용자 요청: 프로젝트 안에 들어가 줄을 골라 맡기는 대신, 프로젝트의 대화방에 말하면 plop 이 그 프로젝트 안에서
줄을 열거나 이어 맡기고, 결과·내 차례가 대화방으로 돌아오게. 줄 안에서 직접 맡기는 것은 그대로.

새 저장 자리를 만들지 않는다. 대화방은 이미 있는 기록을 프로젝트별로 모아 보여 주는 한 장이다.
  - 내가 한 말 = entries(일로 간 말) · talk(대화로 간 말, 끝에 "(프로젝트: 이름)" 표시)
  - 맡긴 곳 = thread_items 로 묶인 줄, 결과 = jobs.summary, 내 차례 = asks 의 pending
그래서 예전 일도 옮기지 않고 그대로 대화방의 지난 일로 보인다.
대화방에 말하기는 지금의 POST /capture 에 "(프로젝트: 이름)" 표시를 붙여 보내는 것과 같다(나누는 AI 가 그 프로젝트를 먼저 본다).
보낼 때 어디서 보냈는지 kv room_sent 에 적는다(server.r_capture 끝의 siteopts.on_capture 앞에 끼어듦, server.py 는 그대로):
  capture 몸에 room: "이름" → 대화방에서 한 말(대화로 간 말도 대화방에 보임), thread: 번호 → 줄 안에서 한 말(대화방에 내 말로 다시 보이지 않음, 결과는 보임).
  적기 전의 옛 기록은 일만 보인다: 끝에 프로젝트 표시가 있으면 대화방, 없으면 첫 화면에서 온 말.

API
  GET  /project/P/room?limit=60&before=시각   → {name, items:[…], last, mark, more}
       items: {k:"me", text, at, via:"room"|"home"|"line"?, jobs:[id]}
              {k:"sent", at, entry, lines:[{id, title, state, new}]}     맡긴 줄들 (말 하나에 한 번)
              {k:"start", at, job, line, title}                          일을 시작함
              {k:"step", at, job, line, title, text, i, n}               한 단계 끝남(작은 회색 줄)
              {k:"done", at, job, line, title, text, ok, path}           끝남·멈춤
              {k:"ask", at, id, job, line, title, kind, what, state:"pending"|"answered", note}
              {k:"reply", at, id, text, wait}                            대화로 간 말의 답
  GET  /projects/rooms                        → {items:{이름:{last, mark, at}}}  목록이 프로젝트 이름 아래 한 줄로 씀
"""
from __future__ import annotations
import oops
import json, re, time
from urllib.parse import unquote

SENT_KEY = "room_sent"      # [{"via": "room"|"line", "p"?, "jobs":[…], "talk":[…], "at"}]
SENT_MAX = 600
TAG = re.compile(r"\s*\n?\s*\((?:프로젝트|project)\s*[:：]\s*([^()\n]{1,60})\)\s*$", re.I)
JOBS_MAX = 240



def _steps(j):
    """끝난 단계마다 한 줄(사용자 결정 12-17: 대화방에 단계마다). 마지막 단계는 '끝남'이 대신하니 뺀다."""
    try:
        plan = json.loads(j.get("plan") or "[]")
    except ValueError:
        return []
    if not isinstance(plan, list):
        return []
    n, out = len(plan), []
    for i, s in enumerate(plan[:-1] if j["status"] == "done" else plan):
        if isinstance(s, dict) and s.get("s") == "d" and s.get("finished"):
            out.append({"k": "step", "at": s["finished"], "job": j["id"], "line": j.get("line"),
                        "title": j.get("line_title") or j.get("title") or "", "text": _one(s.get("t"), 80), "i": i + 1, "n": n})
    return out

def _tag_of(text):
    m = TAG.search(str(text or "").split("\n\n[첨부]")[0].rstrip())
    return m.group(1).strip() if m else None


def clean(text):
    s = str(text or "").split("\n\n[첨부]")
    t = TAG.sub("", s[0]).strip()
    return t if t or len(s) < 2 else "붙인 것을 보냈어요"


def _one(s, n=140):
    s = " ".join(str(s or "").split())
    return s if len(s) <= n else s[:n - 1].rstrip() + "…"


def _key(s):
    return re.sub(r"\s+", "", str(s or "")).lower()


def _marks(store):
    """(줄에서 보낸 일, 줄에서 보낸 대화, {대화방 대화 번호: 프로젝트}, {대화방 일 번호: 프로젝트})"""
    lj, lt, rt, rj = set(), set(), {}, {}
    for r in store.get(SENT_KEY) or []:
        if r.get("via") == "line":
            lj.update(int(x) for x in r.get("jobs") or [])
            lt.update(int(x) for x in r.get("talk") or [])
        else:
            for x in r.get("talk") or []:
                rt[int(x)] = r.get("p") or ""
            for x in r.get("jobs") or []:
                rj[int(x)] = r.get("p") or ""
    return lj, lt, rt, rj


def note_sent(store, d, out, *a, **k):
    """siteopts.on_capture 앞: 이 말을 어디서 보냈는지 적어 둔다."""
    if not isinstance(d, dict) or not isinstance(out, dict):
        return None
    th, p = d.get("thread"), d.get("room")
    if th is not None and not isinstance(th, bool):
        via = "line"
    elif isinstance(p, str) and p.strip():
        via = "room"
    else:
        return None
    jobs = [x["id"] for x in out.get("parts") or [] if isinstance(x, dict) and isinstance(x.get("id"), int)]
    tk = out.get("talk") if isinstance(out.get("talk"), dict) else {}
    talk = [x for x in (tk.get("id"),) if isinstance(x, int)]
    if not jobs and not talk:
        return None
    rec = {"via": via, "jobs": jobs, "talk": talk, "at": time.time()}
    if via == "room":
        rec["p"] = " ".join(p.split())[:60]
    rows = list(store.get(SENT_KEY) or [])
    rows.append(rec)
    store.set(SENT_KEY, rows[-SENT_MAX:])
    return None


def _state(store, tid):
    try:
        import dispatch
        return dispatch.thread_state(store, tid)
    except Exception:
        return ""


def _jobs(store, name, before=None, also=()):
    """이 프로젝트의 일 + 대화방에서 보냈는데 나누는 AI 가 다른 프로젝트로 보낸 일(also)."""
    k = _key(name)
    also = [int(x) for x in also][:200]
    gone = "t.deleted_at" if "deleted_at" in {r[1] for r in store.q("PRAGMA table_info(threads)")} else "NULL"   # 휴지통 조각이 없는 판
    rows = store.q("SELECT j.*, i.thread AS line, t.title AS line_title, t.created AS line_created, t.project AS line_project, "
                   + gone + " AS line_gone, e.text AS entry_text, e.src AS entry_src, e.created AS entry_at "
                   "FROM jobs j LEFT JOIN thread_items i ON i.kind='job' AND i.ref=j.id LEFT JOIN threads t ON t.id=i.thread "
                   "LEFT JOIN entries e ON e.id=j.entry_id "
                   "WHERE (REPLACE(LOWER(IFNULL(j.topic,'')),' ','')=? OR REPLACE(LOWER(IFNULL(t.project,'')),' ','')=? OR j.id IN (%s)) "
                   "AND j.created<? ORDER BY j.created DESC LIMIT ?" % ",".join(["?"] * len(also) or ["NULL"]),
                   [k, k] + also + [before or 9e12, JOBS_MAX])
    out = []
    for r in rows:
        r = dict(r)
        if r.get("line_gone"):
            continue
        if r["status"] == "canceled" and not (r.get("summary") or r.get("path")):
            continue   # 합쳐져 거둔 일은 대화방에 남기지 않는다
        out.append(r)
    return out


def _talks(store, name, room_talk, before=None):
    """대화로 간 말: 대화방에서 보낸 것(room_sent 에 적힌 것)과 그 답."""
    k = _key(name)
    ids = [t for t, p in room_talk.items() if _key(p) == k]
    if not ids:
        return [], {}
    mine = [dict(r) for r in store.q("SELECT * FROM talk WHERE id IN (%s) AND at<?" % ",".join("?" * len(ids)), ids + [before or 9e12])]
    replies = {}
    for r in store.q("SELECT * FROM talk WHERE role='hub' AND id>? AND json_valid(extra) AND json_extract(extra,'$.reply_to') IN (%s)"
                     % ",".join("?" * len(ids)), [min(ids)] + ids):
        r = dict(r)
        try:
            to = json.loads(r["extra"] or "{}").get("reply_to")
        except ValueError:
            continue
        replies.setdefault(int(to), []).append(r)
    return mine, replies


def items(store, name, limit=60, before=None):
    line_jobs, line_talk, room_talk, room_jobs = _marks(store)
    k = _key(name)
    jobs = _jobs(store, name, before, [j for j, p in room_jobs.items() if _key(p) == k])
    out = []
    groups = {}
    for j in jobs:
        groups.setdefault(j.get("entry_id") or -j["id"], []).append(j)
    job_ids = [j["id"] for j in jobs]
    asks = {}
    if job_ids:
        for a in store.q("SELECT * FROM asks WHERE job_id IN (%s) AND (status='pending' OR (kind='고르기' AND status='answered'))"
                         % ",".join("?" * len(job_ids)), job_ids):
            asks.setdefault(a["job_id"], []).append(dict(a))
    for _, js in groups.items():
        js.sort(key=lambda j: j["created"] or 0)
        first = js[0]
        at = first.get("entry_at") or first["created"] or 0
        from_line = all(j["id"] in line_jobs for j in js)
        text = clean(first.get("entry_text") or first.get("raw") or first.get("title"))
        if not from_line:
            via = "room" if (first["id"] in room_jobs or _tag_of(first.get("entry_text") or first.get("raw"))) else "home"
            out.append({"k": "me", "text": text, "at": at, "via": via, "jobs": [j["id"] for j in js]})
        lines, seen = [], set()
        for j in js:
            if j.get("line") and j["line"] not in seen:
                seen.add(j["line"])
                lines.append({"id": j["line"], "title": j.get("line_title") or j.get("title") or "",
                              "new": bool(j.get("line_created") and j["line_created"] >= at - 2),
                              "project": j.get("line_project") or ""})   # 다른 프로젝트로 갔으면 화면이 그 이름을 함께 보인다
        if lines and not from_line:
            out.append({"k": "sent", "at": at + 0.001, "entry": first.get("entry_id"), "lines": lines})
        for j in js:
            if j.get("started"):
                out.append({"k": "start", "at": j["started"], "job": j["id"], "line": j.get("line"), "title": j.get("line_title") or j.get("title") or ""})
            out += _steps(j)
            for a in asks.get(j["id"], []):
                out.append({"k": "ask", "at": a["created"] or j["created"], "id": a["id"], "job": j["id"], "line": j.get("line"),
                            "title": j.get("line_title") or j.get("title") or "", "kind": a.get("kind") or "", "what": _one(a.get("what") or a.get("title"), 300),
                            "state": "pending" if a["status"] == "pending" else "answered", "note": _one(a.get("note"), 80) if a["status"] != "pending" else ""})
            if j["status"] in ("done", "failed") and j.get("finished"):
                ok = j["status"] == "done"
                out.append({"k": "done", "at": j["finished"], "job": j["id"], "line": j.get("line"), "title": j.get("line_title") or j.get("title") or "",
                            "text": _one(j.get("summary") if ok else (j.get("error") or "멈췄어요"), 160), "ok": ok, "path": j.get("path") or ""})
    mine, replies = _talks(store, name, room_talk, before)
    for r in mine:
        if r["id"] in line_talk:
            continue
        out.append({"k": "me", "text": clean(r["text"]), "at": r["at"], "via": "room", "talk": r["id"]})
        for rep in replies.get(r["id"], []):
            out.append({"k": "reply", "at": rep["at"] or r["at"], "id": rep["id"], "text": rep["text"] or "", "wait": not rep.get("done", 1)})
    out.sort(key=lambda x: x["at"] or 0)
    more = len(out) > limit
    out = out[-limit:]
    states = {}
    for it in out:   # 줄 상태는 줄마다 한 번만 센다
        for ln in it.get("lines") or []:
            ln["state"] = states.setdefault(ln["id"], _state(store, ln["id"]))
    return {"name": name, "items": out, "more": more, **summary(out)}


def summary(its):
    """프로젝트 이름 아래 한 줄과 점: 마지막 소식, 기다리는 물음이 있으면 me."""
    mark = "me" if any(i["k"] == "ask" and i["state"] == "pending" for i in its) else ""
    last = ""
    at = 0
    for i in reversed(its):
        if i["k"] in ("done", "ask", "reply", "sent"):
            at = i["at"]
            if i["k"] == "done":
                last = ("%s 끝났어요" % i["title"]) if i["ok"] else ("%s 멈췄어요" % i["title"])
            elif i["k"] == "ask":
                last = i["what"] if i["state"] == "pending" else ""
            elif i["k"] == "reply":
                last = _one(i["text"], 60)
            else:
                last = "%s에 맡겼어요" % i["lines"][0]["title"] if len(i["lines"]) == 1 else "%d줄로 나눠 맡겼어요" % len(i["lines"])
            if last:
                break
    return {"last": _one(last, 80), "mark": mark, "at": at}


def rooms(store):
    out = {}
    for p in store.q("SELECT name FROM projects WHERE state='on'"):
        try:
            r = items(store, p["name"], limit=12)
            out[p["name"]] = {"last": r["last"], "mark": r["mark"], "at": r["at"]}
        except Exception as e:
            oops.note(e)
    return {"items": out}


def install(srv):
    store, Bad = srv.STORE, srv.Bad
    try:
        import hooks, siteopts
        hooks.pre(siteopts, "on_capture", note_sent, by="room")
    except Exception as e:
        oops.note(e)

    def r_room(h, qs, p):
        name = unquote(p)
        try:
            lim = max(1, min(200, int((qs.get("limit") or ["60"])[0])))
            before = float((qs.get("before") or ["0"])[0]) or None
        except ValueError:
            raise Bad(400, "limit·before 는 숫자예요.")
        return items(store, name, lim, before)

    srv.ROUTES += [(r"/project/([^/]+)/room", "GET", r_room),
                   (r"/projects/rooms", "GET", lambda h, qs, *a: rooms(store))]
    return True
