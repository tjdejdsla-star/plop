#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""로그인된 웹·앱 화면을 직접 다루는 일, 이 Mac 의 받아쓰기, 시킨 말과 함께 온 유튜브. AI 와 바깥은 부르지 않는다.
python3 tests/hands_1225_test.py"""
import os, shutil, subprocess, sys, tempfile
from types import SimpleNamespace as N
os.environ["PLOP_DATA"] = tempfile.mkdtemp(prefix="plophands")
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import direct_mac, dropin, linkmemo, listen, preview, route, rules, worker  # noqa: E402
from _tools import Check  # noqa: E402

check = Check(stop=False)
MISS = 1

# 나누는 AI 가 적은 hands 가 일에 남고, 할 수 있는 AI 에게 간다
check("hands 를 일에 적어 둔다", "hands" in worker._uses_of({"uses": ["web", "hands", "딴것"]}) and "딴것" not in (worker._uses_of({"uses": ["딴것"]}) or ""))
req = route.request("장바구니에 담아 줘", need="files", uses=["hands"])
check("필요한 것으로 읽는다", req["hands"] and not route.request("다크 모드로 바꿔 줘", need="files", uses=[])["hands"])
yes, no = (route.parts(N(name=n, type=t, auth="subscription", conf={}), "", dict(req, role="work")) for n, t in (("claude", "claude_code"), ("gemini", "agy")))
check("Claude 는 할 수 있고 Gemini 는 못 한다고 본다", "hands" not in yes[MISS] and "hands" in no[MISS], (yes[MISS], no[MISS]))

# Chrome 붙이기: 나누는 AI 의 판단을 따르고, Super 일에만
kept = preview._super, preview.glob.glob
preview.glob.glob = lambda p: ["있음"]
ask = lambda uses, text="쿠팡에서 A4 용지 장바구니에 담아 줘": N(job_id=1, tools="full", role="work", prompt=text, job={"uses": uses})
preview._super = lambda j: True
said = preview.claude_chrome(ask(["hands"]))
check("낱말이 없어도 hands 면 붙는다", "claude-in-chrome" in said)
check("돈과 바깥에 닿는 누름은 바로 앞에서 멈추라고 한다", all(w in said for w in ("결제", "마지막 제출", "메시지 보내기", "비밀번호")))
check("필요 없는 일에는 안 붙는다", preview.claude_chrome(ask([])) == "")
preview._super = lambda j: False
check("Super 가 아니면 안 붙는다", preview.claude_chrome(ask(["hands"])) == "")
preview._super, preview.glob.glob = kept

# 앱 화면을 눈으로 보고 누르는 법은 필요한 일에만
if sys.platform == "darwin":
    kept = direct_mac.trusted, direct_mac.screen, direct_mac.disk, direct_mac.permmode.ultra, direct_mac.shutil.which
    direct_mac.trusted = direct_mac.screen = direct_mac.disk = lambda *a: True
    direct_mac.permmode.ultra = lambda *a: True
    direct_mac.shutil.which = lambda n: "/x/" + n
    check("눌러야 하는 일에만 자리로 누르는 법을 준다", "--xy" in direct_mac.guide(1, True) and "--xy" not in direct_mac.guide(1))
    direct_mac.trusted, direct_mac.screen, direct_mac.disk, direct_mac.permmode.ultra, direct_mac.shutil.which = kept

# 받아쓰기: 말은 글로, 말 없는 소리와 소리 아닌 파일은 빈 글
if sys.platform == "darwin" and shutil.which("say"):
    d = tempfile.mkdtemp()
    p = os.path.join(d, "말.aiff")
    subprocess.run(["say", "-v", "Yuna", "-o", p, "내일 아침 아홉 시에 도서관에서 만나기로 했습니다."], check=True)
    got = listen.text(p, wait=120)
    if got or not listen._run(p, "ko-KR", 120)[1]:
        check("한국어 말을 받아쓴다", "도서관" in got and "만나" in got, got)
    else:
        print("건너뜀: 이 Mac 은 받아쓰기를 못 한다", listen._run(p, "ko-KR", 120)[1])
    with open(os.path.join(d, "글.m4a"), "w") as f:
        f.write("소리가 아니다")
    check("소리가 아니면 빈 글", listen.text(os.path.join(d, "글.m4a"), wait=60) == "")
check("없는 파일은 쓰는 법을 말한다", listen.main(["/없는/파일"]) == 2)

# 시킨 말과 함께 온 유튜브
kept = dropin.yt_text, dropin.cached
dropin.yt_text, dropin.cached = (lambda it: "자막: 시험 영상"), (lambda *a: "")
check("유튜브 내용을 붙인다", "자막: 시험 영상" in dropin.asked_video("이 영상 요약해 줘 https://youtu.be/aircAruvnKk"))
check("다른 주소에는 안 붙인다", dropin.asked_video("이거 요약해 줘 https://example.com/a") == "" and dropin.asked_video("안녕") == "")
dropin.yt_text, dropin.cached = kept

# 일의 재료로 온 주소와 담아 두라는 주소
check("담아 두라는 말만 메모로", not linkmemo.wants_keep("이 설문 대신 채워 줘 https://forms.gle/abc") and linkmemo.wants_keep("요약하고 메모해 둬 https://a.com"))
check("주소 속 글자는 말이 아니다", not linkmemo.wants_keep("열어 줘 https://a.com/메모"))
check("일정 제목에서 부탁 말을 뗀다", rules.clean_title("독서 모임 일정 넣어줘") == "독서 모임" and rules.clean_title("일정 정리하기") == "일정 정리하기")
print("%d 통과, %d 실패 %s" % (check.n, len(check.bad), check.bad))
sys.exit(bool(check.bad))
