"""Mac 허용 창이 뜨면 아이폰에 알리기 (2026-12-03, mac-screen 1.4).

mac-screen(127.0.0.1:8790)이 창이 새로 뜨거나 모두 닫힐 때 Mac 안에서 부른다.
  POST /internal/macask {"event": "new", "n": 1, "direct": false}  -> 알림 한 장(같은 자리 "mac-ask" 에 덮어씀)
  POST /internal/macask {"event": "gone"}                          -> 조용한 푸시로 그 알림을 거둠
창 안의 글은 받지 않는다(잠금화면에 남지 않게). 누르는 것은 앱 확인 카드에서 사람이 한다.
"""
import sys
import time

NID = "mac-ask"
_last = {"at": 0.0, "shown": False}


def _note_new(n, direct, badge):
    if direct:
        head, body = "Mac 에서 직접 해야 하는 창이에요", "암호를 묻는 창이라 Mac 앞에서 눌러 주세요"
    else:
        head = "Mac 허용 창 %d개" % n if n > 1 else "Mac 에 허용 창이 떴어요"
        body = "눌러서 plop 확인에서 바로 허용하거나 거절해 주세요"
    aps = {"alert": {"title": head, "body": body}, "interruption-level": "active",   # 12-03: "긴급" 표시 뺌
           "thread-id": "ask", "sound": "plop-n1.caf"}
    if badge is not None:
        aps["badge"] = badge
    return {"type": "alert", "priority": 10, "collapse": NID,
            "payload": {"aps": aps, "level": 1, "nid": NID, "open": "ask"}}


def install(routes, bad):
    from channels import apns
    import notice

    def r_macask(h, qs):
        d = h.body(limit=2048)
        ev = d.get("event")
        P = apns.PUSH
        if not P.ready():
            return {"ok": True, "sent": 0, "why": "no-key"}
        now = time.time()
        if ev == "gone":
            if not _last["shown"]:
                return {"ok": True, "sent": 0}
            _last["shown"] = False
            sent = P.deliver({"type": "background", "priority": 5,
                              "payload": {"aps": {"content-available": 1}, "clear": [NID]}})
            return {"ok": True, "sent": sent}
        if ev != "new":
            raise bad(400, "event 는 new 나 gone 이어야 해요.")
        try:
            n = max(1, min(9, int(d.get("n") or 1)))
        except (TypeError, ValueError):
            n = 1
        if notice.quiet_now(now):
            return {"ok": True, "sent": 0, "why": "quiet"}
        if now - _last["at"] < 4:          # 창이 잇달아 뜰 때 알림이 쏟아지지 않게
            return {"ok": True, "sent": 0, "why": "soon"}
        _last["at"] = now
        sent = P.deliver(_note_new(n, d.get("direct") is True, None))   # 배지는 plop 확인 수 그대로 둔다
        _last["shown"] = _last["shown"] or bool(sent)
        return {"ok": True, "sent": sent}

    routes.append((r"/internal/macask", "POST", r_macask))
    sys.stderr.write("[hub] Mac 허용 창 알림 붙음\n")
