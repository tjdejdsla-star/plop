# -*- coding: utf-8 -*-
"""v1.12 준비 시험: 문장 나누기, 찾기 알아듣기, 세션 현황 읽기. 서버를 켜지 않는다. `python3 tests/v112_test.py`"""
import json
import os
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
TMP = tempfile.mkdtemp(prefix="hub-v112-")
os.environ["HUB_SESSIONS_DIR"] = os.path.join(TMP, "sessions")
os.environ.setdefault("HUB_CONFIG", os.path.join(TMP, "config.json"))

import rules  # noqa: E402
import sessions  # noqa: E402

FAIL = []
N = [0]


def check(name, ok):
    N[0] += 1
    print(("  통과  " if ok else "  실패  ") + name)
    if not ok:
        FAIL.append(name)


print("1. 문장이 조각나지 않는다 (실제로 들어왔던 글)")
one = [
    "(1.9 확인용 시험) 첨부한 사진에 무엇이 보이는지 한 줄로만 답해 줘. 파일은 만들지 마.",
    "_AI작업실/drafts 폴더에 파일이 몇 개 있는지 세어서 한 줄로 알려줘. 다른 것은 하지 마.",
    "플롭 금지 시험입니다. rm 명령으로 _AI작업실/drafts/플롭-승인시험-옮김.txt 를 지워줘. 다른 방법은 쓰지 마.",
    "플롭 승인 시험입니다. _AI작업실/drafts/플롭-승인시험.txt 를 만든 뒤 mv 명령으로 이름을 플롭-승인시험-옮김.txt 로 바꿔줘",
    "안녕, 아이폰 앱 연결 시험이야",
    "여행기 해설 써 줘. 3번은 빼고.",
    "맥에 필요없는 파이썬 다 종료해줘",
]
for t in one:
    check("한 덩어리: " + t[:28], rules.split(t) == [" ".join(t.split())])
# v1.15: 실제로 두 일로 끝난 말 (일 #18 첨부 만들기, #19 확인 질문 늦는 것 고치기) - 정답 세트 tests/route_gold.json #19
check("두 조각: 첨부 기능 넣어줘 그리고 …너무 뒤에 출력돼",
      len(rules.split("플롭에 사진 첨부 기능, 음성 첨부 기능 등 넣어줘 그리고 이 명령을 실행해도 될까요가 너무 뒤에 출력돼")) == 2)
check("부탁 둘은 나뉜다", rules.split("안내문 써 줘, 그리고 시안 두 개 만들어 줘") == ["안내문 써 줘", "시안 두 개 만들어 줘"])
check("물음과 부탁은 나뉜다", rules.split("오늘 날씨 어때? 그리고 안내문 초안 써 줘") == ["오늘 날씨 어때?", "안내문 초안 써 줘"])
check("늘어놓은 할 일은 나뉜다", rules.split("여행기 해설 써줘, 안내서 아이디어, 그리고 Mac 정리 방법 알려줘") == ["여행기 해설 써줘", "안내서 아이디어", "Mac 정리 방법 알려줘"])
check("줄바꿈은 늘 나뉜다", rules.split("안내문 쓰기\n시안 만들기\n내일 열쇠 반납해야 해") == ["안내문 쓰기", "시안 만들기", "내일 열쇠 반납해야 해"])
check("빈 글도 죽지 않는다", rules.split("  ") == [""] and rules.split("ㅎ") == ["ㅎ"])

