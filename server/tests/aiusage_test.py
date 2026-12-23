#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-337 AI별 사용량과 요금제. 임시 폴더에만 쓴다 (가짜 프로그램):  PLOP_RAM_GATE=0 python3 tests/aiusage_test.py"""
import json, os, sys, tempfile, time

T = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(T))
tmp = tempfile.mkdtemp(prefix="plop337-")
os.makedirs(tmp + "/data")


def prog(name, body):
    p = os.path.join(tmp, name)
    with open(p, "w") as f:
        f.write("#!/usr/bin/env python3\nimport json, sys\na = sys.argv[1:]\n" + body)
    os.chmod(p, 0o755)
    return p


now = time.time()


def iso(t):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))


AGY = {"command": {"data": {"groups": [
    {"name": "Gemini Models", "buckets": [{"id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.5575, "reset_time": iso(now + 5 * 86400)},
                                          {"id": "gemini-5h", "window": "5h", "remaining_fraction": 0.907, "reset_time": iso(now + 7200)}]},
    {"name": "Claude and GPT models", "buckets": [{"id": "3p-weekly", "window": "weekly", "remaining_fraction": 1, "reset_time": "1970-01-01T00:00:00Z"},
                                                  {"id": "3p-5h", "window": "5h", "reset_time": "bad"}]}]}}}
CODEX = {"rateLimits": {"planType": "plus", "primary": {"usedPercent": 25, "windowDurationMins": 300, "resetsAt": int(now + 3600)},
                        "secondary": {"usedPercent": 60, "windowDurationMins": 10080, "resetsAt": int(now + 86400)}}}
os.environ.update(
    PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp, PLOP_RAM_GATE="0",
    PLOP_CLAUDE=prog("claude", "assert a == ['auth', 'status']\nprint(json.dumps({'planTier': 'max_20x', 'email': 'x@y.z'}))\n"),
    PLOP_AGY=prog("agy", "assert a == ['usage', '--json']\nprint(%r)\n" % json.dumps(AGY)),
    PLOP_CODEX=prog("codex", "assert a == ['app-server']\nready = 0\nfor l in sys.stdin:\n  m = json.loads(l)\n"
                            "  if m['method'] == 'initialize': print(json.dumps({'id': m['id'], 'result': {}}), flush=True)\n"
                            "  if m['method'] == 'initialized': ready = 1; print(json.dumps({'method': 'account/updated', 'params': {}}), flush=True)\n"
                            "  if m['method'] == 'account/rateLimits/read': assert ready; print(json.dumps({'id': m['id'], 'result': %r}), flush=True)\n" % CODEX))

import aiusage, engines, store as S, usage  # noqa: E402

engines.BUILTIN["paid"] = {"type": "openai", "base_url": "https://example.invalid/v1", "label": "유료"}   # 설정 파일 없이 종량제 AI 하나
n = 0


def ok(cond, what=""):
    global n
    assert cond, what
    n += 1


st = S.Store(tmp + "/data/plop.db", owner=True)


def plans():
    return {p["ai"]: p for p in usage.build(st)["plans"]}


# 알아보기 전: 지어내지 않는다
p = plans()
ok(p["claude"]["state"] == p["gemini"]["state"] == p["codex"]["state"] == "wait" and not p["gemini"]["windows"], p)
ok("local" not in p and "paid" not in p, "쓰지 않은 종량제·내 Mac 은 보이지 않는다")

# 알아본 뒤: 요금제 이름과 창
aiusage.refresh(st)
p = plans()
ok([(w["name"], w["pct"]) for w in p["gemini"]["windows"]] == [("5시간", 9), ("이번 주", 44)], p["gemini"])
ok(p["gemini"]["plan"] == "구독" and p["gemini"]["windows"][0]["reset"], "agy 는 요금제 이름을 알려 주지 않는다")
ok(p["codex"]["plan"] == "Plus" and [(w["name"], w["pct"]) for w in p["codex"]["windows"]] == [("5시간", 25), ("이번 주", 60)], p["codex"])
ok(p["claude"].get("account") == "x@y.z" and p["claude"]["plan"] == "x", "어느 계정인지 보인다(계정 이름이 요금제 칸에)")  # polish-1210 plopfix-449 뒤로 계정을 보임

# Claude: 한도 안내가 오면 창, 모델별 주간 한도가 있는 요금제면 그것도
usage.note_rate_limit(st, {"rate_limit_info": {"unifiedWindows": {
    "five_hour": {"utilization": 0.38, "resetsAt": now + 3600}, "seven_day": {"utilization": 0.71, "resetsAt": now + 86400},
    "seven_day_opus": {"utilization": 0.12, "resetsAt": now + 86400}, "other": {"utilization": 0.5}}}})
p = plans()
ok([(w["name"], w.get("group"), w["pct"]) for w in p["claude"]["windows"]] == [("5시간", None, 38), ("이번 주", None, 71), ("이번 주", "Opus", 12)], p["claude"])
ok(p["claude"]["state"] == "ok" and usage.build(st)["five"] == 38)

# 딸린 모델 묶음은 쓴 적이 있을 때만
AGY["command"]["data"]["groups"][1]["buckets"][0].update(remaining_fraction=0.8, reset_time=iso(now + 99999))
w = [x for x in aiusage.parse_agy(AGY) if x.get("group")]
ok(len(w) == 1 and w[0]["pct"] == 20 and w[0]["group"] == "Claude·GPT", w)

# 새로 시작한 창의 옛값은 버리고, 프로그램이 답하지 않으면 옛값을 두되 오래되면 어림
kv = st.get(aiusage.KV)
kv["gemini"]["windows"][0]["reset"] = now - 5
kv["gemini"]["at"] = now - 7200
st.set(aiusage.KV, kv)
prog("agy", "sys.exit(1)\n")
prog("codex", "for l in sys.stdin: print(json.dumps({'id': 0, 'error': {'message': 'login'}}), flush=True)\n")
aiusage.refresh(st)
p = plans()
ok([x["name"] for x in p["gemini"]["windows"]] == ["이번 주"] and p["gemini"]["est"], p["gemini"])
ok(p["codex"]["plan"] == "Plus", "로그인이 풀려도 옛값은 남는다")

# 종량제는 이번 달 금액, 내 Mac 은 이번 주 토큰
for e, cost in (("paid", 1.234), ("local", 0)):
    st.x("INSERT INTO runs(job_id,kind,started,finished,input_tokens,output_tokens,cost,ok,engine) VALUES(NULL,'talk',?,?,1000,500,?,1,?)", (now, now, cost, e))
p = plans()
ok(p["paid"]["kind"] == "key" and p["paid"]["plan"] == "쓴 만큼 내기" and p["paid"]["tokens"] == 1500 and p["paid"]["cost"] == 1.23 and not p["paid"]["windows"], p["paid"])
ok(p["local"]["kind"] == "local" and p["local"]["tokens"] == 1500 and "cost" not in p["local"], p["local"])

# 이 Mac 에 없으면 off
engines.get("codex").conf["bin"] = tmp + "/none"
ok(plans()["codex"]["state"] == "off")

print("ok %d" % n)
