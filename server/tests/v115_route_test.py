#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.15 나누기 정확도 시험: 덜 쪼개기, 줘 없이 시키는 말, 인사, 내 할 일의 때(mine.due), 이번 주 맞힌 비율(state.route.week),
바꾸기로 고친 말을 기억해 다음에 그쪽으로. AI·서버 없이 몇 초. python3 tests/v115_route_test.py"""
import json, os, sys, tempfile
from _tools import check
from datetime import date, datetime, timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop115-"))
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_CLAUDE=tmp + "/none", PLOP_AGY=tmp + "/none",
                  PLOP_CODEX=tmp + "/none", PLOP_CARDS=os.path.join(PLOP, "cards.json"), PLOP_RAM_GATE="0", PLOP_PROBE="0",
                  PLOP_TALK_FRONT="0", PLOP_SELF_RESTART="0", PLOP_SESSIONS_DIR=tmp + "/sessions", PLOP_SCHED_TICK="99999")
for d in (tmp + "/Work/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "parallel": 1}, f)
sys.path.insert(0, PLOP)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True

import rules  # noqa: E402
import route_eval  # noqa: E402  (같은 짜임으로 받기를 꾸린다)


class H:
    def __init__(self, body):
        self._b = body

    def body(self):
        return self._b


print("1. 덜 쪼개기")
check("덧말 줄은 앞 줄에 붙는다(다만 …)", len(rules.split("앱 구조 다시 짜 줘\n다만, 웹앱도 함께 발전시켜줘")) == 1)
check("어떻게 할지(나눠서 해 줘)는 일이 아니다", len(rules.split("메모리 아끼는 법 정리 글 써 줘. 나눠서 해 줘. 같이 논의해서 해 줘.")) == 1)
check("예시 늘어놓기는 한 조각", len(rules.split("플롭 피드백: SHOP, 책장, 플롭 같은 내 서비스를 한 곳에 모아 줘")) == 1)
check("주소만 있는 줄은 다음 줄과 한 조각", len(rules.split("https://www.instagram.com/reel/x\n인스타 열람 가능여부 테스트")) == 1)
check("끝나지 않은 줄은 다음 줄과 한 조각", len(rules.split("대화 출력 대기시\n점 세개 애니메이션 적용해줘")) == 1)
check("'한 장으로만'은 꾸밈말", len(rules.split("음악 감상 모임안 짜 줘, 한 장으로만")) == 1)
check("두 부탁은 둘 ('주고' 뒤)", len(rules.split("모임 피피티 만들어 주고 학습지도 같이 만들어 줘")) == 2)
check("두 부탁은 둘 (줄바꿈)", len(rules.split("사진 첨부 오류 고쳐줘\n그리고 음성 녹음 길이 제한도 늘려줘")) == 2)

print("2. 갈 곳")
for t in ("네이티브로 새로짜", "알림이 종류별로 다떴으면 좋겠어", "대화에서 위에 블랙박스 영역이 너무 넓음", "영어로는 출력하지마라",
          "네이티브 화면으로 가기 버튼이 동작하지않아", "플롭 아이콘 좀 더 둥글게", "다시 신청해봐", "들어가는 모션도 어색하네"):
    check("일: " + t, rules.kind(t) == "task")
for t in ("안녕", "안녕?", "테스트 텍스트", "집도착!", "오늘 날씨", "왜 맥화면 조작못해", "좋아 고마워", "주말에 갈만한 전시 추천"):
    check("대화: " + t, rules.kind(t) == "ask")
check("요청했는데 안 움직이는디? 는 일", rules.kind("그리고 이 화면에서 점점점 애니메이션 요청했는데 안움직이는디?") == "task")
check("찾아낼것 은 인터넷 찾기가 아니다", rules.find("글꼴 알고리즘 개선점 찾아낼것") is None)
check("서버 로그 알아봐 줘 는 인터넷 찾기가 아니다", rules.find("shop 서버 로그 확인해서 왜 꺼졌는지 알아봐 줘") is None)

check("물음 뒤 사정 붙인 말은 대화 (승인은 언제나? 금요일날 결제했는데)", rules.kind("보통 개발자 계정 승인은 언제나? 금요일날 결제했는데") == "ask" and not rules.is_mine("보통 개발자 계정 승인은 언제나? 금요일날 결제했는데"))
check("이미 한 일은 내 할 일이 아니다", not rules.is_mine("내일 병원 예약했어") and rules.due("저번주 금요일에 결제") is None)

print("3. 내 할 일의 때")
now = datetime(2026, 11, 30, 1, 40)
d = rules.due("3시에 책 반납", now)
check("3시에 책 반납 → 오늘 15:00, 제목 '책 반납'", d and d["day"] == "2026-11-30" and d["time"] == "15:00" and d["rest"] == "책 반납")
d = rules.due("금요일까지 서류 제출해야 함", now)
check("금요일까지 → 그 금요일, 시각 없음", d and d["day"] == "2026-12-04" and d["time"] is None)
check("되풀이는 할 일 때가 아니다", rules.due("매일 8시 약 먹기", now) is None)
check("때 없는 할 일", rules.due("마트 가서 세제 사기", now) is None)
check("3시에 책 반납 은 사람이 하는 일", rules.is_mine("3시에 책 반납"))
check("모레 고객 상담 있어 는 사람이 하는 일", rules.is_mine("모레 고객 상담 있어"))
check("내일 3시에 회의록 정리해 줘 는 사람 몫이 아니다", not rules.is_mine("내일 3시에 회의록 정리해 줘"))

st, w = route_eval.build()
import schedule  # noqa: E402
schedule.SCH = schedule.Scheduler(st, w)
out = w.capture("내일 오후 3시에 책 반납", "hub", "auto", None, att="")
tom = (date.today() + timedelta(days=1)).isoformat()
check("받기: 일정으로 감", out["route"]["to"] == "schedule" and out["parts"] == [])
check("받기: 날과 시각, 제목에서 때를 뗌", out["schedule"][0]["event"] == {"title": "책 반납", "day": tom, "time": "15:00"})

print("4. 이번 주 맞힌 비율과 고친 말")
w.capture("모임 안내서 만들어줘", "hub", "auto", None, att="")
o2 = w.capture("회의록 양식 만들어줘", "hub", "auto", None, att="")
fn = {p: f for p, m, f in w._eval_routes}
check("state.route.week 가 있다", isinstance(st.state().get("route", {}).get("week"), dict))
wk = fn["/route/week"](H({}), {})
check("최근 7일: 받은 말 3개, 고친 것 0, 100%", wk["n"] == 3 and wk["fixed"] == 0 and wk["rate"] == 100)
# 바꾸기: 일 → 대화
jid = o2["parts"][0]["id"]
r = fn["/reroute"](H({"job": jid, "to": "talk"}), {})
check("바꾸기 됨", r.get("ok"))
wk = fn["/route/week"](H({}), {})
check("고친 말이 비율에 든다", wk["fixed"] == 1 and wk["rate"] < 100 and "바꿨어요" in wk["line"])
check("고친 말을 기억(was 함께)", any(f.get("to") == "talk" and f.get("was") == "task" for f in wk["fixes"]))
o3 = w.capture("회의록 양식 만들어줘", "hub", "auto", None, att="")
check("같은 말은 다음부터 대화로 (by you)", o3["route"]["to"] in ("talk", "pending") and o3["route"]["by"] == "you")
items = route_eval.fix_items(route_eval.tmp + "/data/plop.db")
check("고친 말이 정답 세트로 읽힌다", any(i["text"] == "회의록 양식 만들어줘" and i["gold"]["to"] == "a" for i in items))

print("5. 대화 답은 빠른 AI 로 (talk_fast)")
import config as _cfg, store as _store, worker as _worker, talkroute as _tr  # noqa: E402


class E:
    def __init__(self, name, label, typ):
        self.name, self.label, self.type = name, label, typ

    def available(self):
        return True


gem, cla = E("gemini", "Gemini", "agy"), E("claude", "Claude", "claude_code")
st5 = _store.Store(route_eval.tmp + "/data/fast.db")
w5 = _worker.Worker(st5, "http://127.0.0.1:1")
w5._choose = lambda role, req=None, size=None, want=None, cat=None, how="user", stick=None: (
    [(gem, None), (cla, "sonnet")], [(gem, None), (cla, "sonnet")],
    {"engine": "gemini", "label": "Gemini", "why": "잘해서", "by": "card"})
_tr.install(st5, w5, [], route_eval.Bad)
# 기본은 공통 배정 결과를 따르고, 설정한 빠른 대화 선호는 그대로 동작한다.
check("선호 미설정 시 배정 순서를 지킨다", w5._choose("talk")[0][0][0] is gem)
_cfg.get()["talk_fast"] = "claude:sonnet"
import route as _route  # noqa: E402
o, _, pk = w5._choose("talk", req=_route.request("오늘 뭐 먹지", role="talk"))
check("그냥 묻는 말은 Claude sonnet 이 먼저", o[0][0].name == "claude" and o[0][1] == "sonnet" and pk["by"] == "fast")
check("빠른 AI 까닭 한 줄", "빠른" in pk["why"] and o[1][0].name == "gemini")
o, _, pk = w5._choose("talk", req=_route.request("넌 뭘 더 추천해? 앱 퀄리티 높이려면", role="talk"))
check("생각·추천 이야기는 빠른 길로 가로채지 않는다 (1.16.7)", o[0][0].name == "gemini")
o, _, pk = w5._choose("talk", req=_route.request("이 문장 다듬어 줘", role="talk"))
check("글 다듬기 이야기도 카드대로 (1.16.7)", o[0][0].name == "gemini")
o, _, pk = w5._choose("talk", req=_route.request("오늘 뭐 먹지", role="talk", need="research", uses=["web"]))
check("인터넷 찾기는 그대로", o[0][0].name == "gemini")
o, _, pk = w5._choose("talk", req=_route.request("오늘 뭐 먹지", role="talk"), want="gemini")
check("사람이 고른 AI 는 그대로", o[0][0].name == "gemini")
o, _, pk = w5._choose("work", req=_route.request("보고서 써 줘"))
check("일은 그대로", o[0][0].name == "gemini")
o, _, pk = w5._choose("talk", req=_route.request("그건 왜 그럴까", role="talk"), stick="gemini")
check("Gemini 와 하던 대화를 잇는 물음은 Gemini 가", o[0][0].name == "gemini")
w5.cool["claude"] = 9e12
o, _, pk = w5._choose("talk", req=_route.request("오늘 뭐 먹지", role="talk"))
check("Claude 가 한도로 쉬면 원래 차례", o[0][0].name == "gemini")
w5.cool.clear()
_c = _cfg.get()
_c["talk_fast"] = False
o, _, pk = w5._choose("talk", req=_route.request("오늘 뭐 먹지", role="talk"))
check("talk_fast false 면 끔", o[0][0].name == "gemini")
_c.pop("talk_fast", None)

print("6. 일 난이도에 맞춘 모델과 노력 (1.15.1)")
from engines.claude_code import ClaudeCode  # noqa: E402
from engines.agy import Agy  # noqa: E402
from engines.base import Req  # noqa: E402
cc = ClaudeCode("claude", {"type": "claude_code"})
ag = Agy("gemini", {"type": "agy"})
check("Claude 노력(12-03 사용자 \"웬만한 일은 높음~아주 높음\"): 쉬움 high · 보통 high · 어려움 xhigh · 크고 어려움 xhigh",  # polish-1210 cards.json effort_by_level 을 따름
      [_route.effort_for(cc, lv) for lv in (2, 3, 4, 5)] == ["high", "high", "xhigh", "xhigh"])
check("Gemini 는 노력을 따로 주지 않는다(모델 이름에 들어 있음)", _route.effort_for(ag, 3) == "")
ag.models = lambda: ["gemini-4-hydrogen-low", "gemini-4-neon-medium", "gemini-4-neon-high", "gemini-4-neon-xhigh", "gemini-4-carbon-medium"]
check("Gemini 모델: 쉬움 Hydrogen Low · 보통 Neon Medium · 어려움 Neon High",
      [_route.model_for(ag, None, lv) for lv in (2, 3, 4, 5)] == ["gemini-4-hydrogen-low", "gemini-4-neon-medium", "gemini-4-neon-high", "gemini-4-neon-xhigh"])
check("조사는 Carbon", _route.model_for(ag, "research", 4) == "gemini-4-carbon-medium")
check("대화는 Hydrogen Low (1.16.8)", _route.model_for(ag, None, 3, role="talk") == "gemini-4-hydrogen-low")
check("대화의 글 다듬기도 빨리 답하는 모델 (1.16.8)", _route.model_for(ag, "write", 3, role="talk") == "gemini-4-hydrogen-low")
check("찾아서 답할 말도 빨리 답하는 모델", _route.model_for(ag, "research", 3, role="talk") == "gemini-4-hydrogen-low")
ag.models = lambda: ["gemini-4-neon-medium", "gemini-helium-low", "gemini-4-neon-high"]
check("쓰던 모델이 사라지면 적어 둔 다음 모델, 일은 난이도에 맞는 모델",
      [_route.model_for(ag, "research", 3, role="talk"), _route.model_for(ag, None, role="plan"), _route.model_for(ag, "research", 3)]
      == ["gemini-helium-low", "gemini-helium-low", "gemini-4-neon-medium"])
ag.models = lambda: []
check("켜자마자 목록을 아직 몰라도 대화와 나누기는 무거운 기본 모델로 가지 않는다",
      [_route.model_for(ag, "research", 3, role=r) for r in ("talk", "plan")] == ["gemini-4-hydrogen-low"] * 2 and _route.model_for(ag, "research", 3) == "")
cc2 = ClaudeCode("claude", {"type": "claude_code", "effort": False})
check("설정 effort false 면 끔", _route.effort_for(cc2, 4) == "")
try:
    cmd = cc.start.__func__  # noqa: F841
except Exception:
    pass
r = Req("work", "x", model="opus", effort="high", data_dir=route_eval.tmp + "/data", job_id=1, plop_url="http://x", here=PLOP)
check("Req 에 effort", r.effort == "high")

print("7. 화면에 보일 모델과 노력 (pick.model_label·effort_step, 1.16.3)")
pk = _route.detail({"engine": "claude", "label": "Claude", "why": "x", "by": "card"}, cc, "opus", 3)
check("Claude 보통 일: Opus · 높음 3/4 (1.16.6)", pk["model_label"] == "Opus" and pk["effort"] == "high" and pk["effort_label"] == "높음"
      and pk["effort_step"] == 3 and pk["effort_of"] == 4 and pk["why"] == "x")
pk = _route.detail({"engine": "gemini"}, ag, "gemini-4-neon-high", 4)
check("Gemini 는 모델 이름에서: Neon · 높음 3/4", pk["model_label"] == "Neon" and pk["effort_step"] == 3 and pk["effort_label"] == "높음")
pk = _route.detail({"engine": "local"}, E("local", "로컬", "openai"), "", 3)
check("노력을 고르지 않는 엔진은 키가 없다", "effort" not in pk and "model_label" not in pk)
pk = _route.detail({"engine": "claude", "model": "opus", "effort": "high"}, cc, "sonnet", 2)
check("넘겨받으면 새 값으로 바뀐다", pk["model_label"] == "Sonnet" and pk["effort"] == "high")  # polish-1210 쉬운 일도 high

print("\n모두 통과: %d" % check.n)