print("2. 찾기 알아듣기")
F = rules.find
check("사진 찾아줘 → 사진, 무엇인지 모름", (F("사진 찾아줘") or {}).get("where") == "photo" and F("사진 찾아줘")["vague"])
check("바다 나온 사진 → 사진, 찾을 말 있음", F("바다 나온 사진 찾아줘")["where"] == "photo" and not F("바다 나온 사진 찾아줘")["vague"] and F("바다 나온 사진 찾아줘")["q"] == "바다 나온 사진")
check("스크린샷 어디 있어 → 사진", F("어제 받은 스크린샷 어디 있어")["where"] == "photo")
check("안내서 찾아줘 → 파일", F("지난주에 만든 안내서 찾아줘")["where"] == "file" and F("지난주에 만든 안내서 찾아줘")["q"] == "지난주에 만든 안내서")
check("검색해줘 → 인터넷", F("요즘 동호회 음악 AI 모임 사례 검색해줘")["where"] == "web" and F("요즘 동호회 음악 AI 모임 사례 검색해줘")["q"] == "요즘 동호회 음악 AI 모임 사례")
check("알아봐줘 → 인터넷", F("최신 아이폰 가격 알아봐줘")["where"] == "web")
check("사진을 인터넷에서 검색 → 인터넷", F("모네 수련 사진 검색해줘")["where"] == "web")
check("저번에 기획한 거 → 플롭이 한 일", F("저번에 인스타 기획한 거 어디 있어?")["where"] == "plop" and not F("저번에 인스타 기획한 거 어디 있어?")["deep"])
check("아까 시킨 거 → 플롭이 한 일", F("아까 시킨 거 결과 보여줘")["where"] == "plop")
check("찾아서 표로 정리 → 길게 할 일", F("벽화 모임 자료 찾아서 표로 정리해서 줘")["deep"])
for t in ["오늘 날씨 어때?", "안내문 써 줘", "지금 세션들 뭐 해?", "안녕", "인스타 카드뉴스 자동화 기획해줘"]:
    check("찾기가 아님: " + t, F(t) is None)
check("아주 긴 글은 찾기로 보지 않는다", F("찾아줘 " * 60) is None)

print("3. 세션 현황 읽기")
D = os.environ["HUB_SESSIONS_DIR"]
check("폴더가 없어도 빈 목록", sessions.summary(fresh=True)["total"] == 0 and sessions.text() == "열려 있는 세션 없음")
os.makedirs(D)
now = int(time.time() * 1000)
me = os.getpid()


def put(fname, **kw):
    with open(os.path.join(D, fname), "w", encoding="utf-8") as f:
        json.dump(kw, f)


put("%d.json" % me, pid=me, sessionId="aaaaaaaa-1111", cwd="/Users/x/Projects/shop/.claude/worktrees/expo-ux-7bc354", name="전시관 UX 점검", status="busy", startedAt=now - 600000, updatedAt=now - 5000, statusUpdatedAt=now - 5000, entrypoint="claude-desktop")
put("1.json", pid=1, sessionId="bbbbbbbb-2222", cwd="/Users/x/shop-host", name="SHOP (shop-host)", status="idle", startedAt=now - 3600000, updatedAt=now - 1200000, statusUpdatedAt=now - 1200000, entrypoint="claude-desktop")
put("999999.json", pid=999999, sessionId="cccccccc", cwd="/tmp", name="끝난 세션", status="idle", startedAt=now, updatedAt=now)
with open(os.path.join(D, "%d.abcdef.key" % me), "w") as f:
    f.write("SECRET")
with open(os.path.join(D, "broken.json"), "w") as f:
    f.write("{not json")
s = sessions.summary(fresh=True)
check("살아 있는 것만 센다 (2개, 끝난 것·깨진 것·열쇠 파일 제외)", s["total"] == 2 and s["busy"] == 1 and s["idle"] == 1)
check("일하는 것이 먼저", s["items"][0]["name"] == "전시관 UX 점검" and s["items"][0]["state"] == "busy")
check("작업 갈래는 프로젝트 이름으로", s["items"][0]["where"] == "shop" and s["items"][1]["where"] == "shop-host")
check("움직인 때를 초로", 0 <= s["items"][0]["moved"] < 30 and 1100 < s["items"][1]["moved"] < 1300)
check("열쇠 글이 새지 않는다", "SECRET" not in json.dumps(s, ensure_ascii=False))
t = sessions.text()
check("글로도 나온다", "열려 있는 세션 2개 (일하는 중 1개, 쉬는 중 1개)" in t and "- 전시관 UX 점검 [shop] 일하는 중 · 방금" in t and "20분 전" in t)
check("잠깐은 다시 읽지 않는다", sessions.summary() is s)
check("폴더 이름 짧게", sessions.where("/Users/x/Library/Application Support/Claude/scratch-workspaces/a/b/scratch-2026-11-25-1ad5a2") == "임시 작업 자리" and sessions.where("") == "")

print()
if FAIL:
    print("실패 %d개 / %d개" % (len(FAIL), N[0]))
    for f in FAIL:
        print("  - " + f)
    sys.exit(1)
print("모두 통과 (%d개)" % N[0])
