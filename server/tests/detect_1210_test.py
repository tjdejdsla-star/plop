# -*- coding: utf-8 -*-
"""detect-1210 시험: python3 tests/detect_1210_test.py  (가짜 HOME·가짜 도구만 씀, 진짜 로그인·설치는 건드리지 않음)"""
import json, os, stat, subprocess, sys, tempfile

TMP = tempfile.mkdtemp(prefix="detect-test-")
HOME = os.path.join(TMP, "home")
DATA = os.path.join(TMP, "data")
os.makedirs(HOME)
os.makedirs(DATA)
os.environ.update(PLOP_DETECT_ROLES="1", HOME=HOME, PLOP_DATA=DATA, PLOP_CONFIG=os.path.join(DATA, "config.json"), PATH=os.path.join(TMP, "nopath"))
for k in ("PLOP_CLAUDE", "PLOP_CODEX", "PLOP_AGY"):
    os.environ.pop(k, None)
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)

import detect  # noqa: E402
import config  # noqa: E402

N = [0, 0]


def ok(cond, what):
    N[0 if cond else 1] += 1
    print(("ok  " if cond else "FAIL") + " " + what)


def fake(path, body):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write("#!/bin/sh\n" + body + "\n")
    os.chmod(path, os.stat(path).st_mode | stat.S_IEXEC)
    return path


# 진짜 Mac 의 자리는 보지 않게 가짜 자리로 바꾼다
APPS = os.path.join(TMP, "Applications")
detect.SEARCH = ("~/.local/bin", "~/.lmstudio/bin")
detect.APP_BINS = {
    "claude": ("~/Library/Application Support/Claude/claude-code/*/*/claude.app/Contents/MacOS/claude",),
    "codex": (APPS + "/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",),
}
detect.APPS = {"claude": (APPS + "/Claude.app",), "codex": (APPS + "/ChatGPT.app",),
               "gemini": (APPS + "/Gemini.app",), "local": (APPS + "/LM Studio.app",)}
detect._local_up = lambda base: False

# 1. 아무것도 없을 때
st = {t["id"]: t for t in detect.scan(sync=False)["tools"]}
ok(st["claude"]["state"] == "none" and st["claude"]["action"]["do"] == "install", "Claude 없음 + 설치 단추")
ok(st["codex"]["state"] == "none" and st["codex"]["action"]["do"] == "open", "Codex 없음 + 받으러 가기")
ok(st["local"].get("hide") is True, "로컬 없으면 숨김")

# 2. 회사 앱만 있을 때: 깔면 씀
os.makedirs(APPS + "/Claude.app")
os.makedirs(APPS + "/Gemini.app")
os.makedirs(APPS + "/ChatGPT.app")
st = {t["id"]: t for t in detect.scan(sync=False)["tools"]}
ok(st["claude"]["state"] == "install" and "Claude 앱은 있어요" in st["claude"]["say"], "Claude 앱만 있으면 깔면 씀")
ok(st["gemini"]["state"] == "install" and st["gemini"]["action"]["do"] == "install", "Gemini 앱만 있으면 Antigravity 설치 단추")
ok(st["codex"]["state"] == "install" and st["codex"]["action"]["do"] == "open", "ChatGPT 앱만 있으면 앱 열기")
ok("터미널" not in json.dumps(detect.state(), ensure_ascii=False), "화면 글에 터미널이란 말 없음")

# 3. 앱 안의 공식 도구 찾기 (가장 새 판)
base = HOME + "/Library/Application Support/Claude/claude-code"
old = fake(base + "/2.1.337/aaa/claude.app/Contents/MacOS/claude", 'echo \'{"loggedIn": true}\'')
new = fake(base + "/2.1.341/bbb/claude.app/Contents/MacOS/claude", 'echo \'{"loggedIn": true}\'')
ok(detect.find_bin(["claude"]) == new, "Claude 앱 안 Claude Code 는 가장 새 판")
cx = fake(APPS + "/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
          'if [ "$1 $2" = "login status" ]; then echo "Logged in using ChatGPT"; exit 0; fi; echo "$@"')
ok(detect.find_bin(["codex"]) == cx, "ChatGPT 앱 안 Codex 찾음")
st = {t["id"]: t for t in detect.scan(sync=False)["tools"]}
ok(st["claude"]["state"] == "ready" and st["claude"]["via"] == "Claude 앱 안", "Claude 앱 안 것으로 바로 씀")
ok(st["codex"]["state"] == "ready" and st["codex"]["via"] == "ChatGPT 앱 안", "Codex 앱 안 것으로 바로 씀")
ok("bin" not in json.dumps(detect.state()), "화면에는 실행 파일 자리를 안 보임")

