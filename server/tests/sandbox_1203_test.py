# -*- coding: utf-8 -*-
"""sandbox-1203 고치기 일 샌드박스: 쓰기 자리, 설정 합치기, 밖에서 다시 돌리기 거르기, approve 의 거절, worker 의 고르기.
실제 Claude 는 부르지 않는다. 실행: cd hub && python3 tests/sandbox_1203_test.py"""
import json, os, sys, tempfile, types

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ.setdefault("HUB_DATA", tempfile.mkdtemp(prefix="sbxt-"))
import jobsbox as J

ok = bad = 0


def check(name, cond):
    global ok, bad
    if cond:
        ok += 1
    else:
        bad += 1
        print("FAIL", name)


T = tempfile.mkdtemp(prefix="sbx-")
WORK = os.path.join(T, "Work")
LIVE = os.path.join(WORK, "_AI작업실", "projects", "hub")
WS = os.path.join(WORK, "_AI작업실", "projects", "plop-고치기사본", "9", "hub")
for d in (LIVE, WS, os.path.join(WORK, "_AI작업실", "projects", "hub-ios"), os.path.join(WORK, ".claude")):
    os.makedirs(d, exist_ok=True)
with open(os.path.join(WORK, ".claude", "settings.json"), "w") as f:
    json.dump({"permissions": {"allow": ["WebSearch"], "deny": ["Bash(rm:*)"]}}, f)

R = J.write_roots(WS, 9, WORK, "_AI작업실/drafts", "_정리대기", LIVE, app=False, c={})
RA = J.write_roots(WS, 9, WORK, "_AI작업실/drafts", "_정리대기", LIVE, app=True, c={})
real = os.path.realpath
check("사본이 첫 자리", R[0] == real(WS))
check("사진 자리 두 꼴", any(r.endswith("플롭-9") for r in R) and any(r.endswith("플롭-9-*") for r in R))
check("원본은 없음", not any(real(LIVE) == r or r.startswith(real(LIVE) + "/") for r in R))
check("앱 아닌 일은 hub-ios 없음", not any(r.endswith("hub-ios") for r in R))
check("앱 일은 hub-ios·Developer", any(r.endswith("hub-ios") for r in RA) and any(r.endswith("Library/Developer") for r in RA))
check("설정 write 더하기", "/x/y" in J.write_roots(WS, 9, WORK, "d", "t", LIVE, c={"write": ["/x/y"]}))

s = J.settings(R, LIVE, WORK, c={})
sb = s["sandbox"]
check("켜짐", sb["enabled"] is True and sb["autoAllowBashIfSandboxed"] is False and sb["allowUnsandboxedCommands"] is True)
check("쓰기 자리 그대로", sb["filesystem"]["allowWrite"] == R)
check("인증서 묶음 읽기", "/private/etc/ssl/cert.pem" in sb["filesystem"]["allowRead"])
check("인터넷 열림", sb["network"]["allowedDomains"] == ["*"] and sb["network"]["allowLocalBinding"] is True)
check("Work 규칙 옮겨 실음", "WebSearch" in s["permissions"]["allow"] and "Bash(rm:*)" in s["permissions"]["deny"])
check("원본 Edit 막기", ("Edit(/%s/**)" % real(LIVE)) in s["permissions"]["deny"] and s["permissions"]["deny"][-1].startswith("Write(//"))
check("xcrun 단독은 밖에서", "xcrun *" in sb["excludedCommands"])

m = json.loads(J.merge('{"enabledPlugins":{"a@b":true},"permissions":{"deny":["X"]}}', s))
check("합치기: 플러그인 남음", m["enabledPlugins"] == {"a@b": True})
check("합치기: deny 더함", m["permissions"]["deny"][0] == "X" and "Bash(rm:*)" in m["permissions"]["deny"])
check("합치기: None", json.loads(J.merge(None, s))["sandbox"]["enabled"] is True)
check("합치기: 깨진 글", json.loads(J.merge("{oops", s))["sandbox"]["enabled"] is True)

D = os.path.join(WORK, "_AI작업실", "drafts")
cases = [
    ("xcodebuild -scheme X build 2>&1 | tail -20", True),
    ("timeout 120 xcodebuild test 2>&1 | grep -E 'FAIL|PASS' | head", True),
    ("S=ABC; xcrun simctl io $S screenshot %s/플롭-9-후/a.png" % D, True),
    ("cd %s && node %s/tools/appshot.mjs %s/플롭-9 후 '홈 화면' web x.html 2>&1 | tail -3" % (WS, HERE, D), True),
    # 12-17 점검: 사본 안 tools/ 는 AI 가 고칠 수 있어 밖에서 돌리지 않는다. 지시문처럼 plop 의 절대 경로만
    ("node %s/tools/x.mjs" % WS, False),
    ("NODE_OPTIONS=--require=/tmp/a.js node %s/tools/appshot.mjs a" % HERE, False),
    ("PATH=/tmp:$PATH; node %s/tools/appshot.mjs a" % HERE, False),
    ("xcodebuild build > build.log 2>&1", True),
    ("xcrun simctl boot X 2>/dev/null", True),
    ("xcodebuild build > /tmp/b.log 2>&1", False),
    ("node tools/appshot.mjs a > %s/플롭-90/log.txt" % D, False),
    ("echo hi >> ~/Work/x.txt", False),
    ("echo x > \"$HOME/Work/z.txt\"; xcrun simctl list", False),
    ("node -e \"require('fs').rmSync('/x')\"", False),
    ("xcrun simctl list; rm -rf ~/x", False),
    ("cat x | git push", False),
    ("cat a | grep b", False),
    ("python3 -c 'open(\"/x\",\"w\")'", False),
    ("xcrun simctl list $(whoami)", False),
    ("xcrun simctl list | awk '{print > \"/x\"}'", False),
    ("xcrun simctl list | sh", False),
    ("open -a Simulator", True),
]
for c, want in cases:
    got = J.escape_ok(c, R, cwd=WS, c={})
    check("escape %r → %s (%s)" % (c[:60], want, got[1]), bool(got[0]) == want)
