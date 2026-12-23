# -*- coding: utf-8 -*-
"""열려 있는 화면(/events)마다 하나씩 두는 보낼 것의 줄.

- 전체 상태는 줄에 가장 새것 하나만 둔다. 느린 화면(폰·바깥 연결)에 지난 상태가 쌓여 한참 뒤처지지 않는다.
- 지난번에 보낸 것과 같으면 보내지 않는다.
- 조각을 고른 화면(/events?part=1)에는 달라진 칸만 part 로 보낸다: {"set": {칸: 값}, "gone": [없어진 칸]}
  첫 소식은 늘 전체 상태(state)라 받은 것 위에 그대로 얹으면 된다. 고르지 않은 화면은 전과 같다.
"""
from __future__ import annotations

import collections
import json
import threading
import time


class State:
    """한 번 만든 전체 상태. 칸마다 글로 바꿔 두고 열린 화면들이 함께 쓴다."""
    __slots__ = ("at", "parts", "_full")

    def __init__(self, obj, at=None):
        self.at = time.monotonic() if at is None else at   # 만들기 시작한 때. 늦게 도착한 옛 상태를 가려낸다
        self.parts = {k: json.dumps(v, ensure_ascii=False) for k, v in obj.items()}
        self._full = None

    def full(self):
        if self._full is None:
            self._full = _join(self.parts)
        return self._full

    def since(self, parts):
        """parts(지난번에 보낸 칸들) 뒤로 달라진 칸만."""
        got = {k: v for k, v in self.parts.items() if parts.get(k) != v}
        gone = [k for k in parts if k not in self.parts]
        return '{"set": %s, "gone": %s}' % (_join(got), json.dumps(gone, ensure_ascii=False))


def _join(parts):
    return "{%s}" % ", ".join("%s: %s" % (json.dumps(k, ensure_ascii=False), v) for k, v in parts.items())


class Feed:
    """화면 하나의 줄."""

    def __init__(self, part=False, many=200):
        self.part, self.many = part, many
        self.box, self.cv = collections.deque(), threading.Condition()
        self.sent = None   # 마지막으로 보낸 State

    def put(self, event, data):
        with self.cv:
            if isinstance(data, State):
                self.box = collections.deque(x for x in self.box if not isinstance(x[1], State))
            elif len(self.box) >= self.many:
                return
            self.box.append((event, data))
            self.cv.notify()

    def get(self, timeout):
        """→ 보낼 (이름, 글). timeout 초 동안 보낼 것이 없으면 None."""
        end = time.monotonic() + timeout
        while True:
            with self.cv:
                while not self.box:
                    left = end - time.monotonic()
                    if left <= 0 or not self.cv.wait(left):
                        if not self.box:
                            return None
                event, data = self.box.popleft()
            if not isinstance(data, State):
                return event, data
            out = self.state(data)
            if out:
                return out

    def state(self, new):
        """전체 상태를 이 화면에 보낼 모양으로. 보낼 것이 없으면 None."""
        old = self.sent
        if old is not None and (new.at < old.at or new.parts == old.parts):
            return None
        self.sent = new
        if self.part and old is not None:
            return "part", new.since(old.parts)
        return "state", new.full()
