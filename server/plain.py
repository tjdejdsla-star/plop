# -*- coding: utf-8 -*-
"""정해진 꼴의 말만 AI 를 거치지 않고 바로 처리한다 (fast5-1223).

받은 말은 대화 AI 가 앞뒤를 읽고 가른다(worker.capture). 낱말을 보고 먼저 처리하던 길들(기억·메모·예약·설정·연결·내 기능·지켜보기)은
글 전체가 그 명령 하나뿐일 때만 바로 움직인다: "예약 목록", "알림 소리 바꿔 줘", "노션 연결해 줘", "메모: …".
"노션 연결하면 뭐가 좋아?", "항상 위에 떠 있는 타이머 만들어 줘"처럼 다른 낱말이 섞이면 뜻이 달라지니 AI 에게 맡긴다.
쓸 AI 가 모두 쉬고 있으면(read_by_ai 가 거짓) 예전처럼 낱말만 보고 처리한다.
"""
from __future__ import annotations
import re

# 없는 셈 치는 것: 부르는 말, 조사, 꾸미는 말, 부탁하는 말끝
_ASKING = re.compile(r"줄\s*수\s*(?:있어|있니|있나|있을까)(?:요)?|고\s*싶(?:어|은데|네|다)(?:요)?")
_FILL = re.compile(r"(?:plop|플롭)(?:아|야|이|은|에서)?|야|좀|지금|바로|당장|얼른|빨리|다시|한번|한|번|이제|그냥|"
                   r"은|는|이|가|을|를|도|의|에|에서|에다|로|으로|랑|이랑|와|과|하고|"
                   r"(?:해|하|돼|되)?(?:줘|줘라|주세요|줄래|주라|줄게|봐|봐줘|자|기|지|라|나|면\s*돼)?(?:요)?", re.I)


def only(text, what, do=""):
    """글이 what(무엇을)과 do(어떻게)뿐인가. 둘 다 정규식. 조사와 말끝 말고 다른 낱말이 하나라도 있으면 거짓."""
    t = " ".join(str(text or "").split())
    if not re.search(what, t, re.I):
        return False
    t = re.sub(what, " ", t, flags=re.I)
    if do:
        t = re.sub(do, " ", t, flags=re.I)
    t = _ASKING.sub(" ", t)
    return all(_FILL.fullmatch(w) for w in re.split(r"[\s.,!?~？！]+", t) if w)


def read_by_ai(worker, text, src="", mode="auto", want=None):
    """이 말을 대화 AI 가 읽고 가르는가."""
    fn = getattr(worker, "reads", None)
    return bool(fn and fn(text, src, mode, want))
