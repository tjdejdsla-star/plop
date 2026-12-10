"""통합 알림 읽음 기록을 아이폰·맥이 함께 쓰게 (12-03 사용자 "한 곳에서 확인하면 어디서나", 명세 ai-system/알림-한곳에/명세.md 2절).

읽음 ≠ 확인. 끝난 일 확인은 그대로 done.fresh(/jobs/:id/seen)이고, 여기는 알림 화면의 '읽음'만 둔다.
꼴은 앱(RNotifSeen)과 같다: at = 이 시각("YYYY-MM-DD HH:MM:SS", Mac 시각)까지 온 것은 읽음,
asks = 시각이 없는 물음 가운데 읽은 번호. 여러 기기가 보내도 뒤로 가지 않게 at 은 큰 쪽, asks 는 합친다.

GET  /notif/seen → {"at": str|None, "asks": [int]}
POST /notif/seen {"at": str?, "asks": [int]?} → {"ok": true, "at", "asks", "changed": bool}
state.notif_seen 에도 같은 것을 실어 열린 화면이 바로 따라온다.
"""
import re

KEY = "notif_seen"
KEEP_ASKS = 300
_AT = re.compile(r"^\d{4}-\d\d-\d\d \d\d:\d\d(:\d\d)?$")


def get(store):
    v = store.get(KEY, None) or {}
    at = v.get("at") if isinstance(v.get("at"), str) else None
    asks = [int(x) for x in (v.get("asks") or []) if isinstance(x, int) or (isinstance(x, str) and x.isdigit())]
    return {"at": at, "asks": asks}


def mark(store, at=None, asks=None):
    cur = get(store)
    nat = cur["at"]
    if at is not None:
        if not isinstance(at, str) or not _AT.match(at.strip()):
            raise ValueError("at")
        at = at.strip()
        if len(at) == 16:
            at += ":00"
        if nat is None or at > nat:
            nat = at
    ids = set(cur["asks"])
    for x in asks or []:
        if isinstance(x, bool):
            continue
        if isinstance(x, int) or (isinstance(x, str) and x.isdigit()):
            ids.add(int(x))
    nasks = sorted(ids)[-KEEP_ASKS:]
    changed = nat != cur["at"] or nasks != cur["asks"]
    if changed:
        store.set(KEY, {"at": nat, "asks": nasks})
        store.changed()
    return {"at": nat, "asks": nasks, "changed": changed}


def install(store, routes, bad):
    def r_get(h, qs):
        return get(store)

    def r_set(h, qs):
        d = h.body() or {}
        asks = d.get("asks")
        if asks is not None and not isinstance(asks, list):
            raise bad(400, "asks 는 번호 목록이어야 해요.")
        try:
            out = mark(store, d.get("at"), asks)
        except ValueError:
            raise bad(400, "at 은 'YYYY-MM-DD HH:MM:SS' 꼴이어야 해요.")
        return dict(out, ok=True)

    routes += [(r"/notif/seen", "GET", r_get), (r"/notif/seen", "POST", r_set)]
