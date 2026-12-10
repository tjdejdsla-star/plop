#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""credit-1210: Claude API(종량제 열쇠) 충전 잔액이 없을 때 '(success)' 로 멈추지 않고 다른 AI 로 넘기는지.
임시 폴더와 가짜 엔진만 쓴다:  python3 tests/credit_1210_test.py"""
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
        print("        ", str(info)[:600])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="credit1210-"))
os.environ["HUB_DATA"] = T + "/data"
os.environ["HUB_CONFIG"] = T + "/data/config.json"
os.environ["HUB_WORK_DIR"] = T + "/Work"
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
open(T + "/data/secrets/k.key", "w").write("sk-ant-test-0000")
json.dump({"parallel": 4, "ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import handoff, limitwatch, store, worker  # noqa: E402
from engines import base as ebase  # noqa: E402
from engines import claude_code  # noqa: E402

# ───────────────────────── 1. 판정
print("1. 잔액 없음 판정")
r = ebase.settle({"ok": False, "text": "Credit balance is too low", "subtype": "success"})
check("is_error + 'Credit balance is too low' → 한도류(billing)", r["fail"] == "limit" and r["subtype"] == "billing" and not r["ok"], r)
r = ebase.settle({"ok": True, "text": "Credit balance is too low"})
check("정상 끝남으로 와도 잔액 안내뿐이면 끝남이 아니다", not r["ok"] and r["subtype"] == "billing", r)
r = ebase.settle({"ok": True, "text": "결제(billing) 화면을 고쳤어요.\n요약: credit balance 문구를 바꿨어요"})
check("잔액을 다룬 정상 한국어 답은 그대로 끝남", r["ok"], r)

# 진짜 ClaudeCode 엔진 + 가짜 claude 실행 파일 (12-07~10 에 실제로 받은 모양 그대로)
fake = T + "/fake_billing.py"
open(fake, "w").write(
    "#!/usr/bin/env python3\nimport json,sys,os\nsys.stdin.read() if not sys.stdin.isatty() else None\n"
    "assert os.environ.get('ANTHROPIC_API_KEY')=='sk-ant-test-0000'\n"
    "print(json.dumps({'type':'system','subtype':'init','session_id':'s-bill','tools':[],'mcp_servers':[],'plugins':[]}))\n"
    "print(json.dumps({'type':'assistant','message':{'content':[{'type':'text','text':'Credit balance is too low'}]}}))\n"
    "print(json.dumps({'type':'result','subtype':'success','is_error':True,'result':'Credit balance is too low','session_id':'s-bill',"
    "'usage':{'input_tokens':0,'output_tokens':0},'total_cost_usd':0,'duration_ms':900,'num_turns':1}))\n")
os.chmod(fake, 0o755)
eng = claude_code.ClaudeCode("claude_api", {"type": "claude_code", "label": "Claude API", "use_api_key": True, "key_file": "k.key", "bin": fake, "warm": False})
check("열쇠 엔진은 쓸 수 있다고 본다(열쇠 파일 있음)", eng.available())
req = ebase.Req("work", "표 만들어 줘", model="opus", cwd=T + "/Work", tools="full", timeout=30, data_dir=T + "/data", here=HERE)
res = [e for e in eng.start(req).events() if e.get("t") == "result"][-1]
check("진짜 엔진 길: 결과가 fail=limit, subtype=billing", res["fail"] == "limit" and res["subtype"] == "billing", res)

# ───────────────────────── 2. worker
print("2. worker: 잔액 없음 → 6시간 쉬고 다른 AI 로 넘김")


class FRun:
    detached = False

    def __init__(self, evs):
        self.evs = evs

    def events(self):
        yield from self.evs

    def kill(self):
        pass


class FEng:
    nudge = False
    type = "claude_code"

    def __init__(self, name, label, script, auth="subscription"):
        self.name, self.label, self.script, self.calls, self.auth = name, label, list(script), [], auth
        self.conf = {}

    def available(self):
        return True

    def models(self):
        return ["opus", "sonnet"]

    def where(self):
        return None

    def start(self, req):
        self.calls.append({"prompt": req.prompt, "resume": req.resume})
        kind = self.script.pop(0)
        evs = [{"t": "session", "id": "%s-s%d" % (self.name, len(self.calls))}]
        if kind == "billing":
            res = ebase.settle({"ok": False, "text": "Credit balance is too low", "subtype": "success", "stderr": ""})
        else:
            res = {"ok": True, "text": "[단계 1]\n끝냈어요.\n요약: 표를 만들었어요\n바뀐 것: 없음\n파일: 없음", "fail": None, "stderr": ""}
        res.update(t="result", usage={"duration_ms": 10, "cost": 0, "turns": 1})
        res.setdefault("fail", None)
        return FRun(evs + [res])


D = T + "/data"
st = store.Store(D + "/hub.db")
w = worker.Worker(st, "http://127.0.0.1:1")
w._limit_plan = lambda jid, j, c, p: (c, p)


def run(jid, cands):
    w._choose_job = lambda j, free=False: (cands, cands, None)
    with w.lock:
        w.active[jid] = {"live": True}
    try:
        w._run(jid)
    finally:
        with w.lock:
            w.active.pop(jid, None)
    return st.job(jid)


A = FEng("claude_api", "Claude API", ["billing"], auth="key")
B = FEng("claude", "Claude", ["done"])
j1 = st.add_job(None, "우리 학교 급식 알려 줘", "급식 알려 주기", "작업실", [{"t": "일 하기", "s": "w"}], status="queued")
t0 = time.time()
jj = run(j1, [(A, "opus"), (B, "opus")])
check("Claude API 잔액 없음 → 구독 Claude 가 이어서 끝냄", jj["status"] == "done" and B.calls, jj)
check("Claude API 는 6시간 가까이 쉰다(다시 하기에도 안 뽑힘)", w.cool.get("claude_api", 0) - t0 > 5.9 * 3600, w.cool)
check("쉬는 시각을 저장해 다시 켠 뒤에도 기억", (st.get("engine_cool") or {}).get("claude_api", 0) > t0 + 5 * 3600, st.get("engine_cool"))
notes = [n["t"] for n in jj["notes"]]
check("일 기록: '충전 잔액이 없어요. 다음 AI 로 넘겨서'", any("Claude API: 충전 잔액이 없어요. 다음 AI 로" in n for n in notes), notes)
check("일 기록: '충전 잔액이 없어 Claude가 넘김 파일을 받아'", any("충전 잔액이 없어 Claude가 넘김 파일을" in n for n in notes), notes)
body = open(D + "/handoff/%d.md" % j1).read()
check("넘김 파일 까닭이 겹말 없이 '충전 잔액이 없었어요'", "끊긴 까닭: 충전 잔액이 없었어요" in body and "멈춰 멈췄어요" not in body, body[:800])
check("다음 AI 는 새 세션 + 넘김 글", B.calls[0]["resume"] is None and B.calls[0]["prompt"].startswith("[넘겨받은 일]"), B.calls)
check("잔액 없음은 그 AI 실패 기록(배우기)에 남기지 않는다",
      not st.q("SELECT 1 FROM marks WHERE job_id=? AND engine='claude_api' AND what='failed'", (j1,)), st.q("SELECT * FROM marks WHERE job_id=?", (j1,)))

A2 = FEng("claude_api", "Claude API", ["billing"], auth="key")
j2 = st.add_job(None, "혼자 하는 일", "혼자 하는 일", "작업실", [{"t": "일 하기", "s": "w"}], status="queued")
jj = run(j2, [(A2, "opus")])
check("넘길 AI 가 없으면 실패가 아니라 줄에 서서 기다림", jj["status"] == "queued" and "(success)" not in str(jj.get("error")), jj)
check("기다림 기록이 '충전 잔액이 없어 멈췄어요'", any("충전 잔액이 없어 멈췄어요" in n["t"] for n in jj["notes"]), jj["notes"])
w.paused_until = 0

# ───────────────────────── 3. 화면 글
print("3. 화면 글")
check("'(success)' 같은 내부 말은 숨김", worker._fail_tail({"subtype": "success", "text": ""}, True) == "")
check("짧은 오류 글이 있으면 그 첫 줄", worker._fail_tail({"subtype": "success", "text": "Something broke\nmore"}, True) == " (Something broke)")
check("조사: Claude API Opus가 / Sonnet이 / Gemini가", handoff._ga("Claude API Opus") == "Claude API Opus가" and handoff._ga("Sonnet") == "Sonnet이"
      and handoff._ga("Gemini") == "Gemini가" and handoff._ga("클로드") == "클로드가")
check("같은 AI 가 다시 맡을 때 'A 멈춰 A가' 대신 한 줄", handoff.say("other", "Claude API Opus", "Claude API Opus") == "Claude API Opus가 넘김 파일을 보고 새로 이어서 해요.",
      handoff.say("other", "Claude API Opus", "Claude API Opus"))
st.set("limit_week", {"pct": 100, "seen": True, "reset": time.time() + 86400})
check("종량제 열쇠 엔진엔 구독 이번 주 한도 주의를 붙이지 않는다", limitwatch.short(st, {"kind": None}, FEng("claude_api", "Claude API", [], auth="key")) == "")
check("구독 Claude 엔 그대로 붙인다", "이번 주" in limitwatch.short(st, {"kind": None}, FEng("claude", "Claude", [])))

print("\n모두 통과 %d" % ok_n)
