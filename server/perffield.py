# -*- coding: utf-8 -*-
"""perffield (플롭-817, 12-17 사용자 "헤르츠 떨어지는 부분들이 많아 무조건 해결"): 앱이 보내는 끊김 기록.

TestFlight·개발 판 앱이 높은 주사율로 움직이는 동안만, 화면 이름별로 그린 장 수·늦은 장 수·빠진 장 수·가장 늦은 장(ms)을 센다.
글·사진·사람 정보는 받지 않는다(숫자와 화면 이름만). 1분마다 한 묶음.

API
  POST /perf/hitch {"build", "device", "hz", "screens": [{"name", "frames", "late", "lost", "worst", "appLate"}]}
  GET  /perf/hitch?days=3  → {"screens": [{"name", "frames", "late", "lost", "worst", "appLate", "lostPct"}], "devices", "since"}
                              빠진 장이 많은 화면부터. 고칠 차례를 정할 때 본다.
기록: data/perf/hitch.jsonl (한 줄 = 받은 묶음 하나, 2MB 넘으면 앞 절반을 버림)
"""
from contextlib import suppress
import json
import os
import re
import threading
import time

LOCK = threading.Lock()
LIMIT = 2 * 1024 * 1024
_NAME = re.compile(r"[^0-9A-Za-z._:/-]")


def _path(srv):
    return os.path.join(srv.DATA, "perf", "hitch.jsonl")


def _num(v, hi):
    try:
        v = float(v)
    except (TypeError, ValueError):
        return 0
    return 0 if v != v or v < 0 else min(v, hi)


def clean(d):
    """받은 묶음에서 숫자와 짧은 화면 이름만 남긴다. 쓸 것이 없으면 None."""
    if not isinstance(d, dict):
        return None
    rows = []
    for s in (d.get("screens") or [])[:60]:
        if not isinstance(s, dict):
            continue
        name = _NAME.sub("", str(s.get("name") or ""))[:60]
        frames = int(_num(s.get("frames"), 1e6))
        if not name or not frames:
            continue
        rows.append({"name": name, "frames": frames, "late": int(_num(s.get("late"), 1e6)),
                     "lost": int(_num(s.get("lost"), 1e7)), "worst": round(_num(s.get("worst"), 1e5), 1),
                     "appLate": int(_num(s.get("appLate"), 1e6))})
    if not rows:
        return None
    return {"at": round(time.time(), 1), "build": _NAME.sub("", str(d.get("build") or ""))[:40],
            "device": _NAME.sub("", str(d.get("device") or ""))[:40], "hz": int(_num(d.get("hz"), 1000)),
            "screens": rows}


def add(path, rec):
    with LOCK:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with suppress(OSError):
            if os.path.getsize(path) > LIMIT:
                with open(path, "rb") as f:
                    keep = f.read()[LIMIT // 2:]
                keep = keep[keep.find(b"\n") + 1:]
                with open(path, "wb") as f:
                    f.write(keep)
        with open(path, "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")


def summary(path, days=3.0, now=None):
    since = (now or time.time()) - days * 86400
    tot, devices = {}, set()
    try:
        with open(path, encoding="utf-8") as f:
            lines = f.readlines()
    except OSError:
        lines = []
    for line in lines:
        try:
            rec = json.loads(line)
        except ValueError:
            continue
        if rec.get("at", 0) < since:
            continue
        devices.add("%s %sHz %s" % (rec.get("device", ""), rec.get("hz", 0), rec.get("build", "")))
        for s in rec.get("screens", []):
            t = tot.setdefault(s["name"], {"name": s["name"], "frames": 0, "late": 0, "lost": 0, "worst": 0, "appLate": 0})
            for k in ("frames", "late", "lost", "appLate"):
                t[k] += s.get(k, 0)
            t["worst"] = max(t["worst"], s.get("worst", 0))
    out = sorted(tot.values(), key=lambda t: (-t["lost"], -t["worst"]))
    for t in out:
        t["lostPct"] = round(100.0 * t["lost"] / max(1, t["frames"] + t["lost"]), 1)
    return {"screens": out, "devices": sorted(devices), "since": since}


def install(srv):
    Bad = srv.Bad

    def r_post(h, qs):
        rec = clean(h.body())
        if rec is None:
            raise Bad(400, "끊김 기록이 비어 있어요.")
        add(_path(srv), rec)
        return {"ok": True}

    def r_get(h, qs):
        try:
            days = float((qs.get("days") or ["3"])[0])
        except ValueError:
            days = 3.0
        return summary(_path(srv), max(0.01, min(days, 60)))

    srv.ROUTES += [(r"/perf/hitch", "POST", r_post), (r"/perf/hitch", "GET", r_get)]


if __name__ == "__main__":   # 스스로 점검: python3 perffield.py
    import tempfile
    assert clean({"screens": [{"name": "tab.flow", "frames": 0}]}) is None
    r = clean({"build": "2.0.1 (1)", "hz": 120, "screens": [{"name": "RJobSheet<x>", "frames": 100, "late": 3, "lost": 5, "worst": 41.26}]})
    assert r["screens"][0]["name"] == "RJobSheetx" and r["screens"][0]["worst"] == 41.3 and r["build"] == "2.0.11"
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, "perf", "h.jsonl")
        add(p, r)
        add(p, clean({"screens": [{"name": "tab.flow", "frames": 50, "lost": 9, "worst": 80}]}))
        s = summary(p)
        assert [x["name"] for x in s["screens"]] == ["tab.flow", "RJobSheetx"], s
        assert s["screens"][0]["lostPct"] == round(100 * 9 / 59, 1)
    print("perffield ok")
