# -*- coding: utf-8 -*-
"""작성칸에서 고른 AI·모델·노력이 맡긴 일과 대화에 그대로 쓰이나. 서버는 사본, AI 는 가짜로.  python3 tests/pick_ai_1224_test.py"""
import json, os, sys, tempfile, threading, urllib.error, urllib.request

PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop-pick-"))
os.makedirs(tmp + "/data")
os.makedirs(tmp + "/Work/_AI작업실")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_SCHED_TICK="99999",
                  PLOP_MODELS_REFRESH="0", PLOP_CLAUDE=PLOP + "/tests/fake_claude.py", PLOP_AGY=PLOP + "/tests/fake_agy.py", PYTHONDONTWRITEBYTECODE="1")
json.dump({"route": {"missions": "off", "council": "off"}}, open(tmp + "/data/config.json", "w"))
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import config, server, store, worker  # noqa: E402

bad = 0


def check(name, ok, got=None):
    global bad
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok or got is None else "   → %r" % (got,)), flush=True)
    bad += 0 if ok else 1


check("글에서 셋을 읽음", config._ref("claude:opus@high") == {"engine": "claude", "model": "opus", "effort": "high"})
check("노력만 골라도", config._ref("claude@low") == {"engine": "claude", "model": "", "effort": "low"})
check("고르지 않으면 전과 같음", config._ref("claude:opus") == {"engine": "claude", "model": "opus"})

st = store.Store(tmp + "/data/plop.db")
st.set("paused", True)
W = worker.Worker(st, "http://127.0.0.1:0")
server.STORE, server.WORKER = st, W
srv = server.Server(("127.0.0.1", 0), server.H)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def send(**body):
    r = urllib.request.Request("http://127.0.0.1:%d/capture" % srv.server_address[1], data=json.dumps(dict(body, src="hub")).encode(), headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=20) as f:
            return f.status, json.load(f)
    except urllib.error.HTTPError as e:
        return e.code, json.load(e)


got = []
W.capture = lambda text, src, mode="auto", want=None, att="", **kw: got.append(want) or {"parts": []}
wants = lambda **k: (send(text="표를 정리해 줘", **k)[0], got[-1])
check("AI 만", wants(engine="claude") == (200, "claude"), got[-1:])
check("AI·모델·노력", wants(engine="claude", model="opus", effort="high") == (200, "claude:opus@high"), got[-1:])
check("AI 는 알아서, 노력만", wants(effort="high") == (200, "@high"), got[-1:])
check("없어진 AI 여도 고른 노력은 남음", wants(engine="nope", effort="low") == (200, "@low"), got[-1:])
check("글에서 AI 를 짚어도 고른 노력 그대로", (W.with_named("@high", "표를 정리해 줘"), W.with_named("claude@low", "제미나이로 해 줘"), W.with_named(None, "표를 정리해 줘")) == ("@high", "claude@low", None))
W.named, real_named = lambda text: "gemini", W.named
check("짚어 말한 AI 에 고른 노력", W.with_named("@high", "제미나이로 해 줘") == "gemini@high")
W.named = real_named
check("고르지 않으면 알아서", wants() == (200, None) and wants(model="opus") == (200, None), got[-2:])
check("없어진 AI 를 고른 옛 화면은 알아서", wants(engine="nope", model="x") == (200, None), got[-1:])
n = len(got)
c, d = send(text="표를 정리해 줘", effort="아주")
check("AI 없이 없는 노력도 400", c == 400 and len(got) == n, (c, d))
for name, k in (("없는 노력", {"effort": "아주"}), ("없는 모델", {"model": "gpt-9"})):
    c, d = send(text="표를 정리해 줘", engine="claude", **k)
    check(name + "은 400, 보내지 않음", c == 400 and "다시 골라" in d.get("error", "") and len(got) == n, (c, d))
g = W.want_of({"engine": "gemini", "model": "gemini-4-neon", "effort": "high"})
check("Gemini 는 노력이 모델 이름에도", g == "gemini:gemini-4-neon-high@high", g)
srv.shutdown()
del W.capture

# 맡긴 일: 고른 것이 일에 적히고 그대로 고른다
e = st.add_entry("표를 정리해 줘", "test")
j = st.job(st.add_job(e, "표 정리", "표 정리", "작업실", [], status="queued", need="write", lvl="easy", want="claude:opus@max"))
check("일에는 AI·모델과 노력이 따로", (j["want"], j["effort"]) == ("claude:opus", "max"), (j["want"], j["effort"]))
eng, m = W._choose_job(j)[0][0]
check("그 모델과 노력으로", (eng.name, m, W._job_effort(j, eng, m)) == ("claude", "opus", "max"), (eng.name, m))
o = st.job(st.add_job(e, "표 정리", "표 정리", "작업실", [], status="queued", want="@max"))
check("노력만 고른 일", (o["want"], o["effort"]) == (None, "max"), (o["want"], o["effort"]))
eng, m = W._choose_job(o)[0][0]
check("맡을 AI 는 알아서, 노력은 고른 대로", W._job_effort(o, eng, m) == "max", (eng.name, m, W._job_effort(o, eng, m)))
have = ["gemini-4-neon-low", "gemini-4-neon-high"]
import route, types, model_harness  # noqa: E402
inv, model_harness.inventory = model_harness.inventory, lambda eng: have
fit = lambda e: route.apply_effort_model(types.SimpleNamespace(type="agy"), "gemini-4-neon-low", e)
check("그 모델에 없는 노력은 바로 아래 것", (fit("max"), fit("medium"), fit("low")) == ("gemini-4-neon-high", "gemini-4-neon-low", "gemini-4-neon-low"), (fit("max"), fit("medium")))
model_harness.inventory = inv
k = st.job(st.add_job(e, "표 정리", "표 정리", "작업실", [], status="queued"))
check("고르지 않은 일은 비어 있음", k["want"] is None and k["effort"] is None, (k["want"], k["effort"]))

