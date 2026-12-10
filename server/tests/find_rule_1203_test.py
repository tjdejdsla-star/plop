# -*- coding: utf-8 -*-
"""12-03: "~하면 … 보여줘야지" 같은 바람·규칙은 찾기가 아니다 (talk 668). 지금 찾아 달라는 말은 그대로 찾기."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import rules
bad = 0
def check(name, ok):
    global bad
    print(("ok   " if ok else "FAIL ") + name)
    bad += 0 if ok else 1
check("고치면 전후 사진을 보여줘야지 → 찾기 아님", rules.find("플롭을 고친다던가ㅜ내 앱을 고치면 고치기전과 후 등의 사진을 실제로 보여줘야지 글로만 말하는게아니고") is None)
check("앱을 고치면 전후 화면을 보여줘 → 찾기 아님", rules.find("앱을 고치면 전후 화면을 보여줘") is None)
check("결과를 사진으로 보여주게 해줘 → 찾기 아님", rules.find("plop 이 일 끝나면 결과를 사진으로 보여주게 해줘") is None)
check("사진 보여줘 → 사진 찾기", (rules.find("사진 보여줘") or {}).get("where") == "photo")
check("어제 찍은 사진 보여줘 → 사진 찾기", (rules.find("어제 찍은 사진 보여줘") or {}).get("where") == "photo")
check("바다 사진 찾아줘 → 사진 찾기", (rules.find("바다 사진 찾아줘") or {}).get("where") == "photo")
check("내일 날씨 알아봐줘 → 인터넷", (rules.find("내일 날씨 알아봐줘") or {}).get("where") == "web")
check("지난번에 만든 기획안 어디 있어 → plop", (rules.find("지난번에 만든 기획안 어디 있어?") or {}).get("where") == "plop")
print("bad", bad)
sys.exit(1 if bad else 0)
