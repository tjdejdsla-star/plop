# -*- coding: utf-8 -*-
"""바깥 알림 통로. 플롭 화면과 앱이 기본이고, 여기 있는 것들은 원할 때만 켜는 덧붙임이다(기본은 아무것도 없음).

설정 보기 (data/config.json 의 "channels"):
  "tg": {"type": "telegram", "key_file": "telegram.token", "chat_id": 123456, "events": ["ask", "msg", "failed"], "inbound": true}
  "ntfy": {"type": "webhook", "url": "https://ntfy.sh/내주제", "format": "text", "events": ["ask", "done"]}
  "mac": {"type": "command", "argv": ["osascript", "-e", "display notification \\"{text}\\" with title \\"{title}\\""]}

events: ask(확인 카드), done(일 끝남), failed(일 멈춤), msg(에이전트가 보낸 말), alert(Mac 메모리 모자람).
적지 않으면 등급 1~3(답 기다림·때 됨·문제)만 보낸다 (플롭-246, 설계 플롭-242 6장).
아이폰 푸시(apns.py)는 설정 없이 data/secrets/AuthKey_*.p8 열쇠가 있으면 저절로 켜진다.
새 통로를 더하려면 Channel 을 이어받아 send() 를 만들고 TYPES 에 한 줄 더한다.
"""
from __future__ import annotations
import queue, sys, threading

import config

KIND_LEVEL = {"ask": 1, "failed": 3, "alert": 3, "done": 4, "msg": 4}   # 등급이 안 붙어 온 알림의 기본 등급


class Channel:
    type = ""

    def __init__(self, name, conf):
        self.name, self.conf = name, conf

    def wants(self, kind, extra=None):
        if kind == "clear":   # 지우기 신호는 아이폰 푸시만 쓴다
            return False
        ev = self.conf.get("events")
        if isinstance(ev, list):   # polish-1210 내 차례(turn)는 확인(ask)·멈춤(failed)을 받는 곳이면 받는다
            return kind in ev or (kind == "turn" and bool({"ask", "failed"} & set(ev)))
        return int((extra or {}).get("level") or 4) <= 3 or bool((extra or {}).get("rewrite"))   # rewrite: '다시 켜졌어요'처럼 앞 알림을 고쳐 쓰는 것

    def send(self, kind, title, text, extra):
        raise NotImplementedError

    def start_inbound(self, hub):
        """바깥에서 오는 글을 플롭으로 넣는 통로면 여기서 스레드를 띄운다. hub.capture(text) 를 부르면 된다."""


from .telegram import Telegram  # noqa: E402
from .webhook import Webhook  # noqa: E402
from .command import Command  # noqa: E402
from . import apns  # noqa: E402

TYPES = {"telegram": Telegram, "webhook": Webhook, "command": Command}


class Notifier:
    """store 의 알림을 받아 켜져 있는 통로들로 보낸다. 통로가 느리거나 죽어도 플롭은 멈추지 않는다."""

    def __init__(self, hub=None):
        self.hub = hub
        self.q = queue.Queue(maxsize=500)
        self._made = {}
        threading.Thread(target=self._loop, daemon=True).start()

    def channels(self):
        out = []
        for name, c in (config.get().get("channels") or {}).items():
            if not isinstance(c, dict) or c.get("off") or c.get("type") not in TYPES:
                continue
            key = repr(sorted(c.items(), key=lambda kv: kv[0]))
            hit = self._made.get(name)
            if not hit or hit[0] != key:
                ch = TYPES[c["type"]](name, c)
                self._made[name] = (key, ch)
                if c.get("inbound") and self.hub:
                    try:
                        ch.start_inbound(self.hub)
                    except Exception as e:
                        sys.stderr.write("[hub] channel %s inbound: %s\n" % (name, type(e).__name__))
            out.append(self._made[name][1])
        if apns.PUSH.ready():
            out.append(apns.PUSH)
        return out

    def __call__(self, kind, title, text, extra):
        if not (config.get().get("channels") or {}) and not apns.PUSH.ready():
            return
        extra = dict(extra or {})
        extra.setdefault("level", 5 if extra.get("quick") else KIND_LEVEL.get(kind, 4))
        try:
            self.q.put_nowait((kind, title, text, extra))
        except queue.Full:
            pass

    def _loop(self):
        while True:
            kind, title, text, extra = self.q.get()
            for ch in self.channels():
                if not ch.wants(kind, extra):
                    continue
                try:
                    ch.send(kind, title, text, extra)
                except Exception as e:  # 받은 글 내용은 로그에 남기지 않는다
                    sys.stderr.write("[hub] channel %s send failed: %s\n" % (ch.name, type(e).__name__))