# 대화: 고른 AI 의 주문서에만 그 노력이 간다
seen = []
real = W._talk_req
W._talk_req = lambda *a, **kw: seen.append((a[0].name, a[1], kw.get("effort"))) or real(*a, **kw)
r = st.add_talk("hub", "", False) if hasattr(st, "add_talk") else None
if r:
    W._talk(r, "안녕하세요", "hub", True, "claude:opus@low")
    check("대화도 고른 모델과 노력으로", seen and seen[0] == ("claude", "opus", "low"), seen)
    seen.clear()
    W._talk(st.add_talk("hub", "", False), "안녕하세요", "hub", True, "@low")
    check("대화도 노력만", seen and seen[0][2] == "low", seen)

import modelchoice  # noqa: E402
names = lambda *n: [i["name"] for i in modelchoice.ladder([{"id": x, "name": x, "efforts": []} for x in n])]
check("밀어서 고르는 차례: 가벼운 것부터, 계열마다 새 것 하나", names("GPT-6.3-Astra", "GPT-6.2-Astra", "GPT-6.2-Sol", "GPT-6.1 Terra", "GPT-6-Luna", "GPT-5.6-Luna") == ["Luna 6", "Terra 6.1", "Sol 6.2", "Astra 6.3"],
      names("GPT-6.3-Astra", "GPT-6.2-Astra", "GPT-6.2-Sol", "GPT-6.1 Terra", "GPT-6-Luna", "GPT-5.6-Luna"))
check("Claude 는", names("Fable", "Opus", "Sonnet", "Haiku") == ["Haiku", "Sonnet", "Opus", "Fable"] and names("Gemma") == [])
import route  # noqa: E402
check("완주는 센 모델에만", [m for m in ("fable", "claude-opus-5-6", "sonnet", "haiku", "gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.1-terra", "gpt-6-luna", "gemini-4-neon", "gemini-4-carbon", "gemma", "") if route.finishes(m)]
      == ["fable", "claude-opus-5-6", "gpt-6.3-astra", "gpt-6.2-sol", "gemini-4-neon"])
check("밀어서 고르는 자리에도 붙는다", modelchoice.ladder([{"id": "a", "name": "Opus", "efforts": [], "finish": True}, {"id": "b", "name": "Haiku", "efforts": []}]) == [{"id": "b", "efforts": [], "name": "Haiku"}, {"id": "a", "efforts": [], "finish": True, "name": "Opus"}])
# 이름 뒤의 판 번호: 별칭은 Claude Code 가 알려 주는 지금 판, 나머지는 모델 이름에서
import detect, json, tempfile  # noqa: E402
fake = os.path.join(tempfile.mkdtemp(), "claude")
rows = [{"value": "default", "resolvedModel": "claude-opus-5-6"}, {"value": "opus", "resolvedModel": "claude-opus-5-6"}, {"value": "haiku", "resolvedModel": "claude-haiku-5-5-20261001"},
        {"value": "fable", "resolvedModel": "claude-fable-6"}, {"value": "claude-opus-5-5", "resolvedModel": "claude-opus-5-5"}]
with open(fake, "w") as f:
    f.write("#!/bin/sh\ncat >/dev/null\necho '{\"type\":\"system\"}'\necho '%s'\n" % json.dumps({"type": "control_response", "response": {"response": {"models": rows}}}))
os.chmod(fake, 0o755)
check("모르면 이름만", route.model_label("opus") == "Opus", route.model_label("opus"))
check("별칭마다 지금 판", detect.claude_versions(fake) == {"opus": "5.6", "haiku": "5.5", "fable": "6"}, detect._claude)
got = [i["name"] for i in modelchoice.ladder(modelchoice.choices("claude_code", ["fable", "opus", "sonnet", "haiku"]))]
check("밀어서 고르는 자리에 번호", got == ["Haiku 5.5", "Sonnet", "Opus 5.6", "Fable 6"], got)
got = [i["name"] for i in modelchoice.ladder(modelchoice.choices("agy", ["gemini-4-neon-high", "gemini-helium-high", "gemini-4-hydrogen-low"]))]
check("Gemini 도", got == ["Hydrogen 4", "Helium", "Neon 4"], got)
got = [route.model_label(m) for m in ("claude-opus-5-5-low", "claude-sonnet-5-20250929", "opus", "gemini-4-neon-high", "google/gemma-4-12b", "gpt-6.3-astra")]
check("맡은 일에도", got == ["Opus 5.5", "Sonnet 5", "Opus 5.6", "Neon 4", "Gemma", ""], got)
print("모두 통과" if not bad else "실패 %d" % bad)
os._exit(1 if bad else 0)
