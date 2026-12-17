"""Mac 저장 공간·메모리 한눈에(2026-12-03 저장 공간 정리 스레드).
설정 > 저장 공간 화면이 GET /controls 의 "storage" 로 받는다. 읽기만 하고 아무것도 바꾸지 않는다.
정리 단추는 그대로 조작판 항목 "tidy" 의 동작(now·all·back)을 쓴다."""
import json
import os
import shutil
import time

import config


def _tidy_dir():
    return os.path.expanduser(str(config.get().get("tidy_dir") or os.path.join(config.workshop_dir(), "projects", "mac-cleanup")))


def _read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def _last_line(path):
    try:
        with open(path, "rb") as f:
            f.seek(0, 2)
            f.seek(max(0, f.tell() - 4096))
            lines = [x for x in f.read().decode("utf-8", "replace").splitlines() if x.strip()]
        return lines[-1] if lines else ""
    except OSError:
        return ""


def snapshot():
    out = {}
    vol = "/System/Volumes/Data" if os.path.isdir("/System/Volumes/Data") else "/"
    try:
        du = shutil.disk_usage(vol)
        out["disk"] = {"total_gb": round(du.total / 1e9), "free_gb": round(du.free / 1e9, 1),
                       "used_pct": round((du.total - du.free) * 100 / du.total) if du.total else 0}
    except OSError:
        pass
    base = _tidy_dir()
    p = _read(os.path.join(base, "data", "pressure.json")) or {}
    if p and time.time() - float(p.get("ts") or 0) < 180:
        try:
            total = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
        except (ValueError, OSError):
            total = 0
        out["memory"] = {"level": p.get("level") or "ok", "free_pct": p.get("free_pct"),
                         "total_gb": round(total / 2 ** 30) if total else None,
                         "swap_gb": round((p.get("swap_used_mb") or 0) / 1024, 1)}
    has = os.path.join(base, "data", "has")
    try:
        with open(has) as f:
            out["cleanable"] = f.read().strip() == "1"
    except OSError:
        out["cleanable"] = False
    line = _last_line(os.path.join(base, "data", "log.txt"))
    if len(line) > 20 and line[4] == "-":
        out["last"] = {"at": line[5:16], "text": line[20:].strip()}
    agent = os.path.expanduser("~/Library/LaunchAgents/app.plop.tidy.plist")
    out["auto"] = os.path.exists(agent)
    try:   # site2-1211(216) plop 작업 자리 N개 · N GB, 치우기는 POST /site/clean
        import worksite
        out["sites"] = worksite.space()
    except Exception:
        pass
    return out
