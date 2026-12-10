#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""12-03 할 일 제목에 부탁 말("할일 등록")이 새어 들어가던 것 시험. python3 tests/todo_title_test.py (서버 없이 1초)"""
import os, sys
from datetime import datetime
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
import tempfile
os.environ.setdefault("HUB_DATA", tempfile.mkdtemp(prefix="tt-"))
import rules  # noqa: E402

ok = bad = 0


def check(name, cond):
    global ok, bad
    print(("  통과  " if cond else "  실패  ") + name)
    if cond:
        ok += 1
    else:
        bad += 1


NOW = datetime(2026, 12, 3, 8, 56)
print("1. 조사 없이 끝에 붙은 부탁 말")
for s, want in [("내일 아홉시 유지안 장기결석회의 할일\n등록", "유지안 장기결석회의"),
                ("유지안 장기결석회의 할일 등록", "유지안 장기결석회의"),
                ("학부모 상담 준비 할일 추가", "학부모 상담 준비"),
                ("학부모 상담 준비 할 일 추가해줘", "학부모 상담 준비"),
                ("택배 반품 할일 등록 좀 해 줘", "택배 반품"),
                ("우유 사기 할일 넣어줘", "우유 사기"),
                ("체육대회 물품 신청 투두 할일 등록 부탁해", "체육대회 물품 신청 투두"),
                ("서류 제출 할 일 목록 추가", "서류 제출"),
                ("회의록 정리를 할일 등록", "회의록 정리")]:
    v = rules.todo(" ".join(s.split()))[0]
    d = rules.due(s, NOW)
    title = rules.mine_title(d["rest"]) if d and d.get("rest") else rules.mine_title(s)
    check("%r → %r (%s)" % (s.replace("\n", " "), title, v), v == "mine" and title == want and rules.is_mine(s))
d = rules.due("내일 아홉시 유지안 장기결석회의 할일\n등록", NOW)
check("때는 내일 09:00 그대로", d and d["day"] == "2026-12-04" and d["time"] == "09:00")

print("2. 할 일 올리기가 아닌 말은 건드리지 않는다")
for s in ["오늘 할 일 적어 줘", "이거 할일 등록", "할 일 정리해 줘",
          "캘린더앱이 아니라 내가 할일 물어보면 구글 캘린더 등 여기저기서 시도해보고 말해야지"]:
    check("올리지 않음 %r" % s, rules.todo(s)[0] is None)
check("긴 말감 말은 내 할 일 아님", not rules.is_mine("캘린더앱이 아니라 내가 할일 물어보면 구글 캘린더 등 여기저기서 시도해보고 말해야지"))
check("짧고 애매하면 그대로 ask", rules.todo("수행평가 채점 할 일")[0] == "ask")

print("3. 어디서 온 제목이든 다듬기 (AI 가 준 제목·옛 제목)")
for s, want in [("유지안 장기결석회의 할일 등록", "유지안 장기결석회의"), ("사진 내용 할일에", "사진 내용"),
                ("미술실 예산 털기 (프로젝트: MySite)", "미술실 예산 털기"), ("할 일: 우유 사기", "우유 사기"),
                ("수행평가 채점 할 일", "수행평가 채점"), ("예산요구서 도장 찍어 내기", "예산요구서 도장 찍어 내기"),
                ("출석현황 정리해서 제출하기", "출석현황 정리해서 제출하기"), ("할 일 앱 고르기", "할 일 앱 고르기"),
                ("주말에 할 일", "주말에 할 일"), ("공부할 일정 정하기", "공부할 일정 정하기"), ("회원 등록", "회원 등록"),
                ("볕에서 방과 조명 고르기", "볕에서 방과 조명 고르기"), ("할 일", "할 일")]:
    check("%r → %r" % (s, want), rules.clean_title(s) == want)
import store  # noqa: E402
st = store.Store(os.environ["HUB_DATA"] + "/t.db")
m = st.mine(st.add_mine(rules.mine_title("할일\n미술실 예산 털기\n(프로젝트: MySite)"), quiet=True))
check("프로젝트 표시는 제목에서 빠지고 어디서 왔는지로", m["title"] == "미술실 예산 털기" and m["frm"] == "MySite")
m = st.mine(st.add_mine("유지안 장기결석회의 할일 등록", frm="회의 준비", quiet=True))
check("AI 가 준 제목도 넣을 때 다듬고, 원래 어디서 왔는지는 그대로", m["title"] == "유지안 장기결석회의" and m["frm"] == "회의 준비")

print("\n%d 통과, %d 실패" % (ok, bad))
sys.exit(1 if bad else 0)