# 4. 터미널판이 앞섬 + 로그인 상태
term = fake(HOME + "/.local/bin/claude", 'echo \'{"loggedIn": false, "authMethod": "none"}\'; exit 1')
ok(detect.find_bin(["claude"]) == term, "터미널판이 있으면 그것이 먼저")
fake(HOME + "/.local/bin/agy", '[ "$1 $2" = "login --status" ] && exit 1; exit 0')
st = {t["id"]: t for t in detect.scan(sync=False)["tools"]}
ok(st["claude"]["state"] == "login" and st["claude"]["action"]["do"] == "login", "Claude 로그인 풀림 → 로그인만 하면 됨")
ok(st["gemini"]["state"] == "login", "agy login --status 1 → 로그인만 하면 됨")
fake(HOME + "/.local/bin/agy", '[ "$1 $2" = "login --status" ] && exit 0; exit 0')
fake(HOME + "/.local/bin/claude", 'echo \'{"loggedIn": true}\'')
fake(HOME + "/.local/bin/lms", 'exit 0')
st = {t["id"]: t for t in detect.scan(sync=False)["tools"]}
ok(all(st[k]["state"] == "ready" for k in ("claude", "codex", "gemini", "local")), "넷 다 바로 씀")
fake(HOME + "/.local/bin/agy", 'sleep 30')
detect._run.__defaults__ = (1,)
st = {t["id"]: t for t in detect.scan(sync=False)["tools"]}
ok(st["gemini"]["state"] == "ready", "상태 명령이 답하지 않으면 막지 않음(바로 씀)")
detect._run.__defaults__ = (20,)
fake(HOME + "/.local/bin/agy", '[ "$1 $2" = "login --status" ] && exit 0; exit 0')

# 5. 환경 변수가 앞섬
os.environ["PLOP_CODEX"] = "/x/codex"
ok(detect.find_bin(["codex"], "PLOP_CODEX") == "/x/codex", "PLOP_CODEX 가 앞섬")
del os.environ["PLOP_CODEX"]

# 6. 역할 다시 짜기
with open(os.environ["PLOP_CONFIG"], "w") as f:
    json.dump({"roles": {"plan": ["claude:sonnet", "gemini", "local"], "talk": ["gemini", "claude:sonnet", "local"],
                         "work": ["claude", "gemini"], "work:light": ["gemini"]}}, f)
config.reload()
detect.scan()
r = config.reload()["roles"]
work = [x["engine"] for x in r["work"]]
ok(work == ["claude", "gemini", "codex"], "새로 찾은 Codex 를 일 처리 끝에 더함: %s" % work)
ok([x["engine"] for x in r["plan"]] == ["claude", "gemini", "codex", "local"], "나누기에도 더하고, 전부터 있던 AI 의 차례는 그대로: %s" % r["plan"])
ok([x["engine"] for x in r["talk"]] == ["gemini", "claude", "codex", "local"], "대화에도 더함: %s" % r["talk"])
ok([config._ref(x)["engine"] for x in r.get("work:light", [])] == ["gemini"], "work:light 같은 다른 줄도 그대로")
ok("Codex" in (detect.state().get("note") or ""), "고친 것 한 줄: %s" % detect.state().get("note"))
# 사용자가 Codex 를 빼면 다시 넣지 않음
config.save({"roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude"]}})
detect.scan()
r = config.reload()["roles"]
ok([x["engine"] for x in r["work"]] == ["claude"], "사용자가 뺀 AI 는 다시 넣지 않음")


def before(**roles):
    """이 AI 들을 다 알고 있던 예전 판의 설정으로 되돌리고 다시 찾는다. → 역할마다 AI 이름"""
    with open(os.path.join(DATA, "detect.json")) as f:
        d = json.load(f)
    d.pop("all_roles", None)
    d["seen"] = ["claude", "codex", "gemini", "local"]
    with open(os.path.join(DATA, "detect.json"), "w") as f:
        json.dump(d, f)
    config.save({"roles": roles})
    detect.scan()
    return {k: [config._ref(x)["engine"] for x in v] for k, v in config.reload()["roles"].items() if k in roles}


r = before(plan=["claude:sonnet", "gemini"], talk=["gemini", "claude:sonnet", "local"], work=["claude", "gemini", "codex"])
ok(r["plan"] == ["claude", "gemini", "codex"] and r["talk"] == ["gemini", "claude", "codex", "local"], "예전 판이 일에만 넣어 둔 AI 를 대화와 나누기에도 채움: %s" % r)
config.save({"roles": {"talk": ["claude:sonnet"]}})
detect.scan()
ok([x["engine"] for x in config.reload()["roles"]["talk"]] == ["claude"], "채우는 것은 한 번만: 그 뒤에 뺀 것은 그대로")
r = before(plan=["claude:sonnet", "codex"], talk=["claude:sonnet"], work=["claude", "codex"])
ok(r["talk"] == ["claude"], "대화에서만 뺀 AI 는 채우지 않음: %s" % r)
config.save({"roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude"]}})
# 끄기
with open(os.path.join(DATA, "detect.json")) as f:
    d = json.load(f)
