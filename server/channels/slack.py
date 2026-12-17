# -*- coding: utf-8 -*-
"""Slack 봇 통로 (extend-1211, 대조 900·1017). 텔레그램 통로와 같은 틀. 표준 라이브러리만.

설정 (data/config.json 의 "channels"):
  "slack": {"type": "slack", "key": "slack-bot", "user": "U012ABC", "watch": ["C0123"], "every": 5,
            "events": ["ask", "failed", "msg"], "inbound": true, "off": true}
토큰(xoxb-…)은 키 보관소(key 이름)에 둔다. 알림은 user 에게 DM 으로 보낸다.
inbound 면 몇 초마다 그 DM 과 watch 채널의 멘션(@봇)을 읽어 plop 에 맡기고, 답은 그 글의 스레드에 단다.
user 가 보낸 글만 받는다(다른 사람 글은 넘김). 처음 켤 때는 지난 글을 맡기지 않고 그때부터 읽는다.
쓰는 권한(봇 범위): chat:write, im:history, im:write, channels:history(watch 쓸 때), users:read(선택).
"""
from __future__ import annotations
import oops  # c1-1210
import json, re, threading, time, urllib.parse, urllib.request

import config
from . import Channel

WORDS = {"ask": "확인 필요", "done": "끝남", "failed": "멈춤", "msg": ""}


class Slack(Channel):
    type = "slack"

    def api(self, method, timeout=20, **params):
        token = config.secret(self.conf)
        if not token:
            raise RuntimeError("no token")
        base = str(self.conf.get("api") or "https://slack.com/api").rstrip("/")
        data = urllib.parse.urlencode({k: (json.dumps(v) if isinstance(v, (list, dict)) else v) for k, v in params.items() if v is not None}).encode("utf-8")
        req = urllib.request.Request("%s/%s" % (base, method), data=data,
                                     headers={"Authorization": "Bearer " + token, "Content-Type": "application/x-www-form-urlencoded; charset=utf-8"})
        with urllib.request.urlopen(req, timeout=timeout) as r:
            body = json.load(r)
        if not body.get("ok"):
            raise RuntimeError("slack %s" % str(body.get("error") or "error")[:40])
        return body

    def _dm(self):
        if not self.conf.get("user"):
            return None
        if not getattr(self, "_dm_id", None):
            self._dm_id = self.api("conversations.open", users=self.conf["user"])["channel"]["id"]
        return self._dm_id

    def send(self, kind, title, text, extra, thread_ts=None, channel=None):
        head = WORDS.get(kind, "")
        body = ("[%s] " % head if head else "") + title + ("\n" + text if text else "")
        url = self.link(extra)
        if url:
            body += "\nplop 에서 보기 " + url
        ch = channel or self._dm()
        if not ch:
            raise RuntimeError("no user")
        for i in range(0, len(body), 3500):
            self.api("chat.postMessage", channel=ch, text=body[i:i + 3500], thread_ts=thread_ts, unfurl_links="false")

    def start_inbound(self, hub):
        if getattr(self, "_reading", False):
            return
        self._reading = True

        def loop():
            me, last = None, {}
            while True:
                try:
                    if me is None:
                        me = self.api("auth.test").get("user_id")
                    chans = [c for c in [self._dm()] + list(self.conf.get("watch") or [])[:5] if c]
                    for ch in chans:
                        if ch not in last:   # 처음엔 지금부터
                            last[ch] = "%.6f" % time.time()
                            continue
                        msgs = self.api("conversations.history", channel=ch, oldest=last[ch], limit=20).get("messages") or []
                        for m in sorted(msgs, key=lambda x: float(x.get("ts") or 0)):
                            last[ch] = max(last[ch], m.get("ts") or last[ch], key=float)
                            self._take(hub, ch, m, me, dm=(ch == chans[0] and bool(self.conf.get("user"))))
                except Exception:
                    time.sleep(20)
                time.sleep(max(3, int(self.conf.get("every") or 5)))
        threading.Thread(target=loop, daemon=True, name="slack-in").start()

    def _take(self, hub, ch, m, me, dm):
        if m.get("bot_id") or m.get("subtype") or not m.get("text"):
            return
        if self.conf.get("user") and m.get("user") != self.conf["user"]:
            return
        text = str(m["text"])
        if not dm:
            if not me or ("<@%s>" % me) not in text:
                return
            text = text.replace("<@%s>" % me, "").strip()
        text = re.sub(r"<(https?://[^|>]+)(\|[^>]*)?>", r"\1", text)[:8000]
        if not text:
            return
        out = hub.capture(text, "hub")
        n = len(out.get("parts") or [])
        ts = m.get("thread_ts") or m.get("ts")
        if n:
            self.api("chat.postMessage", channel=ch, thread_ts=ts, text="일 목록에 올렸어요 (%d개)." % n)
        elif out.get("talk"):
            threading.Thread(target=self._answer, args=(hub, out["talk"]["reply_id"], ch, ts), daemon=True).start()

    def _answer(self, hub, reply_id, ch, ts):
        text = hub.wait_talk(reply_id, 240)
        if text:
            try:
                self.send("msg", text, "", {}, thread_ts=ts, channel=ch)
            except Exception as _oops_e:
                oops.note(_oops_e)
