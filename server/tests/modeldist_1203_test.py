#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""12-03 모델 분배 고치기 시험 (서버 없이).  python3 tests/modeldist_1203_test.py
1) 비슷한 일은 요즘 덜 맡은 구독 AI 에게, 어려운 일·뚜렷이 더 맞는 일은 그대로.
2) 한도·실패로 넘어갔던 AI 에 이어 시키기가 붙지 않고 다시 고른다. 하던 대화를 이을 때도 일에 맞는 모델."""
import json, os, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop-modeldist-"))
os.makedirs(tmp + "/data"); os.makedirs(tmp + "/Work/_AI작업실")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_CARDS=HERE + "/cards-test.json", PLOP_RAM_GATE="0",
                  PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_SCHED_TICK="99999", PYTHONDONTWRITEBYTECODE="1")
json.dump({"route": {"missions": "off", "council": "off"}}, open(tmp + "/data/config.json", "w"))
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import route  # noqa: E402

bad = 0


def check(name, ok):
    global bad
    print(("  통과  " if ok else "  실패  ") + name, flush=True)
    bad += 0 if ok else 1


class E:
    def __init__(self, name, type_, label, auth="subscription", conf=None):
        self.name, self.type, self.label, self.auth, self.conf = name, type_, label, auth, conf or {}


C, G, L = E("claude", "claude_code", "Claude"), E("gemini", "agy", "Gemini"), E("local", "openai", "Gemma", "local")
both = [(C, ""), (G, "")]
plain_req = route.request("이번 주 회의 내용 정리해줘", role="work")
plain_req["level"] = route.LEVELS["normal"]

base = route.rank(both, plain_req)[1]
check("load 를 주지 않으면 예전 그대로(적힌 순서)", base["engine"] == "claude")
o, p = route.rank(both, plain_req, load={"claude": 0.85, "gemini": 0.15})
check("비슷한 일은 요즘 덜 맡은 Gemini 에게", p["engine"] == "gemini" and p["by"] == "spread")
check("까닭에 '요즘 덜 맡은' 이 들어감", "요즘 덜 맡은" in p["why"])
check("넘길 곳으로 Claude 가 뒤에 남음", [e.name for e, _ in o] == ["gemini", "claude"])
check("몫 차이가 작으면 적힌 순서", route.rank(both, plain_req, load={"claude": 0.55, "gemini": 0.45})[1]["engine"] == "claude")
hard = dict(plain_req, level=route.LEVELS["hard"])
check("어려운 일은 몫과 상관없이 적힌 순서", route.rank(both, hard, load={"claude": 0.9, "gemini": 0.1})[1]["engine"] == "claude")
code = route.request("버그 고쳐줘", need="code")
check("뚜렷이 더 맞는 AI(코드=Claude)는 그대로", route.rank(both, code, load={"claude": 0.9, "gemini": 0.1})[1]["engine"] == "claude")
check("알려진 한도 쓴 비율도 몫으로 침", route.rank(both, plain_req, used={"claude": 70}, load={"claude": 0.4, "gemini": 0.4})[1]["engine"] == "gemini")
check("로컬에는 돌리지 않음(구독 AI 끼리만)", route.rank([(C, ""), (L, "")], plain_req, load={"claude": 0.95, "local": 0.0})[1]["engine"] != "local"
      or route.rank([(C, ""), (L, "")], plain_req)[1]["engine"] == "local")

# ---- 2. worker._choose_job (가짜 store 로)
import worker as worker_mod  # noqa: E402


class FakeStore:
    def __init__(self, rows=None):
        self.rows = rows or []

    def q(self, sql, args=()):
        return self.rows if "GROUP BY engine" in sql else []

    def marks_sum(self):
        return []

    def entry(self, _):
        return None

    def get(self, *_a, **_k):
        return None


w = worker_mod.Worker.__new__(worker_mod.Worker)
w.store = FakeStore([{"engine": "claude", "n": 9}, {"engine": "gemini", "n": 1}])
w._learn, w._learn_at, w._records = None, 0, {}
w.cool = {}
check("하루 몫 세기", abs(w._load()["claude"] - 0.9) < 1e-9)
w._load_c, w.store.rows = None, [{"engine": "claude", "n": 2}]
check("일이 적으면(4개 미만) 몫을 말하지 않음", w._load() == {})

calls = []


def fake_choose(role, req=None, size=None, want=None, cat=None, how="user", stick=None, free=False):
    calls.append((want, how))
    return [], [], None


w._choose = fake_choose
w._job_req = lambda j: {}
w._link_first = lambda j, out: out
j = {"id": 1, "kind": None, "followup": "더 고쳐줘", "session_id": "s1", "engine": "gemini", "want": None, "cat": "작업실",
     "pick": {"engine": "gemini", "by": "cool"}, "size": None}
w._choose_job(j)
check("한도로 넘어갔던 일의 이어 시키기는 다시 고름", calls[-1] == (None, "user"))
w._choose_job(dict(j, pick={"engine": "gemini", "by": "handoff"}))
check("실패로 넘겨받았던 일도 다시 고름", calls[-1] == (None, "user"))
w._choose_job(dict(j, pick={"engine": "gemini", "by": "rule"}))
check("제대로 골라 맡았던 일은 하던 대화를 이음", calls[-1] == ("gemini", "resume"))
w._choose_job(dict(j, want="claude", pick={"engine": "gemini", "by": "cool"}))
check("사람이 고른 AI 는 그대로 따름", calls[-1] == ("claude", "user"))

print("bad", bad)
sys.exit(1 if bad else 0)