d["seen"] = ["claude"]
with open(os.path.join(DATA, "detect.json"), "w") as f:
    json.dump(d, f)
cur = json.load(open(os.environ["PLOP_CONFIG"]))
cur["detect"] = {"roles": False}
json.dump(cur, open(os.environ["PLOP_CONFIG"], "w"))
config.reload()
detect.scan()
ok([x["engine"] for x in config.reload()["roles"]["work"]] == ["claude"], "detect.roles=false 면 역할을 건드리지 않음")

# 7. 처음 설정 규칙
ok(detect.roles_for({"codex"}) == {"plan": ["codex"], "talk": ["codex"], "work": ["codex"]}, "Codex 만 있으면 Codex 가 다 맡음")
ok(detect.roles_for({"claude", "codex"}) == {"plan": ["claude:sonnet", "codex"], "talk": ["claude:sonnet", "codex"], "work": ["claude", "codex"]}, "Claude+Codex 는 세 역할 모두 둘 다")
ok(detect.roles_for({"local", "gemini"}) == {"plan": ["gemini", "local"], "talk": ["gemini", "local"], "work": ["gemini"]}, "내 컴퓨터의 AI 는 맨 뒤, 일은 다른 AI 가 없을 때만")
ok(detect.roles_for({"local"})["work"] == ["local"], "로컬만 있어도 돎")

# 8. 연결 단추 검사
for bad in (("x", "install"), ("claude", "rm"), ("local", "install")):
    try:
        detect.connect(*bad)
        ok(False, "잘못된 연결 막음 %s" % (bad,))
    except ValueError:
        ok(True, "잘못된 연결 막음 %s" % (bad,))

# 9. 처음 설정 도구가 detect 를 씀 (agy 를 gemini 로)
fc = os.path.join(ROOT, "tools", "install", "first_config.py")
if os.path.exists(fc):
    out = subprocess.run([sys.executable, fc, "--data", os.path.join(TMP, "fc-data"), "--work", os.path.join(TMP, "fc-work")],
                         capture_output=True, text=True, env=dict(os.environ))
    try:
        got = json.loads(out.stdout.strip().splitlines()[-1])
    except Exception:
        got = {}
    ok("gemini" in got.get("engines", []) and "claude" in got.get("engines", []), "처음 설정이 agy 를 Gemini 로 찾음: %s" % got.get("engines"))

# 9-1. Codex 모델: 기본 모델을 이 계정이 못 쓰면 목록의 첫 모델
cat = json.dumps({"models": [{"slug": "hid", "visibility": "hide", "priority": 1}, {"slug": "m-b", "visibility": "list", "priority": 4},
                             {"slug": "m-a", "visibility": "list", "priority": 2}]})
cx2 = fake(os.path.join(TMP, "cx2", "codex"), 'if [ "$1 $2" = "debug models" ]; then echo \'%s\'; exit 0; fi' % cat)
os.makedirs(HOME + "/.codex", exist_ok=True)
open(HOME + "/.codex/config.toml", "w").write('model = "gpt-old"\n[x]\nmodel = "zzz"\n')
ok(detect.codex_models(cx2) == ["m-a", "m-b"], "Codex 모델 목록은 보이는 것만 차례대로")
ok(detect.codex_model(cx2) == "m-a", "기본 모델을 못 쓰면 첫 모델")
open(HOME + "/.codex/config.toml", "w").write('model = "m-b"\n')
ok(detect.codex_model(cx2) is None, "기본 모델을 쓸 수 있으면 그대로")
os.remove(HOME + "/.codex/config.toml")
ok(detect.codex_model(cx2) is None, "설정이 없으면 그대로")
try:
    import inspect
    import engines.codex as ecx
    eng = ecx.Codex("codex", {"bin": cx2})
    open(HOME + "/.codex/config.toml", "w").write('model = "gpt-old"\n')
    ok("_auto_model" in inspect.getsource(ecx.Codex.start) and ecx._auto_model(cx2) == "m-a", "Codex 엔진이 모델을 저절로 고름")
    ok(eng.models() == ["m-a", "m-b"], "Codex 엔진 모델 목록")
except Exception as e:
    ok(False, "Codex 엔진 %s" % e)

# 10. 엔진 공통 찾기가 detect 를 씀
try:
    from engines.cli import find_bin
    ok(find_bin(["codex"]) == cx, "engines.cli.find_bin 도 ChatGPT 앱 안 Codex 를 찾음")
except Exception as e:
    ok(False, "engines.cli 읽기 %s" % e)

print("\n%d 통과, %d 실패" % tuple(N))
sys.exit(1 if N[1] else 0)
