#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""split-1210: 할 일 줄마다 나누기·링크를 못 여는 AI 로 넘기지 않기·화면 글 일 번호 숨기기.
임시 폴더와 가짜 엔진만 쓴다:  python3 tests/split_1210_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="split1210-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work")
os.makedirs(T + "/data")
os.makedirs(T + "/Work/drafts")
json.dump({"ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True},
           "engines": {"local": {"type": "openai", "base_url": "http://127.0.0.1:9/v1", "model": "google/gemma-4-26b-a4b", "label": "Gemma", "no_tools": True}},
           "roles": {"talk": ["gemini", "claude", "local"], "work": ["claude", "gemini"]}},
          open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import engines, readable, rules, store, worker  # noqa: E402

st = store.Store(T + "/data/hub.db", owner=True)
w = worker.Worker(st, "http://127.0.0.1:1")

# ───────────────────────── 1. 할 일 줄마다
print("1. 할 일 줄마다 나누기")
import datetime as _dt  # tests-1211: 지난날이 되면 날짜를 안 떼므로 늘 앞날로
_A, _B = _dt.date.today() + _dt.timedelta(days=3), _dt.date.today() + _dt.timedelta(days=8)
TXT = "할 일\n2팀은 평화롭고 안전한 회사만들기 %d월 %d일에 학급함에 넣어두기\n1, 3팀은 평화롭고 안전한 회사만들기 %d월 %d일에 학급함에 넣어두기" % (_A.month, _A.day, _B.month, _B.day)
check("머리 줄 + 두 줄 → 둘로", len(rules.split(TXT)) == 2, rules.split(TXT))
import schedule  # noqa: E402
schedule.SCH = schedule.Scheduler(st, w)   # 서버 없이 일정만 받아 적게
out = w.capture(TXT, "app")
ms = [x["event"] for x in out.get("schedule") or []]
check("일정 둘로 적힘", len(ms) == 2 and out["parts"] == [], ms)
check("제목에서 날짜를 떼고 깔끔하게", ms[0]["title"] == "2팀은 평화롭고 안전한 회사만들기 학급함에 넣어두기"
      and ms[1]["title"] == "1, 3팀은 평화롭고 안전한 회사만들기 학급함에 넣어두기", ms)
d0, d1 = ms
check("줄마다 자기 날짜", d0.get("day") == _A.isoformat() and d1.get("day") == _B.isoformat(), [d0, d1])
check("목록 기호도 떼고 하나씩", rules.split("오늘 할 일:\n- 우유 사기\n- 서류 제출\n- 치과 예약") == ["오늘 할 일: 우유 사기", "오늘 할 일: 서류 제출", "오늘 할 일: 치과 예약"])
check("한 줄뿐이면 예전처럼 한 덩이", rules.split("할 일\n보고서 내일까지 내기") == ["할 일 보고서 내일까지 내기"])
check("머리 줄이 아닌 글은 그대로", rules.split("할 일 정리해줘\n그리고 메일 보내줘") == ["할 일 정리해줘", "그리고 메일 보내줘"])
check("앞 줄을 꾸미는 덧말 줄은 앞 줄에", rules.split("[할일]\n1. 열쇠 반납\n2. 도장 받기\n다만 오후에") == ["할일: 열쇠 반납", "할일: 도장 받기 다만 오후에"],
      rules.split("[할일]\n1. 열쇠 반납\n2. 도장 받기\n다만 오후에"))

# ───────────────────────── 2. 링크를 못 여는 AI
print("2. 링크 답은 열어 볼 수 있는 AI 만")
loc, gem, cla = engines.get("local"), engines.get("gemini"), engines.get("claude")
req_ig = {"web": True, "see": True}
check("Gemma(도구 없음)는 인스타 링크를 못 연다", not w._can_open((loc, ""), req_ig))
check("Gemini·Claude 는 연다", w._can_open((gem, ""), req_ig) and w._can_open((cla, "opus"), req_ig))
check("유튜브(hear)는 Claude 도 넘길 곳에 남는다(다른 AI 가 본 내용으로 답함)", w._can_open((cla, "opus"), {"web": True, "hear": True}))

calls = []


def fake_one(reply, q, src, forced, eng, model, more, why=None, hint=None, limit_eng=None):
    calls.append(eng.name)
    if eng.name == "gemini":
        st.set_talk(reply, "", done=False)
        return "next_limit"
    st.set_talk(reply, "답", done=True)
    return None


w._talk_one = fake_one
w._choose = lambda role, req=None, want=None, **k: ([(gem, ""), (loc, "")], [(gem, ""), (loc, "")], None)
url = "https://www.instagram.com/share/BALUYfLhB-"
me = st.add_talk("me", url)
rep = st.add_talk("hub", "", done=False, extra={"reply_to": me})
w.drops[rep] = {"items": [{"type": "instagram", "url": url}], "bare": True, "say": ""}
w._talk_drop(rep, url, "app", True, hint="drop")
check("Gemini 가 한도여도 Gemma 로 넘기지 않는다", calls == ["gemini"], calls)

calls.clear()
w.cool["gemini"] = time.time() + 3600
w._choose = lambda role, req=None, want=None, **k: ([(loc, "")], [(gem, ""), (loc, "")], None)
rep2 = st.add_talk("hub", "", done=False, extra={"reply_to": me})
w.drops[rep2] = {"items": [{"type": "instagram", "url": url}], "bare": True, "say": ""}
w._talk_drop(rep2, url, "app", True, hint="drop")
r2 = st.q("SELECT text, failed, done FROM talk WHERE id=?", (rep2,))[0]
check("열어 볼 AI 가 모두 쉬면 Gemma 를 부르지 않고 한도 안내(나중에 저절로 다시)", not calls and r2["failed"] == 1 and "사용 한도에 닿아" in r2["text"]
      and "저절로 다시 읽고" in r2["text"], [calls, dict(r2)])

# ───────────────────────── 3. 일 번호 숨기기
print("3. 화면 글의 일 번호 → 제목")
jid = st.add_job(None, "대화창 스크롤 튕김 고치기", "대화창 스크롤 튕김 고치기", "작업실", [{"t": "일 하기", "s": "w"}], status="done")
st.x("UPDATE jobs SET id=493 WHERE id=?", (jid,))
j2 = st.add_job(None, "이어말하기 말풍선 같이 올리기", "이어말하기 말풍선 같이 올리기", "작업실", [{"t": "일 하기", "s": "w"}], status="done")
st.x("UPDATE jobs SET id=500 WHERE id=?", (j2,))
readable._STORE = st
check("'앞 일 #493 에 반영했어요' → 제목", readable.md_plain("앞 일 #493 에 반영했어요.") == "앞 일 「대화창 스크롤 튕김 고치기」에 반영했어요.",
      readable.md_plain("앞 일 #493 에 반영했어요."))
check("'500번 일의 앱 수정' → 제목", readable.md_plain("500번 일의 앱 수정을 진행할게요") == "「이어말하기 말풍선 같이 올리기」의 앱 수정을 진행할게요",
      readable.md_plain("500번 일의 앱 수정을 진행할게요"))
check("없는 번호·색 값·짧은 수는 그대로", readable.md_plain("#999 는 없음, 글자색 #333 색, 1순위 #1") == "#999 는 없음, 글자색 #333 색, 1순위 #1",
      readable.md_plain("#999 는 없음, 글자색 #333 색, 1순위 #1"))
check("한 줄 자리(알림)도", readable.one_line("일 #493 끝났어요") == "「대화창 스크롤 튕김 고치기」 끝났어요", readable.one_line("일 #493 끝났어요"))
talk_md = open(os.path.join(HERE, "prompts", "talk.md"), encoding="utf-8").read()
check("대화 지시문이 번호 대신 제목으로 가리키게", "일 번호(#123, 123번 일)는 사용자에게 뜻이 없으니" in talk_md and "그 일 번호·날짜를 들어" not in talk_md)

print("\n모두 통과 %d" % ok_n)
