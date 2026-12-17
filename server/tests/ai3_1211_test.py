#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""ai3-1211: AI 더 붙이기·Claude 계정 여러 개·맡기기 묶음·보내기 전 막힘. 진짜 AI 는 부르지 않는다.
python3 tests/ai3_1211_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = bad_n = 0


def check(name, cond, info=None):
    global ok_n, bad_n
    if cond:
        ok_n += 1
    else:
        bad_n += 1
        print("실패:", name, str(info)[:600])


T = os.path.realpath(tempfile.mkdtemp(prefix="ai3-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work")
json.dump({"ram_gate": False, "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude", "gemini"]},
           "codex": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import aimore, aiaccounts, presets, detect, store  # noqa: E402

# ---- 가짜 ACP 도구(initialize 에만 답함)
fake = os.path.join(T, "bin", "opencode")
os.makedirs(os.path.dirname(fake))
open(fake, "w").write("#!%s\nimport sys, json\nfor l in sys.stdin:\n    m = json.loads(l)\n    print(json.dumps({'jsonrpc':'2.0','id':m['id'],'result':{'protocolVersion':1,'agentInfo':{'name':'opencode','title':'OpenCode'}}}), flush=True)\n" % sys.executable)
os.chmod(fake, 0o755)
mute = os.path.join(T, "bin", "goose")
open(mute, "w").write("#!/bin/sh\nsleep 30\n")
os.chmod(mute, 0o755)
ok, who = aimore.probe([fake, "acp"], timeout=10)
check("probe 답", ok and who == "OpenCode", (ok, who))
ok, why = aimore.probe([mute, "acp"], timeout=2)
check("probe 답 없음", not ok and "답이 없었어요" in why, why)

finds = {"opencode": fake, "goose": mute, "aider": "/x/aider"}
r = aimore.scan(find=lambda c: finds.get(c["id"]))
st = {i["id"]: i["state"] for i in r["items"]}
check("256 깔린 것만", set(st) == {"opencode", "goose", "aider"}, st)
check("257 ACP 는 붙일 수 있음", st["opencode"] == "can" and st["goose"] == "can")
check("258 Aider 는 보이기만", st["aider"] == "found")
check("bin 은 안 보임", all("_bin" not in i for i in r["items"]))
out = aimore.attach("opencode")
check("254 붙이기", out["ok"] and "붙였어요" in out["say"], out)
e = config.get()["engines"]["opencode"]
check("254 엔진 설정", e["type"] == "acp" and e["cmd"] == [fake, "acp"], e)
check("254 맡을 일 맨 뒤", config.get()["roles"]["work"][-1] in ("opencode", {"engine": "opencode", "model": ""}) or
      str(config.get()["roles"]["work"][-1]).startswith("opencode"), config.get()["roles"]["work"])
import engines  # noqa: E402
check("254 엔진 꺼내짐", engines.get("opencode") is not None and engines.get("opencode").type == "acp")
aimore.scan(find=lambda c: finds.get(c["id"]))
try:
    aimore.attach("goose")
    check("254 시험 실패면 400", False)
except ValueError as ex:
    check("254 시험 실패면 400", "로그인" in str(ex), str(ex))
try:
    aimore.attach("aider")
    check("ACP 아닌 것 못 붙임", False)
except ValueError:
    check("ACP 아닌 것 못 붙임", True)
aimore.scan(find=lambda c: finds.get(c["id"]))
check("붙은 상태", {i["id"]: i["state"] for i in aimore.listing()["items"]}["opencode"] == "attached")
aimore.detach("opencode")
check("떼기", not any(str(x).startswith("opencode") for x in config.get()["roles"]["work"]) and config.get()["engines"]["opencode"].get("off"))

# ---- 251
detect._last["tools"] = []
check("251 찾기 전 막지 않음", aimore.compose_block() is None)
detect._last["tools"] = [{"id": "claude", "name": "Claude", "state": "login"}, {"id": "gemini", "name": "Gemini", "state": "install"}]
b = aimore.compose_block()
check("251 막힘", b and b["action"]["do"] == "login" and "Claude" in b["say"], b)
detect._last["tools"][1]["state"] = "ready"
check("251 하나라도 되면 없음", aimore.compose_block() is None)

# ---- 계정 여러 개 (가짜 claude, 가짜 Popen)
cl = os.path.join(T, "bin", "claude")
open(cl, "w").write("#!/bin/sh\nif [ \"$1\" = auth ] && [ \"$2\" = status ]; then if [ -n \"$CLAUDE_CONFIG_DIR\" ]; then echo '{\"loggedIn\": false}'; else echo '{\"loggedIn\": true}'; fi; fi\n")
os.chmod(cl, 0o755)
os.environ["HUB_CLAUDE"] = cl
launched = []


class P:
    def __init__(self, cmd, **kw):
        launched.append((cmd, kw.get("env", {}).get("CLAUDE_CONFIG_DIR")))

    def wait(self, timeout=None):
        return 0


out = aiaccounts.add("일 계정", popen=P)
check("270 더하기", out["ok"] and out["name"] == "claude-2" and "다음 계정" in out["say"], out)
check("270 로그인 창(격리 폴더)", launched and launched[-1][0][1:] == ["auth", "login", "--claudeai"] and
      launched[-1][1].endswith("profiles/claude-2"), launched)
roles = config.get()["roles"]
refs = lambda r: [config._ref(x)["engine"] + (":" + config._ref(x)["model"] if config._ref(x)["model"] else "") for x in roles[r]]
check("401 줄마다 Claude 뒤", refs("work")[:2] == ["claude", "claude-2"] and refs("plan") == ["claude:sonnet", "claude-2:sonnet"], (refs("work"), refs("plan")))
lst = aiaccounts.listing(fresh=True)
check("807 목록", [(i["name"], i["state"]) for i in lst["items"]] == [("claude", "ready"), ("claude-2", "login")], lst)
aiaccounts.order(["claude-2", "claude"])
roles = config.get()["roles"]
check("401 차례 바꾸기", refs("work")[:2] == ["claude-2", "claude"] and refs("plan") == ["claude-2:sonnet", "claude:sonnet"], refs("work"))
try:
    aiaccounts.order(["claude"])
    check("차례는 모두", False)
except ValueError:
    check("차례는 모두", True)
try:
    aiaccounts.remove("claude")
    check("기본 계정은 못 뺌", False)
except KeyError:
    check("기본 계정은 못 뺌", True)
aiaccounts.remove("claude-2")
roles = config.get()["roles"]
check("빼기", "claude-2" not in " ".join(refs("work") + refs("plan")) and config.get()["engines"]["claude-2"]["off"])
out = aiaccounts.add(popen=P)
check("다시 더하면 새 이름", out["name"] == "claude-3", out)

# ---- 263 맡기기 묶음
st = store.Store(T + "/data/hub.db")
jid = st.add_job(None, "시안", "시안", "plop", [], status="done")
st.update_job(jid, engine="claude", model="opus", effort="high", quiet=True)
r = presets.save(st, {"name": "  꼼꼼히  ", "job": jid})
check("263 끝난 일에서 저장", r["item"]["name"] == "꼼꼼히" and r["item"]["model"] == "opus" and r["item"]["effort"] == "high", r)
presets.save(st, {"name": "빠르게", "engine": "gemini"})
check("263 목록 최근 먼저", [x["name"] for x in presets.items(st)] == ["빠르게", "꼼꼼히"])
try:
    presets.save(st, {"name": "x", "engine": "nope"})
    check("모르는 AI", False)
except ValueError:
    check("모르는 AI", True)
d = presets.apply({"text": "a"}, presets.get(st, "꼼꼼히"))
check("263 capture 에 채움", d["engine"] == "claude")
check("263 보낸 값이 앞섬", presets.apply({"engine": "gemini"}, presets.get(st, "꼼꼼히"))["engine"] == "gemini")
calls = []


class W:
    def configure_job(self, jid, **kw):
        calls.append((jid, kw))
        return True, 200, {}


o = {"parts": [{"id": 5}, {"id": 6}]}
presets.after(W(), o, presets.get(st, "꼼꼼히"))
check("263 일마다 모델·노력", [c[0] for c in calls] == [5, 6] and calls[0][1]["model"] == "opus" and o["preset"] == "꼼꼼히", calls)
presets.delete(st, "빠르게")
check("263 지우기", [x["name"] for x in presets.items(st)] == ["꼼꼼히"])
print("통과 %d, 실패 %d" % (ok_n, bad_n))
sys.stdout.flush()
sys.exit(1 if bad_n else 0)
