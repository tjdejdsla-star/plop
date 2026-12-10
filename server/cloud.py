# -*- coding: utf-8 -*-
"""이 컴퓨터 밖에서 도는 AI 작업의 현황 (v1.13). 클라우드에서 도는 Claude 작업 같은 것.

플롭은 바깥을 직접 들여다보지 못한다. 바깥에 있는 "알리미"가 가끔 목록을 보내 주면 그것을 적어 두고,
이 컴퓨터의 세션 현황(sessions.py)과 나란히 보여 준다. 받은 것은 낡을 수 있으므로 언제 받은 것인지 늘 함께 알린다.

    put(source, items, every=None)   알리미가 보낸 목록을 적는다 (POST /agent/sessions)
    items(now)                       sessions.py 와 같은 모양의 목록 (+ "cloud": True, "url", "stale")
    summary()                        {"total", "busy", "wait", "idle", "at", "age", "stale", "sources", "items"}
    text()                           대화 AI 와 /status.txt 에 넣는 글

받는 모양: {"agent": "cloud", "every": 10800, "items": [{"id", "name", "state", "moved_at"?, "where"?, "url"?, "note"?}]}
state 는 working|busy|running → 일하는 중, blocked|review_ready|needs_input|waiting → 답을 기다리는 중, 그 밖은 쉬는 중.
"""
from __future__ import annotations
import json
import os
import re
import threading
import time

import config

_LOCK = threading.RLock()
_CACHE = {"mtime": None, "data": None}
MAX_ITEMS = 60          # 한 알리미가 보낼 수 있는 줄 수
MAX_SOURCES = 8
STALE_MIN = 6 * 3600    # 알리미가 간격을 말해 주지 않았을 때: 이만큼 지나면 낡았다고 표시
DROP = 3 * 86400        # 이만큼 소식이 없으면 그 알리미의 목록을 버린다
DONE_KEEP = 24 * 3600   # 끝난 작업은 이만큼만 보여 준다
SOURCE_ID = re.compile(r"^[A-Za-z0-9_-]{1,40}$")
_URL = re.compile(r"^https://[A-Za-z0-9.-]+(/[^\s\"'<>]*)?$")
_STATE = {"working": "busy", "busy": "busy", "running": "busy", "active": "busy",
          "blocked": "wait", "review_ready": "wait", "needs_input": "wait", "waiting": "wait", "wait": "wait",
          "done": "idle", "idle": "idle", "stopped": "idle", "completed": "idle", "failed": "idle", "archived": "idle"}
_NOTE = {"review_ready": "확인 기다림", "blocked": "답 기다림", "needs_input": "답 기다림", "failed": "실패", "stopped": "멈춤", "done": "끝남", "completed": "끝남"}


def _path():
    return os.path.join(config.DATA, "cloud-sessions.json")


def _read():
    with _LOCK:
        p = _path()
        try:
            mt = os.path.getmtime(p)
        except OSError:
            mt = None
        if _CACHE["data"] is None or _CACHE["mtime"] != mt:
            data = {}
            if mt is not None:
                try:
                    with open(p, encoding="utf-8") as f:
                        data = json.load(f)
                except Exception:
                    data = {}
            _CACHE.update(mtime=mt, data=data if isinstance(data, dict) else {})
        return json.loads(json.dumps(_CACHE["data"]))


def _write(data):
    os.makedirs(config.DATA, exist_ok=True)
    tmp = _path() + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False)
    os.replace(tmp, _path())
    _CACHE.update(mtime=None, data=None)


def _clean(s, n):
    return " ".join(str(s or "").split())[:n]


def _when(v, now):
    """초(숫자), 밀리초, 또는 2026-11-28T04:46:51Z 같은 글 → 초. 모르면 None. 앞날의 시각은 지금으로 본다."""
    t = None
    if isinstance(v, (int, float)) and v > 0:
        t = float(v) / (1000.0 if v > 1e11 else 1.0)
    elif isinstance(v, str) and v.strip():
        m = re.match(r"^(\d{4})-(\d\d)-(\d\d)[T ](\d\d):(\d\d)(?::(\d\d))?(?:\.\d+)?(Z|[+-]\d\d:?\d\d)?$", v.strip())
        if m:
            import calendar
            y, mo, d, h, mi, s, z = m.groups()
            try:
                t = calendar.timegm((int(y), int(mo), int(d), int(h), int(mi), int(s or 0)))
            except (ValueError, OverflowError):
                return None
            if z and z != "Z":
                off = int(z[1:3]) * 3600 + int(z[-2:]) * 60
                t -= off if z[0] == "+" else -off
    return min(t, now) if t else None


