# -*- coding: utf-8 -*-
"""같은 글을 두 번 다듬지 않는다 (fast5-1223).

화면 상태를 보낼 때마다 대화·알림 글 수백 개를 정규식으로 다시 다듬고 있었다. 글이 같으면 결과도 같으니 기억해 둔다.
두 세대로 기억한다: 한 세대가 차면 앞 세대를 통째로 버리고 새 세대를 연다. 버려지기 전에 다시 쓰인 것은 새 세대로 옮겨 온다.
설정에 따라 결과가 달라지는 셈이면 conf 를 준다. 설정이 바뀌면(다른 물건이면) 모두 비운다.
"""
import json


class Once:
    def __init__(self, many=1500, long=20000):
        self.many, self.long = many, long
        self.now, self.old, self.conf = {}, {}, None

    def clear(self):
        self.now, self.old = {}, {}

    def __call__(self, key, make, size=0, conf=None):
        """key 로 기억한 것이 있으면 그것을, 없으면 make() 를 셈해 기억한다. size 가 long 을 넘으면(아주 긴 글) 기억하지 않는다."""
        if conf is not self.conf:
            self.clear()
            self.conf = conf
        now = self.now
        got = now.get(key, self)
        if got is not self:
            return got
        got = self.old.get(key, self)
        if got is self:
            got = make()
            if size > self.long:
                return got
        if len(now) >= self.many:
            self.old, self.now = now, {}
        self.now[key] = got
        return got


_JSON = Once(800, long=1 << 22)


def loads(s):
    """JSON 글을 푼 것. 같은 글은 한 번만 푼다. 여럿이 함께 보는 물건이라 고치지 않는다. 고칠 것이면 fresh() 로 사본을 뜬다.
    잘못된 글이면 json.loads 처럼 예외를 낸다."""
    return _JSON(s, lambda: json.loads(s), len(s))


def fresh(v):
    """딕셔너리·목록의 사본(속까지). 글과 수는 그대로 나눠 쓴다."""
    if type(v) is dict:
        return {k: fresh(x) if type(x) in (dict, list) else x for k, x in v.items()}
    if type(v) is list:
        return [fresh(x) if type(x) in (dict, list) else x for x in v]
    return v
