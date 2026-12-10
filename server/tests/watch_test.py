# -*- coding: utf-8 -*-
"""plopfix-151 꺼지면 알림: 두 번 잇달아 꺼지면 한 번 알리고, 다시 켜지면 알리고, 직접 끈 것은 알리지 않는다.
python3 tests/watch_test.py"""
import os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import controls  # noqa: E402

ITEMS = [{"id": "web", "label": "새 서버", "check": {"port": 1}},
         {"id": "gem", "label": "모델", "check": {"port": 1}, "actions": {"stop": {"expect": "off", "steps": []}}}]
controls._items = lambda: ITEMS
now = {"web": "on", "gem": "on"}
controls._status = lambda c, fresh=False: now[c["id"]]
said = []
alert = lambda kind, text, **kw: said.append((kind, text, kw))

assert controls.watch_set("nope", True) is None
assert controls.watch_set("web", True) == ["web"]
controls.watch_load(["gem"])

assert not controls.watch_tick(alert)
now["web"] = "off"
assert not controls.watch_tick(alert) and not said          # 한 번 꺼진 것은 넘긴다
assert controls.watch_tick(alert) and said[-1][0] == "alert" and "새 서버" in said[-1][1]
assert not controls.watch_tick(alert) and len(said) == 1    # 한 번만 알린다
assert [c.get("down_since") for c in controls.listing() if c["id"] == "web"][0]
now["web"] = "on"
assert controls.watch_tick(alert) and said[-1][0] == "info" and "다시 켜졌어요" in said[-1][1]

controls._state["gem"] = {"last": {"ok": True, "action": "stop", "at": "2026-11-29 16:00"}}   # 직접 끈 것
now["gem"] = "off"
controls.watch_tick(alert); controls.watch_tick(alert); controls.watch_tick(alert)
assert len(said) == 2, said

assert controls.watch_set("web", False) == ["gem"]
assert "watch" not in [c for c in controls.listing() if c["id"] == "web"][0]
print("watch_test 통과")
