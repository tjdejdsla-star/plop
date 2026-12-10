"""presence (b2-1210): 보고 있을 땐 푸시하지 않기 (Paseo agent-attention-policy 참고).

앱이 열려 있고 화면에 보이는 동안 30초마다 기척을 보낸다: POST /presence {"device", "visible", "thread"?, "app"?}.
기척이 SEEN 초 안에 있고 visible 이면 '보고 있음'. 그동안 바깥 푸시(APNs)는 보내지 않고 앱 안 알림만 둔다.
아무 기기도 보고 있지 않을 때만 푸시. 기척을 안 보내는 옛 앱이면 예전 그대로(언제나 푸시 판단은 apns 가).
기억은 메모리에만(다시 켜면 비움). 끄기: config "presence": {"off": true}.

GET  /presence → {"devices": [{"device","app","visible","thread","ago"}], "watching": bool}
POST /presence {"device", "visible", "thread"?, "app"?} → {"ok": true, "watching": bool}
"""
import threading
import time

SEEN = 60          # 이 초 안에 온 기척만 '보고 있음'
_lock = threading.Lock()
_dev = {}          # device → {"at", "visible", "thread", "app"}


def _off():
    try:
        import config
        return bool((config.get().get("presence") or {}).get("off"))
    except Exception:
        return False


def note(device, visible, thread=None, app=None, now=None):
    now = now or time.time()
    device = str(device or "?")[:80]
    with _lock:
        _dev[device] = {"at": now, "visible": bool(visible), "thread": thread, "app": str(app or "")[:20]}
        for k in [k for k, v in _dev.items() if now - v["at"] > 3600]:
            _dev.pop(k, None)


def watching(now=None, thread=None):
    """지금 누가 앱을 보고 있나. thread 를 주면 '그 줄을 보고 있나'도 함께 본다(어느 쪽이든 푸시는 안 함)."""
    if _off():
        return False
    now = now or time.time()
    with _lock:
        for v in _dev.values():
            if v["visible"] and now - v["at"] <= SEEN:
                return True
    return False


def listing(now=None):
    now = now or time.time()
    with _lock:
        items = [{"device": k, "app": v["app"], "visible": v["visible"], "thread": v["thread"], "ago": int(now - v["at"])}
                 for k, v in sorted(_dev.items(), key=lambda kv: -kv[1]["at"])]
    return {"devices": items, "watching": watching(now)}


def install(store, routes, Bad):
    def r_get(h, qs):
        return listing()

    def r_set(h, qs):
        d = h.body() or {}
        if not d.get("device"):
            raise Bad(400, "device 가 없어요")
        th = d.get("thread")
        try:
            th = int(th) if th not in (None, "") else None
        except (TypeError, ValueError):
            th = None
        note(d["device"], d.get("visible", True), th, d.get("app"))
        return {"ok": True, "watching": watching()}

    routes += [(r"/presence", "GET", r_get), (r"/presence", "POST", r_set)]