check("설정 out_ok 더하기", J.escape_ok("mytool run", R, cwd=WS, c={"out_ok": ["mytool"]})[0])
check("거절 말에 사본", WS.replace(os.path.expanduser("~"), "~") in J.refuse_text("x", R) or real(WS) in J.refuse_text("x", R))

check("앱 일 알아봄", J.is_app({"title": "아이폰 서랍 단추 고치기"}) and not J.is_app({"title": "plop 서버 알림 글 고치기"}))
check("켜기 기본", J.on("fix", c={}) and not J.on("fix", c={"off": True}) and not J.on("work", c={}))
os.environ["HUB_JOB_SANDBOX"] = "0"
check("환경 변수로 끔", not J.on("fix", c={}))
del os.environ["HUB_JOB_SANDBOX"]
p = J.plan({"title": "plop 웹 고치기"}, WS, 9, WORK, "_AI작업실/drafts", "_정리대기", LIVE, c={})
check("plan 꼴", p["cwd"] == os.path.dirname(WS) and p["ws"] == WS and p["settings"]["sandbox"]["filesystem"]["denyWrite"][0].endswith("/9/base") and p["roots"] == R and "샌드박스" in p["note"] and p["settings"]["sandbox"]["enabled"])

# approve.py 의 거르기
import importlib
os.environ["HUB_SBX"] = json.dumps({"roots": R, "cwd": WS, "log": os.path.join(T, "sbx.log")})
import approve
importlib.reload(approve)
check("approve: 보통 Bash 는 그냥", approve._sbx_check("Bash", {"command": "echo x > /etc/x"}) is None)
check("approve: Edit 는 그냥", approve._sbx_check("Edit", {"file_path": "/x", "dangerouslyDisableSandbox": True}) is None)
check("approve: 밖 쓰기 거절", "거절" in (approve._sbx_check("Bash", {"command": "echo x > ~/Work/a", "dangerouslyDisableSandbox": True}) or ""))
check("approve: simctl 통과", approve._sbx_check("Bash", {"command": "xcrun simctl list | head", "dangerouslyDisableSandbox": True}) is None)
log = open(os.path.join(T, "sbx.log")).read().strip().split("\n")
check("approve: 기록 두 줄", len(log) == 2 and json.loads(log[0])["ok"] is False and json.loads(log[1])["ok"] is True)
d, msg = approve.decide("Bash", {"command": "cp a ~/Work/b", "dangerouslyDisableSandbox": True})
check("approve: decide 가 묻지 않고 거절", d == "deny" and "샌드박스" in msg)
del os.environ["HUB_SBX"]
check("approve: 샌드박스 아닌 일은 그대로", approve._sbx_check("Bash", {"command": "echo x > ~/Work/a", "dangerouslyDisableSandbox": True}) is None)

# claude_code 엔진이 --settings·HUB_SBX 를 싣는지 (실행은 하지 않는다)
from engines import claude_code as CC
captured = {}


class FakeRun:
    def __init__(self, engine, req, cmd, stdin_text=None, env=None, cwd=None):
        captured.update(cmd=cmd, cwd=cwd or req.cwd, env=env, system=req.system)


CC.CliRun = FakeRun
eng = CC.ClaudeCode("claude", {"type": "claude_code"})
from engines.base import Req
data = tempfile.mkdtemp(prefix="sbxd-")
req = Req("work", "hi", system="SYS", model="sonnet", cwd=os.path.dirname(WS), tools="full", job_id=9, hub_url="http://127.0.0.1:1", data_dir=data, here=HERE)
req.job = {"title": "plop 웹 고치기"}
req.sbx = p
eng.start(req)
cmd = captured["cmd"]
st = json.loads(cmd[cmd.index("--settings") + 1])
check("엔진: --settings 에 샌드박스", st["sandbox"]["enabled"] is True)
check("엔진: 작업 폴더 사본 상자", captured["cwd"] == os.path.dirname(WS))
check("엔진: 지킬 것 알림", "[샌드박스]" in captured["system"])
mcp = json.load(open(cmd[cmd.index("--mcp-config") + 1]))
check("엔진: approve 에 HUB_SBX", json.loads(mcp["mcpServers"]["hub"]["env"]["HUB_SBX"])["roots"][0] == os.path.realpath(WS))
check("엔진: --settings 하나", cmd.count("--settings") == 1)
captured.clear()
req2 = Req("work", "hi", system="SYS", model="sonnet", cwd=WORK, tools="full", job_id=10, hub_url="http://127.0.0.1:1", data_dir=data, here=HERE)
req2.job = {"title": "보고서 쓰기"}
eng.start(req2)
cmd = captured["cmd"]
mcp = json.load(open(cmd[cmd.index("--mcp-config") + 1]))
check("엔진: 보통 일은 HUB_SBX 없음", "HUB_SBX" not in mcp["mcpServers"]["hub"]["env"])
check("엔진: 보통 일은 샌드박스 없음", "--settings" not in cmd or "sandbox" not in json.loads(cmd[cmd.index("--settings") + 1]))
check("엔진: 보통 일 지킬 것 없음", "[샌드박스]" not in captured["system"])

print("ok %d, bad %d" % (ok, bad))
sys.exit(1 if bad else 0)