def put(source, items, every=None, now=None):
    """알리미 하나의 목록을 통째로 바꿔 적는다. → 적은 줄 수. 모양이 틀리면 ValueError."""
    now = now or time.time()
    if not isinstance(source, str) or not SOURCE_ID.match(source):
        raise ValueError("알리미 이름은 영문·숫자·-_ 로 40자까지예요.")
    if not isinstance(items, list):
        raise ValueError("items 는 목록이어야 해요.")
    rows = []
    for it in items[:MAX_ITEMS]:
        if not isinstance(it, dict):
            continue
        name = _clean(it.get("name") or it.get("title"), 80)
        if not name:
            continue
        raw = _clean(it.get("state") or it.get("status"), 20).lower()
        url = it.get("url") if isinstance(it.get("url"), str) and _URL.match(it["url"]) and len(it["url"]) < 300 else None
        rows.append({"id": _clean(it.get("id"), 60) or name[:20], "name": name, "raw": raw if raw in _STATE else "",
                     "at": _when(it.get("moved_at") or it.get("last_activity_at") or it.get("updated_at"), now),
                     "where": _clean(it.get("where"), 40), "url": url, "note": _clean(it.get("note"), 80)})
    with _LOCK:
        data = _read()
        srcs = data.get("sources") if isinstance(data.get("sources"), dict) else {}
        srcs = {k: v for k, v in srcs.items() if isinstance(v, dict) and now - (v.get("at") or 0) < DROP}
        if source not in srcs and len(srcs) >= MAX_SOURCES:
            raise ValueError("알리미가 너무 많아요.")
        ev = float(every) if isinstance(every, (int, float)) and 60 <= every <= 7 * 86400 else None
        srcs[source] = {"at": now, "every": ev, "items": rows}
        _write({"sources": srcs})
    return len(rows)


def forget(source):
    with _LOCK:
        data = _read()
        srcs = data.get("sources") if isinstance(data.get("sources"), dict) else {}
        if source in srcs:
            del srcs[source]
            _write({"sources": srcs})
            return True
    return False


def _label(source):
    c = config.get().get("cloud") if isinstance(config.get().get("cloud"), dict) else {}
    lab = (c.get("labels") or {}).get(source) if isinstance(c.get("labels"), dict) else None
    return str(lab)[:40] if lab else "클라우드"


def items(now=None):
    """sessions.py 의 목록과 같은 모양으로. 끝난 지 하루가 지난 것은 뺀다."""
    now = now or time.time()
    out = []
    srcs = _read().get("sources") or {}
    for source, s in srcs.items():
        at = s.get("at") or 0
        if now - at > DROP:
            continue
        stale = now - at > max(STALE_MIN, 2 * (s.get("every") or 0))
        for it in s.get("items") or []:
            state = _STATE.get(it.get("raw") or "", "idle")
            moved = max(0, int(now - it["at"])) if it.get("at") else None
            if state == "idle" and (moved is None or moved > DONE_KEEP):
                continue
            if stale and state == "busy":
                state = "idle"  # 오래된 소식의 "일하는 중"은 믿지 않는다
            out.append({"id": "c:" + str(it.get("id"))[:60], "name": it["name"], "where": it.get("where") or _label(source), "state": state,
                        "moved": moved, "started": None, "app": _label(source), "engine": "claude", "cloud": True,
                        "url": it.get("url"), "note": it.get("note") or _NOTE.get(it.get("raw") or "", ""), "stale": stale, "source": source})
    order = {"wait": 0, "busy": 1, "idle": 2}
    out.sort(key=lambda x: (order.get(x["state"], 3), x["moved"] if x["moved"] is not None else 1e9))
    return out


def source(now):
    """sessions.SOURCES 에 넣는 함수."""
    return items(now)


def summary(now=None):
    now = now or time.time()
    rows = items(now)
    srcs = {k: v for k, v in (_read().get("sources") or {}).items() if now - (v.get("at") or 0) <= DROP}
    at = max([v.get("at") or 0 for v in srcs.values()] or [0])
    line = "클라우드 %d개" % len(rows) if rows else "클라우드 작업 없음"
    busy, wait = sum(1 for x in rows if x["state"] == "busy"), sum(1 for x in rows if x["state"] == "wait")
    if busy:
        line += " · 일하는 중 %d개" % busy
    if wait:
        line += " · 답 기다림 %d개" % wait
    if at:
        line += " · %s 소식" % _ago(int(now - at))
    return {"line": line, "total": len(rows), "busy": sum(1 for x in rows if x["state"] == "busy"), "wait": sum(1 for x in rows if x["state"] == "wait"),
            "idle": sum(1 for x in rows if x["state"] == "idle"), "at": int(at) if at else None, "age": int(now - at) if at else None,
            "stale": bool(rows) and all(x["stale"] for x in rows), "sources": sorted(srcs), "items": rows}


def _ago(sec):
    if sec is None:
        return ""
    if sec < 90:
        return "방금"
    if sec < 3600:
        return "%d분 전" % (sec // 60)
    if sec < 86400:
        return "%d시간 전" % (sec // 3600)
    return "%d일 전" % (sec // 86400)


def text(limit=8):
    s = summary()
    if not s["at"]:
        return "클라우드 작업: 받은 소식 없음"
    head = "클라우드 작업 %d개 (일하는 중 %d개, 내 답을 기다리는 중 %d개) · %s 받은 소식" % (s["total"], s["busy"], s["wait"], _ago(s["age"]))
    if s["stale"]:
        head += " (오래됨)"
    word = {"busy": "일하는 중", "wait": "내 답을 기다리는 중", "idle": "쉬는 중"}
    lines = [head]
    for x in s["items"][:limit]:
        lines.append("- %s · %s%s · %s" % (x["name"], word.get(x["state"], ""), " (%s)" % x["note"] if x["note"] else "", _ago(x["moved"])))
    if s["total"] > limit:
        lines.append("- 그 밖에 %d개" % (s["total"] - limit))
    return "\n".join(lines)
