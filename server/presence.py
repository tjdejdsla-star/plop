"""presence (b2-1210): 보고 있을 땐 푸시하지 않기 (Paseo agent-attention-policy 참고).

앱이 열려 있고 화면에 보이는 동안 30초마다 기척을 보낸다: POST /presence {"device", "visible", "thread"?, "app"?}.
기척이 SEEN 초 안에 있고 visible 이면 '보고 있음'. 그동안 바깥 푸시(APNs)는 보내지 않고 앱 안 알림만 둔다.
아무 기기도 보고 있지 않을 때만 푸시. 기척을 안 보내는 옛 앱이면 예전 그대로(언제나 푸시 판단은 apns 가).
기억은 메모리에만(다시 켜면 비움). 끄기: config "presence": {"off": true}.

notify1-1211(대조 577): Mac 앱(app "mac") 창만 열려 있고 Mac 을 한동안 안 쓰면(apns.away) 보고 있는 것으로 치지 않는다 → 폰으로 감.
지금 보이는 줄 번호들은 state.notice.viewing 으로 나간다(다른 기기가 그 줄 알림을 앱 안에서도 띄우지 않게).

GET  /presence → {"devices": [{"device","app","visible","thread","ago"}], "watching": bool, "threads": [보는 줄]}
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


def watching(now=None, thread=None, mac_away=False):
    """지금 누가 앱을 보고 있나. thread 를 주면 '그 줄을 보고 있나'만 본다.
    mac_away: Mac 을 한동안 안 쓰는 중이면 Mac 앱의 기척은 세지 않는다(창만 열어 두고 자리를 뜬 때)."""
    if _off():
        return False
    now = now or time.time()
    with _lock:
        for v in _dev.values():
            if not v["visible"] or now - v["at"] > SEEN:
                continue
            if mac_away and v.get("app") == "mac":
                continue
            if thread is not None and v.get("thread") != thread:
                continue
            return True
    return False


def viewing(now=None):
    """지금 화면에 띄워 둔 줄 번호들(보이는 기기만)."""
    if _off():
        return []
    now = now or time.time()
    with _lock:
        return sorted({v["thread"] for v in _dev.values() if v["visible"] and now - v["at"] <= SEEN and v.get("thread") is not None})


def listing(now=None):
    now = now or time.time()
    with _lock:
        items = [{"device": k, "app": v["app"], "visible": v["visible"], "thread": v["thread"], "ago": int(now - v["at"])}
                 for k, v in sorted(_dev.items(), key=lambda kv: -kv[1]["at"])]
    return {"devices": items, "watching": watching(now), "threads": viewing(now)}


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
        before = viewing()
        note(d["device"], d.get("visible", True), th, d.get("app"))
        if viewing() != before:   # 보는 줄이 바뀌면 다른 기기 화면도 따라오게
            try:
                store.changed()
            except Exception:
                pass
        return {"ok": True, "watching": watching()}

    routes += [(r"/presence", "GET", r_get), (r"/presence", "POST", r_set)]
