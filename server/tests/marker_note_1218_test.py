"""[단계 N] 표시를 문장 속 낱말로 쓴 진행 안내가 '은 이미 …'처럼 잘리지 않는지 (12-18)."""
import os, re, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import worker as W

NAMES = {"1": "현재 기능 살펴보기", "2": "아이디어 구상하기", "3": "우선순위 추천"}
CASES = {
    "[단계 1]은 이미 시작했어요. 기존 문서를 읽을게요.": "현재 기능 살펴보기는 이미 시작했어요. 기존 문서를 읽을게요.",
    "앞 내용\n[단계 1]\n이제 현재 기능을 볼게요.": "이제 현재 기능을 볼게요.",
    "[단계 2] 아이디어를 짤게요.": "아이디어를 짤게요.",
    "[단계 3]까지 했어요. 결과 파일은 x.md 에 있어요.": "우선순위 추천까지 했어요. 결과 파일은 x.md 에 있어요.",
    "[단계 3]이 끝났어요.": "우선순위 추천이 끝났어요.",
    "[단계 2]이 끝났어요.": "아이디어 구상하기가 끝났어요.",
    "[단계 9]은 없어요.": "9단계는 없어요.",
    "지금 [단계 2]은": "지금 아이디어 구상하기는",
}
bad = 0
for text, want in CASES.items():
    hit = list(re.finditer(r"\[(단계\s*(\d+)|검토)\]", text))[-1]
    got = W.marker_note(text, hit, NAMES)
    ok = got == want
    bad += not ok
    print("  %s  %r → %r" % ("통과" if ok else "실패", text, got))
print("통과 %d, 실패 %d" % (len(CASES) - bad, bad))
sys.exit(1 if bad else 0)
