#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""결과 카드(12-17): 요약과 같은 말을 되풀이하는 '바뀐 것' 줄은 빼고, 새 내용은 남긴다. python3 tests/resultcard_1217_test.py"""
import os, sys

PLOP = os.environ.get("PLOP_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)
os.environ.setdefault("PLOP_RAM_GATE", "0")
import roundlog as R

head = "뷰어 확인 설명을 사실에 맞게 고쳤어요. 열림과 쪽 수는 같지만, 없는 글꼴이 다른 글꼴로 바뀌어 굵은 글씨가 가늘어진다고 적었어요."
rep = {"changes": [
    {"before": "쪽 그림과 같은 모양이라고 적음", "after": "열림과 쪽 수(1/1)는 같고, 없는 글꼴 때문에 굵은 글씨가 가늘어졌다고 적음"},
    {"before": "없는 글꼴 확인 없음", "after": "말랑말랑·산뜻돋움·헤드라인M·함초롬 계열이 없다고 확인함"},
]}
got = R._changes(rep, head)
assert [c["after"] for c in got] == [rep["changes"][1]["after"]], got
assert len(R._changes(rep)) == 2, "요약이 없으면 다 남긴다"
assert not R._repeats("", head)
print("ok resultcard_1217")
