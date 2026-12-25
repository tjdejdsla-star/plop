#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""12-03 plop 분배표 시험 (서버·AI 없이).  python3 tests/alloc_1203_test.py
일의 모습(종류·난이도·크기·손맛·위험) → 출발 단계, 지난 결과·다시 하는 횟수·한도 빠르기로 올리고 내리기,
바로 답하는 자리 지키기, 기록 남기기."""
import json, os, sys, tempfile, time
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop-alloc-"))
os.makedirs(tmp + "/data"); os.makedirs(tmp + "/Work/_AI작업실")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0",
                  PLOP_SCHED_TICK="99999", PYTHONDONTWRITEBYTECODE="1")
os.environ.pop("PLOP_CARDS", None)   # 진짜 cards.json 의 분배표로 본다
json.dump({"route": {"missions": "off", "council": "off"}}, open(tmp + "/data/config.json", "w"))
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import alloc, config, route  # noqa: E402

bad = 0


def check(name, ok, got=None):
    global bad
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok or got is None else "   → %r" % (got,)), flush=True)
    bad += 0 if ok else 1


class E:
    def __init__(self, name, type_, label, auth="subscription", conf=None, models=None):
        self.name, self.type, self.label, self.auth, self.conf, self._m = name, type_, label, auth, conf or {}, models

    def models(self):
        return self._m


C = E("claude", "claude_code", "Claude", models=["fable", "opus", "sonnet", "haiku"])
G = E("gemini", "agy", "Gemini", models=["gemini-4-hydrogen-low", "gemini-4-neon-medium", "gemini-4-neon-high", "gemini-4-neon-xhigh",
                                         "gemini-4-carbon-low", "gemini-4-carbon-medium", "gemini-4-carbon-high"])


def req(need, level="normal", size="light", feel=False, risk=False, **more):
    uses = (["feel"] if feel else []) + (["risk"] if risk else [])
    r = route.request("x", role="work", need=need, size=size, level=level, uses=uses)
    r.update(more)
    return r


def me(eng, r):
    a = route.alloc_for(eng, r)
    return (a["model"], a["effort"]) if a else None


print("1. 일의 모습으로 출발 단계")
check("쉬운 일은 Sonnet 보통", me(C, req("code", "easy")) == ("sonnet", "medium"), me(C, req("code", "easy")))
check("보통 코드는 Opus 높음", me(C, req("code")) == ("opus", "high"), me(C, req("code")))
check("보통이지만 길게 이어지는 코드는 Opus 아주 높음", me(C, req("code", size="heavy")) == ("opus", "xhigh"))
check("어려운 코드는 Opus 아주 높음", me(C, req("code", "hard")) == ("opus", "xhigh"))
check("어렵고 큰 코드, 어렵고 큰 설계·판단, 섬세한 디자인 기획(손맛)도 Opus 아주 높음", {me(C, req("code", "hard", "heavy")), me(C, req("think", "hard", "heavy")), me(C, req("think", "hard")),
                                                                      me(C, req("think", "hard", feel=True)), me(C, req("code", "hard", "heavy", feel=True))} == {("opus", "xhigh")})
check("손맛으로 갈리는 보통 일(화면 움직임 다듬기)은 한 칸 더: Opus 아주 높음", me(C, req("code", feel=True)) == ("opus", "xhigh") and me(G, req("code", feel=True))[0] == "gemini-4-neon-high")
check("손맛이어도 쉬운 일·글은 그대로", me(C, req("code", "easy", feel=True)) == ("sonnet", "medium") and me(C, req("write", feel=True)) == ("opus", "high"))
check("보통 난이도의 크고 섬세한 디자인 손보기도 최대까지는 안 감", me(C, req("code", "normal", "heavy", feel=True)) == ("opus", "xhigh"))
check("어려운 조사는 노력을 더 줘도 같아 Opus 높음까지만", me(C, req("research", "hard", "heavy")) == ("opus", "high"))
check("보통 글쓰기·파일 일은 Opus 높음", me(C, req("write")) == ("opus", "high") and me(C, req("files", size="heavy")) == ("opus", "high"))
check("쉬운데 위험한 일은 가볍게 하지 않음(Opus 높음)", me(C, req("files", "easy", risk=True)) == ("opus", "high"))
check("가벼운 부탁(바로 답)은 Sonnet 낮음", me(C, req("simple", "easy", quick=True)) == ("sonnet", "low"))
check("Gemini 보통 일은 Neon 보통", me(G, req("code"))[0] == "gemini-4-neon-medium", me(G, req("code")))
check("Gemini 조사는 Carbon", [me(G, req("research", lv))[0] for lv in ("easy", "normal", "hard")] == ["gemini-4-carbon-low", "gemini-4-carbon-medium", "gemini-4-carbon-high"])
check("Gemini 글쓰기는 Carbon", me(G, req("write"))[0] == "gemini-4-carbon-medium" and me(G, req("write", "hard"))[0] == "gemini-4-carbon-high")
check("Gemini 어렵고 큰 코드는 Neon 아주 높음", me(G, req("code", "hard", "heavy"))[0] == "gemini-4-neon-xhigh")
check("모델을 못박은 엔진은 분배표를 쓰지 않음", route.alloc_for(E("c2", "claude_code", "C", conf={"model": "opus"}, models=["opus"]), req("code")) is None)
check("대화는 분배표가 아니라 빠른 길", route.alloc_for(C, dict(req("code"), role="talk")) is None)
X = E("codex", "codex", "Codex", models=["gpt-7-astra", "gpt-6.3-astra", "gpt-7-sol"])
check("표에 가족 이름만 적힌 AI 는 지금 내놓는 첫 모델로", (me(X, req("code")), me(X, req("code", "easy")), me(X, req("code", "hard"))) == (("gpt-7-astra", "high"), ("gpt-7-sol", "medium"), ("gpt-7-astra", "xhigh")),
      (me(X, req("code")), me(X, req("code", "easy")), me(X, req("code", "hard"))))
check("쉬는 모델이면 표의 가까운 아래 단계", me(C, req("code", "hard", resting={"claude:opus"})) == ("sonnet", "high") and me(C, req("code", resting={"gemini:opus"})) == ("opus", "high"), me(C, req("code", "hard", resting={"claude:opus"})))

print("2. 다시 하는 일은 한 칸씩 (먼저 노력, 그다음 모델)")
check("보통 코드 1번 다시: Opus 아주 높음", me(C, req("code", redo=1)) == ("opus", "xhigh"))
check("보통 코드 2번 다시: 어려운 일이 아니면 최대까지는 안 감", me(C, req("code", redo=2)) == ("opus", "xhigh"))
check("어려운 코드 1번 다시: Opus 최대", me(C, req("code", "hard", redo=1)) == ("opus", "max"))
check("쉬운 일 1번 다시: Sonnet 높음, 2번: Opus 보통", me(C, req("write", "easy", redo=1)) == ("sonnet", "high") and me(C, req("write", "easy", redo=2)) == ("opus", "medium"))
check("검토에서 지적받은 어려운 일(stuck)도 한 칸 위", me(C, req("code", "hard", stuck=True)) == ("opus", "max"))
check("조사도 모자라면 위 끝을 넘어 올림", me(C, req("research", redo=1)) == ("opus", "xhigh"))

print("3. 한도 빠르기")
now = 1796248911.0
week = lambda pct, hours_in: [{"name": "이번 주", "pct": pct, "reset": now + (168 - hours_in) * 3600}]
check("거의 안 썼으면 넉넉", alloc.pace(week(3, 2), now)["state"] == "ok")
check("고르게 쓰는 중이면 넉넉 (나흘째 50%)", alloc.pace(week(50, 90), now)["state"] == "ok")
check("이번 주 실제(6시간에 21%, 최근 6.3%/시간)는 위험", alloc.pace(week(21, 6), now, recent={"이번 주": 6.3})["state"] == "crit")
check("같은 21% 라도 그 뒤 잠잠하면 풀림", alloc.pace(week(21, 30), now, recent={"이번 주": 0.0})["state"] == "ok")
check("지난주 실제(100시간째 55%, 밤새 4%/시간)는 위험", alloc.pace(week(55, 99.6), now, recent={"이번 주": 4.1})["state"] == "crit")
check("닷새째 82% 는 빠듯", alloc.pace(week(82, 128.8), now)["state"] == "tight", alloc.pace(week(82, 128.8), now))
check("92% 넘으면 남겨 두기", alloc.pace(week(93, 150), now)["state"] == "reserve")
check("5시간 창이 더 빠듯하면 그쪽을 따름",
      alloc.pace(week(20, 80) + [{"name": "5시간", "pct": 80, "reset": now + 3.5 * 3600}], now)["name"] == "5시간")
check("품질 먼저 설정이면 한도를 보지 않음", alloc.pace(week(95, 100), now, save="quality")["state"] == "ok")
tight, crit, rsv = {"claude": {"state": "tight", "pct": 60, "name": "이번 주"}}, {"claude": {"state": "crit", "pct": 21, "name": "이번 주"}}, {"claude": {"state": "reserve", "pct": 95, "name": "이번 주"}}
check("빠듯: 보통 코드는 그대로 Opus 높음", me(C, req("code", pace=tight)) == ("opus", "high"))
check("빠듯: 맨 위 노력은 쓰지 않음(어려운 코드 Opus 높음)", me(C, req("code", "hard", pace=tight)) == ("opus", "high"))
check("빠듯: 어렵고 큰 설계도 Opus 높음", me(C, req("think", "hard", "heavy", pace=tight)) == ("opus", "high"))
check("위험: 보통 코드는 Sonnet 높음", me(C, req("code", pace=crit)) == ("sonnet", "high"), me(C, req("code", pace=crit)))
check("위험: 어려운 코드, 크고 길게 이어지는 일은 모델을 내리지 않음(Opus 높음)", {me(C, req("code", "hard", "heavy", pace=crit)), me(C, req("code", size="heavy", pace=crit)), me(C, req("files", size="heavy", pace=crit))} == {("opus", "high")})
check("위험: 손맛으로 갈리는 일은 모델을 내리지 않음(Opus 높음)", me(C, req("code", feel=True, pace=crit)) == ("opus", "high"))
check("위험해도 위험한 일은 내리지 않음", me(C, req("code", risk=True, pace=crit)) == ("opus", "high"))
check("위험해도 다시 하는 일은 올림", me(C, req("code", redo=1, pace=crit)) == ("opus", "xhigh"))
check("다른 AI 의 한도는 이 AI 단계에 영향 없음", me(G, req("code", pace=crit))[0] == "gemini-4-neon-medium")
a = route.alloc_for(C, req("code", pace=crit))
check("까닭 한 줄에 한도 사정이 들어감", "이번 주 한도" in alloc.why(a, "Sonnet") and "Sonnet 높음" in alloc.why(a, "Sonnet"), alloc.why(a, "Sonnet"))

print("4. 지난 결과로 올리고 내리기")
tabs = {"claude_code": route.alloc_table(C)}
rows = lambda n, nbad, step, need="code", lv=3, day="9999-01-01": [{"kind": "claude_code", "need": need, "feel": 0, "lv": lv, "step": step, "day": day,
                                                                     "marks": "done,redo" if i < nbad else "done"} for i in range(n)]
h_bad = alloc.stats(rows(6, 3, 3), tabs)
check("이 단계에서 6번에 3번 다시 했으면 한 칸 올림", me(C, req("code", hist=h_bad)) == ("opus", "xhigh"))
check("다른 종류의 일에는 번지지 않음", me(C, req("write", hist=h_bad)) == ("opus", "high"))
check("기록이 적으면(3번) 올리지 않음", me(C, req("code", hist=alloc.stats(rows(3, 3, 3), tabs))) == ("opus", "high"))
check("이 표를 쓰기 전의 기록은 세지 않음(단계 번호의 뜻이 달랐다)", alloc.stats(rows(6, 3, 3, day="2026-12-01"), tabs) == {} and alloc.stats(rows(1, 0, 3, day=tabs["claude_code"]["since"]), tabs) != {})
h_low = alloc.stats(rows(5, 0, 2), tabs)
check("넉넉할 때는 깨끗한 기록이 있어도 내리지 않음", me(C, req("code", hist=h_low)) == ("opus", "high"))
check("빠듯할 때 한 칸 아래 기록이 깨끗하면 내려 봄", me(C, req("code", hist=h_low, pace=tight)) == ("opus", "medium"))
clean = alloc.stats(rows(8, 0, 3), tabs)
plain_save = me(C, req("code", hist=clean))
config.get()["route"]["save"] = "save"
check("아껴 쓰기면 이 단계 기록이 여덟 번 깨끗할 때 한 칸 내려 봄", (plain_save, me(C, req("code", hist=clean)), me(C, req("code", "hard", hist=alloc.stats(rows(8, 0, 4, lv=4), tabs)))) == (("opus", "high"), ("opus", "medium"), ("opus", "xhigh")))
del config.get()["route"]["save"]
h_low_bad = alloc.stats(rows(5, 2, 2), tabs)
check("내려서 다시 하게 됐던 종류는 내리지 않음", me(C, req("code", hist=h_low_bad, pace=tight)) == ("opus", "high"))
check("어려운 일·위험한 일은 내려 보지 않음", me(C, req("code", "normal", risk=True, hist=h_low, pace=tight)) == ("opus", "high"))
check("단계를 모르는 옛 기록은 세지 않음", alloc.stats([{"kind": "claude_code", "need": "code", "lv": 3, "model": "", "marks": "done"}], tabs) == {})
check("옛 기록의 모델과 노력으로 단계 짐작", alloc.step_of(tabs["claude_code"], "opus", "high") == 3 and alloc.step_of(tabs["claude_code"], "sonnet") == 0 and alloc.step_of(tabs["claude_code"], "fable") is None)

print("5. 누구에게 맡길지: 바로 답하는 자리는 지키고, 긴 일부터 양보")
both = [(C, ""), (G, "")]
plain = route.request("이번 주 회의 내용 정리해줘", role="work")
check("넉넉하면 적힌 순서(Claude)", route.rank(both, dict(plain, pace={"claude": {"state": "ok"}}))[1]["engine"] == "claude")
o, p = route.rank(both, dict(plain, pace=tight))
check("빠듯하면 어느 AI 든 비슷한 일은 Gemini 에게", p["engine"] == "gemini" and "한도" in p["why"], p)
check("빠듯해도 코드는 Claude", route.rank(both, dict(req("code"), pace=tight))[1]["engine"] == "claude")
check("위험해도 코드는 AI 를 바꾸지 않고 Claude 안에서 한 단계 낮춤(Sonnet 높음)",
      route.rank(both, dict(req("code"), pace=crit))[1]["engine"] == "claude" and me(C, dict(req("code"), pace=crit)) == ("sonnet", "high"))
check("빠듯할 때 어려운 판단은 Claude 에 남고, 위험해지면 양보", route.rank(both, dict(req("think", "hard"), pace=tight))[1]["engine"] == "claude"
      and route.rank(both, dict(req("think", "hard"), pace=crit))[1]["engine"] == "gemini")
check("두 AI 가 다 빠듯하면 옮기지 않음", route.rank(both, dict(plain, pace=dict(tight, gemini={"state": "tight", "pct": 70})))[1]["engine"] == "claude")
check("위험해도 길고 어려운 코드는 Claude", route.rank(both, dict(req("code", "hard", "heavy"), pace=crit))[1]["engine"] == "claude")
talk = route.request("그거 뭐였지", role="talk")
check("대화는 위험해도 그대로(적힌 순서)", route.rank(both, dict(talk, pace=crit))[1]["engine"] == "claude")
check("대화는 97% 넘어야 양보", route.rank(both, dict(talk, pace=rsv))[1]["engine"] == "claude"
      and route.rank(both, dict(talk, pace={"claude": {"state": "reserve", "pct": 98}}))[1]["engine"] == "gemini")
check("거의 다 쓰면 일은 다른 AI 에게", route.rank(both, dict(req("code", "hard", "heavy"), pace=rsv))[1]["engine"] == "gemini")
order, pick = route.rank(both, dict(req("code", "hard", "heavy", feel=True)))
check("고른 모델이 차례에 실림(Opus)", order[0][1] == "opus", order[0][1])
d = route.detail(pick, C, "opus", 5, "work", req=req("code", "hard", redo=1))
check("일 카드에 모델·노력·따져 본 것", d.get("effort") == "max" and d["alloc"]["step"] == 5 and "Opus 최대" in d.get("how", ""), d)
d2 = route.detail(d, C, "opus", 5, "work", req=req("code", "hard", redo=1))
check("까닭을 두 번 붙이지 않음", d2["why"] == d["why"] and d2["why"].count(d2["how"]) == 1)
d3 = route.detail(pick, C, "sonnet", 5, "work", req=req("code", "hard", "heavy", feel=True))
check("한도로 모델이 바뀌었으면 예전 표의 노력", d3.get("effort") == "xhigh" and "alloc" not in d3, d3)
d4 = route.detail(pick, C, "opus", 3, "work", req=req("code"))
check("기본 그대로면 까닭을 덧붙이지 않음", "how" not in d4 and d4["effort"] == "high")
check("직접 고른 노력이 앞섬", route.detail(pick, C, "opus", 3, "work", effort_override="max", req=req("code"))["effort"] == "max")
check("req 없이 부르면 표 밖의 기본값", route.model_for(C, "think", 5) == "opus" and route.effort_for(C, 4, "opus") == "xhigh")

print("6. 기록 남기기와 worker 연결")
import store as store_mod  # noqa: E402
import worker as worker_mod  # noqa: E402
st = store_mod.Store(tmp + "/data/plop.db")
eid = st.add_entry("버튼 색 바꿔줘", "test") if hasattr(st, "add_entry") else None
jid = st.add_job(eid, "버튼 색 바꿔줘", "버튼 색 바꾸기", "작업실", [], need="code", lvl="normal", uses="see,feel")
st.update_job(jid, quiet=True, engine="claude", model="opus", status="done",
              pick={"engine": "claude", "model": "opus", "alloc": {"step": 2, "base": 2, "trace": []}})
w = worker_mod.Worker(st, "http://127.0.0.1:1")
r = w._job_req(st.job(jid))
check("일에 손맛 표시가 실림, 꼭 필요한 것은 그대로", r["feel"] is True and r["see"] is True and r["risk"] is False and r["lv"] == 3, r)
check("처음에는 다시 한 적 없음", r["redo"] == 0)
check("uses 칸에 손맛·위험을 함께 적음", worker_mod._uses_of({"uses": ["web", "bogus"], "feel": True, "risk": "high"}) == "web,feel,risk"
      and worker_mod._uses_of({"uses": [], "risk": "low"}) is None)
w._mark(st.job(jid), C, "done")
w.note_redo(jid)
got = st.alloc_rows()
check("표시에 모델·단계·난이도·손맛이 함께 남음", len(got) == 1 and got[0]["step"] == 2 and got[0]["lv"] == 3 and got[0]["feel"] == 1
      and set(got[0]["marks"].split(",")) == {"done", "redo"}, got)
check("다시 시킨 횟수가 세어짐", w._job_req(st.job(jid))["redo"] == 1)
ms = {(x["engine"], x["kind"]): x for x in st.marks_sum()}
check("다시 시킨 것은 AI 고르기에서 못 끝낸 것과 같은 무게", ms[("claude", "code")]["failed"] == 1 and ms[("claude", "code")]["done"] == 1, ms)
for what in ("fix", "pass", "pass", "fix", "fix"):
    st.mark("codex", "code", what)
ms = {(x["engine"], x["kind"]): x for x in st.marks_sum()}
check("검토에서 나온 고칠 것은 통과와 지우고 남은 만큼만", ms[("codex", "code")] == {"engine": "codex", "kind": "code", "done": 0, "failed": 1, "up": 0, "down": 0}, ms)
st.rate_job(jid, -1)
check("별로도 단계와 함께 남고 다시 한 횟수에 들어감", w._job_req(st.job(jid))["redo"] == 2 and any("down" in x["marks"] for x in st.alloc_rows()))
st.set("limit_week", {"pct": 21, "reset": time.time() + 162 * 3600, "status": "allowed"})
st.set("ai_usage", {"gemini": {"windows": [{"name": "이번 주", "pct": 45, "reset": time.time() + 128 * 3600},
                                            {"name": "5시간", "pct": 12, "reset": time.time() + 1.5 * 3600},
                                            {"name": "이번 주", "pct": 99, "reset": time.time() + 99999, "group": "Claude·GPT"}]}})
w._pace_c = None
pc = w._pace()
check("Claude·Gemini 한도 빠르기를 각자 알려 준 값으로 잼", set(pc) >= {"claude", "gemini"} and pc["gemini"]["state"] in alloc.STATES, pc)
check("딸린 다른 모델 묶음은 보지 않음", pc["gemini"]["pct"] != 99)

json.dump({"route": {"missions": "off", "council": "off", "pace": "off"}}, open(tmp + "/data/config.json", "w"))
config.reload()
w._pace_c = None
off = w._pace()
check("설정에서 한도 보기를 끄면 모든 AI 가 넉넉으로 (늘 기준표대로)", off and all(v["state"] == "ok" for v in off.values()) and "claude" in off, off)
jr = w._job_req(st.job(jid))
check("끄면 보통 코드는 한도와 상관없이 Opus", me(C, dict(req("code"), pace=jr["pace"])) == ("opus", "high")
      and route.rank(both, dict(plain, pace=jr["pace"]))[1]["engine"] == "claude")
check("끈 설정은 다른 설정을 저장해도 남음", route.settings()["pace"] == "off")

print("\n모두 통과 (alloc_1203)" if not bad else "\n실패 %d개" % bad)
sys.exit(1 if bad else 0)
