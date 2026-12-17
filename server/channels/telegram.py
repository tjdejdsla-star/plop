# -*- coding: utf-8 -*-
"""텔레그램 봇 통로 (선택). 알림을 텔레그램으로도 보내고, "inbound": true 면 텔레그램에서 쓴 글을 플롭 입력으로 받는다.
토큰은 data/secrets/ 안의 파일(key_file)이나 환경 변수(key_env)에 둔다. chat_id 는 받을 대화 번호.
같은 봇 토큰을 다른 프로그램이 이미 받고 있으면(getUpdates) 서로 충돌하므로, 받기까지 쓰려면 플롭 전용 봇을 따로 만든다."""
from __future__ import annotations
import oops  # c1-1210
import json, threading, time, urllib.request

import config
from . import Channel

WORDS = {"ask": "확인 필요", "done": "끝남", "failed": "멈춤", "msg": ""}


class Telegram(Channel):
    type = "telegram"

    def api(self, method, timeout=30, **params):
        token = config.secret(self.conf)
        if not token:
            raise RuntimeError("no token")
        url = "%s/bot%s/%s" % (str(self.conf.get("api") or "https://api.telegram.org").rstrip("/"), token, method)
        req = urllib.request.Request(url, data=json.dumps(params).encode("utf-8"), headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=timeout) as r:
            body = json.load(r)
        if not body.get("ok"):
            raise RuntimeError("telegram error")
        return body["result"]

    def send(self, kind, title, text, extra):
        head = WORDS.get(kind, "")
        body = ("[%s] " % head if head else "") + title + ("\n" + text if text else "")
        url = self.link(extra)   # 724-1211
        if url:
            body += "\nplop 에서 보기 " + url
        for i in range(0, len(body), 4000):
            self.api("sendMessage", chat_id=self.conf.get("chat_id"), text=body[i:i + 4000], disable_web_page_preview=True)

    def start_inbound(self, hub):
        def loop():
            offset = 0
            while True:
                try:
                    for u in self.api("getUpdates", timeout=45, offset=offset, allowed_updates=["message"]):
                        offset = u["update_id"] + 1
                        m = u.get("message") or {}
                        # 정해 둔 대화에서 온 글만 받는다
                        if m.get("text") and str((m.get("chat") or {}).get("id")) == str(self.conf.get("chat_id")):
                            hold = getattr(hub, "hold_offline", None)   # 플롭-481: 꺼져 있던 동안 쓴 밀린 글은 받아 뒀다가 모아서 정리
                            if hold and hold(m["text"][:8000], "hub", m.get("date") or 0):
                                continue
                            out = hub.capture(m["text"][:8000], "hub")
                            n = len(out.get("parts") or [])
                            if n:
                                self.api("sendMessage", chat_id=self.conf.get("chat_id"), text="일 목록에 올렸어요 (%d개)." % n)
                            elif out.get("talk"):
                                threading.Thread(target=self._answer, args=(hub, out["talk"]["reply_id"]), daemon=True).start()
                except Exception:
                    time.sleep(15)
        threading.Thread(target=loop, daemon=True).start()

    def _answer(self, hub, reply_id):
        text = hub.wait_talk(reply_id, 240)
        if text:
            try:
                self.send("msg", text, "", {})
            except Exception as _oops_e:
                oops.note(_oops_e)
