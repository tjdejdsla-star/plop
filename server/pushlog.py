# -*- coding: utf-8 -*-
"""보낸 푸시와 거른 푸시를 한 줄씩 남긴다 (notif-1217). data/push-log.jsonl, 30일 지나면 지움.

한 줄: {"at": "YYYY-MM-DD HH:MM:SS", "kind", "level", "key", "thread", "src", "title"(60자), "sent": bool, "why", "devices"}
기기 번호·열쇠·알림 내용 전문은 적지 않는다.
GET /push/log?days=7 → {"days": {날짜: {종류: {"sent": n, "skip": n}}}, "why": {까닭: n}, "recent": [최근 50줄]}
"""
from __future__ import annotations
import json, os, threading, time
from collections import Counter, defaultdict

import config

KEEP_DAYS = 30
_lock = threading.Lock()
_pruned = [0.0]


def path():
    return os.path.join(config.DATA, "push-log.jsonl")


def _line(s, n=60):
    s = " ".join(str(s or "").split("\n")[0].split())
    return s if len(s) <= n else s[:n - 1] + "…"


def add(kind, level=None, key=None, thread=None, src=None, title=None, sent=False, why="", devices=0, now=None):
    now = now or time.time()
    row = {"at": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(now)), "kind": str(kind or ""), "level": level,
           "key": str(key or "")[:120] or None, "thread": thread, "src": str(src or "")[:40] or None,
           "title": _line(title), "sent": bool(sent), "why": str(why or "")[:40], "devices": int(devices or 0)}
    try:
        with _lock:
            os.makedirs(os.path.dirname(path()), exist_ok=True)
            with open(path(), "a", encoding="utf-8") as f:
                f.write(json.dumps(row, ensure_ascii=False) + "\n")
            if now - _pruned[0] > 3600:
                _pruned[0] = now
                _prune(now)
    except OSError:
        pass
    return row


def _prune(now):
    edge = time.strftime("%Y-%m-%d", time.localtime(now - KEEP_DAYS * 86400))
    try:
        with open(path(), encoding="utf-8") as f:
            lines = f.readlines()
    except OSError:
        return
    keep = [x for x in lines if _day(x) >= edge]
    if len(keep) != len(lines):
        tmp = path() + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            f.writelines(keep)
        os.replace(tmp, path())


def _day(line):
    try:
        return json.loads(line)["at"][:10]
    except (ValueError, KeyError, TypeError):
        return ""


def read(days=7, now=None):
    edge = time.strftime("%Y-%m-%d", time.localtime((now or time.time()) - max(0, days - 1) * 86400))
    out = []
    try:
        with open(path(), encoding="utf-8") as f:
            for x in f:
                try:
                    r = json.loads(x)
                except ValueError:
                    continue
                if str(r.get("at", ""))[:10] >= edge:
                    out.append(r)
    except OSError:
        pass
    return out


def summary(days=7, now=None):
    rows = read(days, now)
    by = defaultdict(lambda: defaultdict(lambda: {"sent": 0, "skip": 0}))
    why = Counter()
    for r in rows:
        by[r["at"][:10]][r["kind"]]["sent" if r["sent"] else "skip"] += 1
        if not r["sent"]:
            why[r.get("why") or "-"] += 1
    return {"days": {d: dict(v) for d, v in sorted(by.items())}, "why": dict(why.most_common()), "recent": rows[-50:][::-1]}


def install(routes, bad):
    def r_log(h, qs):
        try:
            days = max(1, min(KEEP_DAYS, int((qs.get("days") or ["7"])[0])))
        except ValueError:
            raise bad(400, "days 는 1~30 사이 숫자여야 해요.")
        return summary(days)
    routes += [(r"/push/log", "GET", r_log)]
