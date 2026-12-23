# -*- coding: utf-8 -*-
"""이 컴퓨터에 열려 있는 AI 세션 현황 (v1.12). AI 를 쓰지 않고 이미 있는 기록만 읽는다.

지금 읽는 것: Claude Code 가 세션마다 남기는 `~/.claude/sessions/<번호>.json`
(이름, 폴더, 일하는 중인지, 마지막으로 움직인 때). 같은 폴더의 `.key` 파일은 비밀이라 열지 않는다.
다른 AI 의 세션은 SOURCES 에 읽는 함수를 하나 더하면 된다.

    summary() -> {"total", "busy", "idle", "mem_free", "at", "items": [
        {"id", "name", "where", "state": "busy"|"idle"|"wait", "moved": 초, "started": 초, "app", "engine"}]}
"""
from __future__ import annotations
import json
import os
import re
import subprocess
import sys
import threading
import time

import config
import macproc

_LOCK = threading.Lock()
_CACHE = {"at": 0.0, "out": None}
_MEM = {"at": 0.0, "pct": None}
KEEP = 5.0  # 초. 화면이 자주 물어도 이 안에서는 다시 읽지 않는다
MAX_FILE = 64 * 1024


def _dir():
    c = (config.get().get("sessions") or {}) if isinstance(config.get().get("sessions"), dict) else {}
    return os.path.expanduser(str(c.get("dir") or os.environ.get("PLOP_SESSIONS_DIR") or "~/.claude/sessions"))


def _alive(pid) -> bool:
    try:
        os.kill(int(pid), 0)
        return True
    except PermissionError:
        return True
    except Exception:
        return False


def where(cwd: str) -> str:
    """폴더 경로 → 사람이 알아볼 짧은 이름. 작업용 갈래(worktrees)는 원래 프로젝트 이름으로."""
    p = str(cwd or "").rstrip("/")
    if not p:
        return ""
    m = re.search(r"/([^/]+)/\.claude/worktrees/", p + "/")
    if m:
        return m.group(1)
    if "/scratch-workspaces/" in p or "/scratch-" in p:
        return "임시 작업 자리"
    home = os.path.expanduser("~")
    if p == home:
        return "홈 폴더"
    return os.path.basename(p)


_STATE = {"busy": "busy", "running": "busy", "working": "busy", "idle": "idle", "waiting": "wait", "blocked": "wait", "needs_input": "wait"}


def _claude(now):
    out, d = [], _dir()
    try:
        names = [n for n in os.listdir(d) if n.endswith(".json")]
    except OSError:
        return out
    for n in names[:200]:
        path = os.path.join(d, n)
        try:
            if os.path.getsize(path) > MAX_FILE:
                continue
            with open(path, encoding="utf-8") as f:
                s = json.load(f)
        except Exception:
            continue
        if not isinstance(s, dict) or not s.get("pid") or not _alive(s["pid"]):
            continue  # 끝난 세션의 남은 기록
        moved = (s.get("statusUpdatedAt") or s.get("updatedAt") or s.get("startedAt") or 0) / 1000.0
        out.append({
            "id": str(s.get("sessionId") or s["pid"])[:8],
            "name": str(s.get("name") or where(s.get("cwd")) or "이름 없는 세션")[:80],
            "where": where(s.get("cwd")),
            "state": _STATE.get(str(s.get("status") or "").lower(), "idle"),
            "moved": max(0, int(now - moved)) if moved else None,
            "started": max(0, int(now - (s.get("startedAt") or 0) / 1000.0)) if s.get("startedAt") else None,
            "app": {"claude-desktop": "Claude 앱", "cli": "터미널", "sdk-cli": "터미널"}.get(str(s.get("entrypoint") or ""), "Claude Code"),
            "engine": "claude",
        })
    return out


SOURCES = [_claude]


def mem_free():
    """남은 메모리 비율(%). 알 수 없으면 None. macOS 에서만, 30초에 한 번."""
    now = time.time()
    if now - _MEM["at"] < 30:
        return _MEM["pct"]
    pct = None
    if sys.platform == "darwin":
        try:
            pct = (macproc.memory() or {}).get("free")
        except Exception:
            pct = None
    if sys.platform == "darwin" and pct is None:
        try:
            r = subprocess.run(["/usr/bin/memory_pressure", "-Q"], capture_output=True, text=True, timeout=4)
            m = re.search(r"free percentage:\s*(\d+)%", r.stdout)
            pct = int(m.group(1)) if m else None
        except Exception:
            pct = None
    _MEM.update(at=now, pct=pct)
    return pct


def summary(fresh=False):
    now = time.time()
    with _LOCK:
        if not fresh and _CACHE["out"] is not None and now - _CACHE["at"] < KEEP:
            return _CACHE["out"]
        items = []
        for src in SOURCES:
            try:
                items.extend(src(now))
            except Exception:
                continue
        order = {"wait": 0, "busy": 1, "idle": 2}
        items.sort(key=lambda x: (order.get(x["state"], 3), x["moved"] if x["moved"] is not None else 1e9))
        out = {"total": len(items), "busy": sum(1 for x in items if x["state"] == "busy"),
               "wait": sum(1 for x in items if x["state"] == "wait"),
               "idle": sum(1 for x in items if x["state"] == "idle"),
               "mem_free": mem_free(), "at": int(now), "items": items}
        _CACHE.update(at=now, out=out)
        return out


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


def text(limit=12):
    """대화 AI 와 /status.txt 에 넣는 글."""
    s = summary()
    if not s["total"]:
        return "열려 있는 세션 없음"
    head = "열려 있는 세션 %d개 (일하는 중 %d개" % (s["total"], s["busy"])
    if s["wait"]:
        head += ", 내 차례 %d개" % s["wait"]
    head += ", 쉬는 중 %d개)" % s["idle"]
    if s["mem_free"] is not None:
        head += " · 남은 메모리 %d%%" % s["mem_free"]
    lines = [head]
    word = {"busy": "일하는 중", "wait": "내 차례", "idle": "쉬는 중"}
    for x in s["items"][:limit]:
        lines.append("- %s [%s] %s · %s" % (x["name"], x["where"], word.get(x["state"], ""), _ago(x["moved"])))
    if s["total"] > limit:
        lines.append("- 그 밖에 %d개" % (s["total"] - limit))
    return "\n".join(lines)
