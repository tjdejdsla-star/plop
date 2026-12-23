#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""fast5-1223 시험: 길어진 일이 쓰는 양. 문맥이 차면 앞을 간추리게 하는 설정과, 이어 한 일은 이번 몫만 적는지 본다.
AI 를 부르지 않는다(가짜 엔진).  python3 tests/longjob_1223_test.py"""
import json, os, sys, tempfile

os.environ.setdefault("PLOP_RAM_GATE", "0")
for _k in ("CLAUDE_CODE_AUTO_COMPACT_WINDOW",):
    os.environ.pop(_k, None)
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
sys.path.insert(0, HERE)
import _kit  # noqa: E402,F401  진짜 claude·codex 를 부르지 않게
fails = 0


def check(name, cond, show=None):
    global fails
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        fails += 1
        if show is not None:
            print("     ", str(show)[:900])


T = os.path.realpath(tempfile.mkdtemp(prefix="longjob-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=T + "/Work")
os.makedirs(T + "/data")
os.makedirs(T + "/Work")
json.dump({"parallel": 2, "ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import store, worker  # noqa: E402
from engines import base, claude_code, codex  # noqa: E402

print("1. 문맥이 차면 간추리기")
seen = {}


class Caught:
    """실제로 켜지 않고 명령과 환경만 붙잡는다."""

    def __init__(self, eng, req, cmd, stdin_text="", env=None, **kw):
        seen.update(cmd=list(cmd), env=dict(env or {}))


claude_code.CliRun = codex.CliRun = codex._MailRun = Caught


def start(cls, conf, tools):
    seen.clear()
    cls("x", dict(conf)).start(base.Req("work" if tools == "full" else "talk", "글", system="지시", tools=tools, cwd=T, job_id=1,
                                        plop_url="http://127.0.0.1:1", data_dir=T + "/data", here=PLOP))
    return seen


KEY = "CLAUDE_CODE_AUTO_COMPACT_WINDOW"
check("Claude 일은 20만에서 간추린다", start(claude_code.ClaudeCode, {}, "full")["env"].get(KEY) == "200000", seen)
check("대화에는 손대지 않는다", KEY not in start(claude_code.ClaudeCode, {"warm": False}, "read")["env"])
check("설정으로 바꾼다", start(claude_code.ClaudeCode, {"compact_window": 300000}, "full")["env"].get(KEY) == "300000")
check("0 이면 Claude Code 에 맡긴다", KEY not in start(claude_code.ClaudeCode, {"compact_window": 0}, "full")["env"])
check("받을 수 있는 가장 작은 값 아래로는 가지 않는다", claude_code.compact_env({"compact_window": 5}, {}) == {KEY: "100000"})
check("사용자가 직접 정한 값은 그대로", claude_code.compact_env({}, {KEY: "500000"}) == {})
check("잘못 적은 설정은 기본값으로", claude_code.compact_env({"compact_window": "많이"}, {}) == {KEY: "200000"})


def limit(cmd):
    return [a for a in cmd if "model_auto_compact_token_limit" in a]


check("Codex 일은 16만에서 간추린다", limit(start(codex.Codex, {}, "full")["cmd"]) == ["model_auto_compact_token_limit=160000"], seen)
check("Codex 대화에는 손대지 않는다", not limit(start(codex.Codex, {}, "read")["cmd"]))
check("Codex 도 설정으로 바꾸고 끈다", limit(start(codex.Codex, {"compact_at": 90000}, "full")["cmd"]) == ["model_auto_compact_token_limit=90000"]
      and not limit(start(codex.Codex, {"compact_at": 0}, "full")["cmd"]))

print("2. 이어 한 일은 이번 몫만")


class Run:
    detached = False

    def __init__(self, evs):
        self.evs = evs

    def events(self):
        return iter(self.evs)

    def kill(self):
        pass


class Summing:
    """대화를 연 때부터 더한 토큰 수를 알려 주는 AI. 처음에는 끝맺는 말이 없어 같은 대화에서 한 번 더 묻게 된다."""
    nudge, type, label, name, conf = True, "fake", "가짜", "sum", {}
    said = [("[단계 1]\n표를 만들었어요.", 1000, 600, 100), ("요약: 표를 만들었어요\n바뀐 것: 없음\n파일: 없음", 2500, 1800, 160)]

    def __init__(self):
        self.asked = []

    def available(self):
        return True

    def models(self):
        return []

    def where(self):
        return None

    def start(self, req):
        text, tin, read, out = self.said[len(self.asked)]
        self.asked.append(req.resume)
        return Run([{"t": "session", "id": "s1"},
                    {"t": "result", "ok": True, "text": text, "fail": None, "stderr": "",
                     "usage": {"input_tokens": tin, "cache_read": read, "output_tokens": out, "duration_ms": 10, "cost": 0, "turns": 1,
                               "sums": ("input_tokens", "output_tokens", "cache_read")}}])


st = store.Store(T + "/data/plop.db")
w = worker.Worker(st, "http://127.0.0.1:1")
w._limit_plan = lambda jid, j, c, p: (c, p)
e = Summing()
w._choose_job = lambda j, free=False: ([(e, "")], [(e, "")], None)
jid = st.add_job(None, "자료로 표 만들어 줘", "표 만들기", "작업실", [{"t": "표 만들기", "s": "w"}], status="queued")
w.active[jid] = {"live": True}
w._run(jid)
rows = [tuple(r) for r in st.q("SELECT kind, input_tokens, cache_read, output_tokens FROM runs WHERE job_id=? ORDER BY id", (jid,))]
check("끝맺는 말이 없으면 같은 대화에서 한 번 더 묻는다", e.asked == [None, "s1"], e.asked)
check("두 번째는 첫 번째에 더해진 만큼만 적는다", rows == [("work", 1000, 600, 100), ("followup", 1500, 1200, 60)], rows)
check("일은 끝난다", (st.job(jid) or {}).get("status") == "done", st.job(jid))

print("모두 통과" if not fails else "실패 %d" % fails)
sys.exit(1 if fails else 0)
