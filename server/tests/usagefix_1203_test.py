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

print("\n%d 실패" % len(FAIL) if FAIL else "\n모두 통과")
sys.exit(1 if FAIL else 0)
