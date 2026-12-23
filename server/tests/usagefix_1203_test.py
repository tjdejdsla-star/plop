# -*- coding: utf-8 -*-
"""usagefix-1203: /usage 글 읽기, 같은 창 안에서 비율이 뒤로 가지 않기. python3 tests/usagefix_1203_test.py"""
import os, sys, time
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import usage

FAIL = []


def ok(c, what):
    print(("ok   " if c else "FAIL ") + what)
    if not c:
        FAIL.append(what)


class Store:
    def __init__(self):
        self.kv = {}
        self.n = 0

    def get(self, k, d=None):
        return self.kv.get(k, d)

    def set(self, k, v):
        self.kv[k] = v

    def changed(self):
        self.n += 1

    def x(self, *a):
        pass

    def q(self, *a):
        return [{"c": 0}]


TEXT = """You are currently using your subscription to power your Claude Code usage

Current week (all models): 71% used · resets Dec 10 at 1am (Asia/Seoul)
Current week (Fable): 68% used · resets Dec 10 at 1am (Asia/Seoul)

What's contributing to your usage?
Last 24h · 3487 requests · 822 sessions
  76%  Start fresh when you switch tasks · run /clear
"""
NOW = 1796293929.0   # 2026-12-03 19:32 KST
RESET = 1796832000.0  # 2026-12-10 01:00 KST
time.time = lambda: NOW + 60.0  # polish-1210 시험 속 리셋 시각(12-10 01:00)이 실제로 지나 '끝난 창'으로 버려졌다 → 시계를 시험 시점(12-03)에 고정

got = usage.parse_usage_text(TEXT, NOW)
ok(got == [("week", 71.0, RESET), ("week_fable", 68.0, RESET)], "주간·모델별 줄 읽기 %r" % (got,))
ok(usage.parse_usage_text("Current session: 1% used · resets 11pm (Asia/Seoul)", NOW)[0][:2] == ("five", 1.0), "세션 줄 = 5시간, 1% 는 1%")
r = usage.parse_usage_text("Current session: 12% used · resets 11pm (Asia/Seoul)", NOW)[0][2]
ok(r and 0 < r - NOW < 86400 and time.strftime("%H:%M", time.localtime(r)) in ("23:00",) or os.environ.get("TZ"), "시각만 있으면 다음 그 시각")
ok(usage.parse_usage_text("Current week (all models): 5% used · resets Jan 2 at 9:30am (Asia/Seoul)", NOW)[0][2] > NOW, "해 넘긴 날짜")
ok(usage.parse_usage_text("no numbers here") == [], "모르는 글은 빈 목록")

st = Store()
st.set("limit_five", {"pct": 25, "seen": NOW - 9e4, "reset": NOW + 3600})
ok(usage.note_usage_text(st, TEXT), "글 적기")
ok(st.get("limit_week")["pct"] == 71 and abs(st.get("limit_week")["reset"] - RESET) < 1, "주간 71%")
ok(st.get("limit_week_fable")["pct"] == 68, "Fable 68%")
ok(st.get("limit_five")["pct"] is None, "글에 없는 5시간 옛 값은 지움")
ok(st.get("usage_cmd_kinds") == ["week_fable"], "모델별 창 이름 기억")
ok(not usage.note_usage_text(st, "로그인이 풀렸어요"), "못 읽으면 False")
ok(st.get("limit_week")["pct"] == 71, "못 읽어도 옛 값 그대로")

# 다시 켤 때 옛 안내가 줄줄이 들어와도 뒤로 가지 않는다
for u in (0.26, 0.27, 0.38, 0.70):
    usage.note_rate_limit(st, {"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": u, "resetsAt": RESET, "status": "allowed"}}}})
