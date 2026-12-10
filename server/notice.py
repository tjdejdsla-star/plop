# -*- coding: utf-8 -*-
"""알림 설정과 때맞춰 보내는 알림 (플롭-246, 설계 작업실/drafts/플롭-242-알림-설계.md).

- 등급: 1 답 기다림 · 2 때 됨 · 3 문제 · 4 끝남 · 5 조용한 보고 (store.msg_level, channels.KIND_LEVEL)
- 조용한 시간(기본 23:00~07:00, Mac 시각): 1·2만 울린다. 3·4는 앱이 소리 없이 쌓고, 아이폰 푸시는 끝날 때 한 장으로 모은다.
- 내 할 일 기한: 시각이 있으면 30분 전, 날짜만 있으면 그날 아침 8시에 한 번(등급 2, 플롭 말로 온다).
- 확인 카드 닫히기 5분 전에 한 번 더: 아이폰 푸시(channels/apns.py). 맥·아이폰 앱은 알림을 띄울 때 미리 예약해 둔다.
주소: POST /push/register {token, env} · POST /push/test · POST /notify/settings {quiet: "23:00-07:00" | ""}
state.notice = {quiet: 지금 조용한 시간인가, span: "23:00-07:00" | "", push: {on, say, devices}}
"""
from __future__ import annotations
import json, re, sys, threading, time
from datetime import datetime, timedelta

import config

DEFAULT_QUIET = "23:00-07:00"
QUIET_CHOICES = ("", "22:00-07:00", "23:00-07:00", "00:00-08:00")   # 화면의 고르기(웹·앱 같은 값)
DUE_AHEAD = 30 * 60      # 시각이 있는 기한은 이만큼 전에
DUE_MORNING = 8          # 날짜만 있는 기한은 그날 이 시각에
_SPAN = re.compile(r"^([01]\d|2[0-3]):([0-5]\d)-([01]\d|2[0-3]):([0-5]\d)$")


def quiet_text():
    v = (config.get().get("notify") or {}).get("quiet", DEFAULT_QUIET)
    return v if isinstance(v, str) and _SPAN.match(v) else ""


def quiet_now(now=None):
    m = _SPAN.match(quiet_text())
    if not m:
        return False
    a, b = int(m.group(1)) * 60 + int(m.group(2)), int(m.group(3)) * 60 + int(m.group(4))
    t = datetime.fromtimestamp(now or time.time())
    x = t.hour * 60 + t.minute
    return (a <= x < b) if a < b else (x >= a or x < b)


def state():
    from channels import apns
    return {"quiet": quiet_now(), "span": quiet_text(), "push": apns.PUSH.status()}


def due_reminders(store, now=None):
    """기한이 다가온 내 할 일을 한 번씩 알린다. 알린 것은 store 의 mine_reminded 에 기한 값과 함께 적는다(기한을 바꾸면 다시 알림)."""
    now = now or time.time()
    done = store.get("mine_reminded") or {}
    keep, sent = {}, 0
    for r in store.q("SELECT id, title, due FROM mine WHERE status='open' AND due IS NOT NULL"):
        try:
            due = json.loads(r["due"])
            day = datetime.strptime(due["day"], "%Y-%m-%d")
        except (ValueError, TypeError, KeyError):
            continue
        key = "%s %s" % (due.get("day"), due.get("time") or "")
        if done.get(str(r["id"])) == key:
            keep[str(r["id"])] = key
            continue
        if due.get("time"):
            hh, mm = (int(x) for x in str(due["time"]).split(":")[:2])
            end = day.replace(hour=hh, minute=mm)
            start, say = end - timedelta(seconds=DUE_AHEAD), "%s까지" % due["time"]
        else:
            end = day + timedelta(days=1)
            start, say = day.replace(hour=DUE_MORNING), "오늘까지"
        if not (start.timestamp() <= now < end.timestamp()):
            continue
        store.msg_send("plop", "할 일: %s · %s" % (r["title"][:80], say), kind="alert", label="플롭",
                       level=2, nid="mine-%d" % r["id"], open="mine:m%d" % r["id"])
        keep[str(r["id"])] = key
        sent += 1
    if keep != done:
        store.set("mine_reminded", keep)
    return sent


def install(store, routes, bad):
    from channels import apns
    apns.PUSH.store = store
    store.notice_fn = state

    def r_register(h, qs):
        d = h.body()
        if not apns.PUSH.register(d.get("token"), d.get("env")):
            raise bad(400, "기기 번호 모양이 맞지 않아요.")
        store.changed()
        return {"ok": True, "push": apns.PUSH.status()}

    def r_test(h, qs):
        if not apns.PUSH.ready():
            raise bad(409, "Apple 푸시 열쇠가 아직 없어요.")
        return {"ok": True, "sent": apns.PUSH.test()}

    def r_settings(h, qs):
        d = h.body()
        q = d.get("quiet")
        if q not in QUIET_CHOICES:
            raise bad(400, "quiet 은 %s 가운데 하나여야 해요." % ", ".join(repr(x) for x in QUIET_CHOICES))
        cur = dict(config.get().get("notify") or {})
        cur["quiet"] = q
        config.save({"notify": cur})
        store.changed()
        return state()

    routes += [(r"/push/register", "POST", r_register), (r"/push/test", "POST", r_test),
               (r"/notify/settings", "POST", r_settings)]

    def loop():
        was_quiet = quiet_now()
        while True:
            time.sleep(60)
            now = time.time()
            try:
                due_reminders(store, now)
                apns.PUSH.warn_closing(now)
                q = quiet_now(now)
                if was_quiet and not q:
                    apns.PUSH.flush_digest(now)
                was_quiet = q
            except Exception as e:
                sys.stderr.write("[hub] notice tick %s\n" % type(e).__name__)
    threading.Thread(target=loop, daemon=True).start()
