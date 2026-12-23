# -*- coding: utf-8 -*-
"""talkfast-1203 켜 둔 Claude 로 대화 답하기.

잼(Mac, Sonnet·보통 노력): 답마다 `claude -p` 를 새로 켜면 켜지는 데 1.1~6.5초(바쁠 때 더), 첫 글자 4.2~9.4초.
  - Mac 에 깔린 플러그인과 훅이 대화마다 같이 켜짐 → claude_code.lean_args() 로 대화·나누기에서는 끔.
  - 그래도 매번 프로그램을 켜고 지난 대화를 다시 읽는다 → 한 번 켜 두고 줄마다 한 차례씩 묻는다(warm.py).
"""
from __future__ import annotations

from . import warm


class WarmTalk(warm.WarmRun):
    """켜 둔 Claude 에 한 차례를 보내고 그 차례의 사건을 낸다."""
    resume_flag = "--resume"
    first_line = 20.0

    def __init__(self, engine, req, cmd, env, cold):
        c = list(cmd)
        if "--resume" in c:   # 이어 갈 대화는 자리를 잡을 때 붙인다 (켜 둔 것을 알아보는 열쇠에 섞이지 않게)
            i = c.index("--resume")
            del c[i:i + 2]
        super().__init__(engine, req, c + ["--input-format", "stream-json"], env, cold)

    def line(self):
        return {"type": "user", "message": {"role": "user", "content": self.req.prompt}}