ok(st.get("limit_week")["pct"] == 71, "옛 안내(26·27·38·70%)로 71% 가 내려가지 않음")
usage.note_rate_limit(st, {"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 0.73, "resetsAt": RESET}}}})
ok(st.get("limit_week")["pct"] == 73, "올라가는 안내는 그대로")
usage.note_rate_limit(st, {"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 0.02, "resetsAt": RESET + 7 * 86400}}}})
ok(st.get("limit_week")["pct"] == 2, "새 창(초기화 뒤)의 낮은 값은 받음")
usage.note_rate_limit(st, {"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 1.0, "resetsAt": time.time() - 3600}}}})
ok(st.get("limit_week")["pct"] == 2 and st.get("limit_week")["reset"] > time.time(), "끝난 지난 창의 옛 안내(100%)는 무시")
usage.note_rate_limit(st, {"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 0.9, "resetsAt": RESET}}}})
ok(st.get("limit_week")["pct"] == 2, "앞 창의 안내는 새 창 값을 덮지 않음")
usage.note_usage_text(st, "Current week (all models): 1% used · resets Dec 17 at 1am (Asia/Seoul)")
ok(st.get("limit_week")["pct"] == 1, "/usage 는 낮아져도 믿음")
ok(st.get("limit_week_fable")["pct"] is None, "사라진 모델별 창은 지움")

# 12-23 글에 "day 7 of 7" 이 끼어 이번 주 줄을 놓치고, 며칠 전 100% 에 멈춰 Claude 를 안 쓰던 것
got = usage.parse_usage_text("Current week (all models): 39% used · day 7 of 7 · resets Dec 10 at 1am (Asia/Seoul)\nCurrent week (Fable): 0% used · resets Dec 10 at 1am (Asia/Seoul)", NOW)
ok(got == [("week", 39.0, RESET), ("week_fable", 0.0, RESET)], "사이에 다른 말이 끼어도 읽기 %r" % (got,))
ok(usage.parse_usage_text("Current week (all models): 39% used", NOW) == [("week", 39.0, None)], "풀리는 때가 없어도 비율은 읽기")

HOUR = 3600
full = lambda ago: {"pct": 100, "status": "rejected", "reset": RESET, "seen": time.time() - ago}
st = Store()
st.set("limit_week", full(60))
ok(not usage.note_usage_text(st, "모르는 글") and usage.full_windows(st) == {"week"}, "방금 거절된 것은 글을 못 읽어도 믿음")
st.set("limit_week", full(2 * HOUR))
ok(not usage.note_usage_text(st, "Current week (Fable): 3% used") and not usage.full_windows(st), "이번 주 줄이 없으면 오래된 꽉 참은 버림")
ok(not st.get("usage_cmd_at"), "이번 주를 못 읽었으면 방금 받은 값이라고 하지 않음")
st.set("limit_five", dict(full(60), pct=None))
usage.note_usage_text(st, TEXT)
ok(not usage.full_windows(st), "글에 없는 5시간 창은 거절 표시도 지움")

# 한도가 일찍 풀리면 쉬던 AI 를 깨운다
import aiusage


class Eng:
    label = auth = ""
    conf = {}

    def __init__(self, name, type):
        self.name, self.type = name, type

    def available(self):
        return True


ENGS = {"claude": Eng("claude", "claude_code"), "gemini": Eng("gemini", "agy")}
aiusage.engines = type("E", (), {"confs": staticmethod(lambda: ENGS), "get": staticmethod(ENGS.get)})
said = {"claude": TEXT, "gemini": 100}
aiusage.claude_usage_text = lambda eng: said["claude"]
aiusage._ask = lambda eng, prev=None, force_account=False: {} if eng.type == "claude_code" else {"windows": [{"name": "이번 주", "pct": said["gemini"], "reset": RESET}]}
woke = []
aiusage.ON_LIFT = lambda name, keep: woke.append((name, sorted(keep)))
t = [NOW + 60.0]
time.time = lambda: t[0]


def turn(claude=None, gemini=None, later=60):
    t[0] += later
    said.update(claude=claude or said["claude"], gemini=said["gemini"] if gemini is None else gemini)
    del woke[:]
    aiusage.refresh(st)
    return list(woke)


FULL = TEXT.replace("71%", "100%")
st = Store()
st.set("limit_week", full(0))
ok(turn(FULL) == [], "정말 꽉 찼으면 깨우지 않음")
ok(turn(TEXT) == [("claude", [])], "공식 값이 내려가면 깨움")
ok(turn() == [], "한 번만 깨움")
st.set("limit_week", full(0))
ok(turn() == [] and turn() == [], "깨웠는데 곧 다시 거절되면 되풀이하지 않음")
ok(turn(later=HOUR) == [("claude", [])], "한 시간 뒤 한 번 더 깨움")
st.set("limit_week", full(0))
ok(turn(FULL.replace("68%", "100%"), later=HOUR) == [], "다시 꽉 차면 쉬게 둠")
ok(turn(TEXT.replace("68%", "100%"), later=HOUR) == [("claude", ["fable"])], "아직 꽉 찬 모델은 계속 쉼")
ok(turn(gemini=40) == [("gemini", [])], "Gemini 도 같음")

print("\n%d 실패" % len(FAIL) if FAIL else "\n모두 통과")
sys.exit(1 if FAIL else 0)
