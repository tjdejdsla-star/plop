# -*- coding: utf-8 -*-
"""일하는 동안만 Mac 깨워 두기 (awake-1211, 첫 실행 명세 "시작 설정"의 스위치, 설정에도 같은 스위치).

도는 일(일꾼의 active)이 있을 때만 `caffeinate -i -w <plop pid>` 를 띄워 잠자기를 막고, 일이 다 끝나면 끈다.
-w 로 plop 서버에 묶어서 plop 이 꺼지면 caffeinate 도 저절로 끝난다. 화면은 끄지 않는다(-i: 잠자기만 막음).
설정 config "awake": {"on": true, "always": false}(기본: 일할 때만). always 면 plop 이 켜져 있는 동안 늘 깨워 둔다(밖에서 아이폰으로 이을 때).
macOS 가 아니거나 caffeinate 가 없으면 아무것도 안 함.

GET  /awake → {on, always, holding, available}
POST /awake {on?, always?} → 같은 꼴
"""
from __future__ import annotations

import oops
import os
import shutil
import subprocess
import threading
import time

import config

EVERY = 10
_p = {"proc": None, "since": 0}
_W = {"store": None, "wall": 0.0, "mono": 0.0, "since": time.time(), "pm": (0.0, None)}   # 747-1211 잠든 기록
GAP = 90   # 벽시계가 단조 시계보다 이만큼(초) 더 갔으면 그동안 잠들어 있었던 것
_lock = threading.Lock()


def on():
    a = config.get().get("awake")
    return not (isinstance(a, dict) and a.get("on") is False)


def always():
    a = config.get().get("awake")
    return isinstance(a, dict) and a.get("always") is True


def available():
    return bool(shutil.which("caffeinate"))


def holding():
    with _lock:
        p = _p["proc"]
        return bool(p and p.poll() is None)


def _hold():
    with _lock:
        p = _p["proc"]
        if p and p.poll() is None:
            return
        try:
            _p["proc"] = subprocess.Popen(["caffeinate", "-i", "-w", str(os.getpid())], stdin=subprocess.DEVNULL,
                                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            _p["since"] = time.time()
        except OSError as _oops_e:
            oops.note(_oops_e)
            _p["proc"] = None


def _release():
    with _lock:
        p = _p["proc"]
        _p["proc"] = None
    if p and p.poll() is None:
        try:
            p.terminate()
            p.wait(3)
        except Exception as _oops_e:
            oops.note(_oops_e)


def sleep_min():
    """747-1211: pmset 의 잠자기(분). 0 = 잠들지 않음, 모르면 None. 10분 묶음."""
    at, v = _W["pm"]
    if time.time() - at < 600:
        return v
    v = None
    if shutil.which("pmset"):
        try:
            out = subprocess.run(["pmset", "-g"], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=5).stdout
            for line in out.splitlines():
                bits = line.split()
                if len(bits) >= 2 and bits[0] == "sleep" and bits[1].isdigit():
                    v = int(bits[1])
                    break
        except (OSError, subprocess.SubprocessError) as _oops_e:
            oops.note(_oops_e)
    _W["pm"] = (time.time(), v)
    return v


def slept():
    st = _W["store"]
    try:
        v = st.get("awake:slept") if st else None
    except Exception:
        v = None
    return v if isinstance(v, list) else []


def _watch_sleep(wall=None, mono=None):
    """한 바퀴마다: 벽시계와 단조 시계(잠든 동안 멈춤) 차이가 커지면 잠들었다 깬 것으로 적는다."""
    wall = time.time() if wall is None else wall
    mono = time.monotonic() if mono is None else mono
    if _W["wall"]:
        gap = (wall - _W["wall"]) - (mono - _W["mono"])
        if gap > GAP:
            rec = {"from": round(_W["wall"] + (mono - _W["mono"]), 1), "to": round(wall, 1), "min": int(gap // 60)}
            st = _W["store"]
            if st:
                try:
                    st.set("awake:slept", (slept() + [rec])[-5:])
                except Exception as _oops_e:
                    oops.note(_oops_e)
            _W["since"] = wall
    _W["wall"], _W["mono"] = wall, mono


def power():
    """GET /health power: 앱이 닿지 않을 때 'Mac 이 잠들어 있어요'를 가리는 데 쓴다."""
    out = {"sleep_min": sleep_min(), "awake_since": round(_W["since"], 1), "holding": holding()}
    s = slept()
    if s:
        out["last_sleep"] = s[-1]
    return out


def tick(worker):
    busy = bool(getattr(worker, "active", None)) or always()
    if busy and on() and available():
        _hold()
    else:
        _release()


def _loop(worker):
    while True:
        try:
            _watch_sleep()   # 747-1211
            tick(worker)
        except Exception as _oops_e:
            oops.note(_oops_e)
        time.sleep(EVERY)


def status():
    return {"on": on(), "always": always(), "holding": holding(), "available": available(), "power": power()}


def install(srv):
    Bad = srv.Bad
    _W["store"] = getattr(srv, "STORE", None)

    def r_get(h, qs):
        return status()

    def r_post(h, qs):
        d = h.body() or {}
        new = {k: d[k] for k in ("on", "always") if k in d}
        if not new or any(not isinstance(v, bool) for v in new.values()):
            raise Bad(400, "on·always 는 true 또는 false 여야 해요.")
        cur = config.get().get("awake")
        config.save({"awake": dict(cur if isinstance(cur, dict) else {}, **new)})
        tick(srv.WORKER)
        return status()

    srv.ROUTES += [(r"/awake", "GET", r_get), (r"/awake", "POST", r_post)]
    if os.environ.get("HUB_AWAKE") != "0":
        threading.Thread(target=_loop, args=(srv.WORKER,), daemon=True, name="awake").start()
    return True
