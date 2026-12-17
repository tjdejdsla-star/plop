#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""diag-1211: 문제 한 줄·진단 묶음(916·919·920·924·927·936). 바깥으로 나가지 않는다(가짜 실행·가짜 배포처).
python3 tests/diag1_1211_test.py"""
import json, os, subprocess, sys, tempfile, time, types

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="diag1211-"))
D = T + "/data"
os.makedirs(D + "/secrets")
os.environ.update(HUB_DATA=D, HUB_CONFIG=D + "/config.json", HUB_DIAG_NET="0", HUB_DIAG_LOOP="0", HOME=T + "/home")
os.makedirs(T + "/home")
json.dump({"ram_gate": False}, open(D + "/config.json", "w"))
import config  # noqa: E402
config.reload()
import store, diag, channels  # noqa: E402
diag.HOME = T + "/home"
st = store.Store(D + "/hub.db")

print("1. 자료·설정 파일(920)")
check("처음엔 문제 없음", diag.check_files(D) == [])
open(D + "/detect.json", "w").write("{깨짐")
ps = diag.check_files(D)
check("깨진 자료 파일 한 줄", len(ps) == 1 and ps[0]["id"] == "data:detect.json" and ps[0]["kind"] == "data" and "백업" in ps[0]["say"], ps)
os.remove(D + "/detect.json")
time.sleep(1.1)
open(D + "/config.json", "w").write("{ 깨진 설정")
config.reload()
ps = diag.check_files(D)
check("설정이 깨지면 한 줄", any(p["id"] == "data:config.json" for p in ps), ps)
json.dump({"ram_gate": False}, open(D + "/config.json", "w"))
time.sleep(1.1)
config.reload()
check("고치면 사라짐", diag.check_files(D) == [])
check("hub.db 온전", diag.check_db(D, force=True) is None)

print("2. 통로 실패(924)")
channels.LAST_ERR["tg"] = {"at": time.time(), "why": "HTTPError"}
ps = diag.check_links()
check("통로 실패 한 줄", any(p["id"] == "link:ch:tg" and "HTTPError" in p["say"] for p in ps), ps)
channels.LAST_ERR.clear()


class Ch(channels.Channel):
    type = "x"
    boom = True

    def send(self, kind, title, text, extra):
        if Ch.boom:
            raise ConnectionError("x")


n = channels.Notifier.__new__(channels.Notifier)
import queue  # noqa: E402
n.q = queue.Queue()
c = Ch("나의통로", {})
n.channels = lambda: [c]
n.q.put(("failed", "t", "x", {"level": 3}))
n.q.put(("STOP", "", "", {}))
orig_get = n.q.get


def get_once():
    v = orig_get()
    if v[0] == "STOP":
        raise SystemExit("stop")
    return v


n.q.get = get_once
try:
    n._loop()
except SystemExit:
    pass
check("Notifier 가 실패를 LAST_ERR 에 적음", channels.LAST_ERR.get("나의통로", {}).get("why") == "ConnectionError", channels.LAST_ERR)
Ch.boom = False
n.q.put(("failed", "t", "x", {"level": 3}))
n.q.put(("STOP", "", "", {}))
try:
    n._loop()
except SystemExit:
    pass
check("다시 보내지면 지움", "나의통로" not in channels.LAST_ERR, channels.LAST_ERR)
import signals  # noqa: E402
signals._S.setdefault("err", {})["github"] = {"at": time.time(), "text": "HTTP 401: Bad credentials"}
signals._S["err"]["calendar"] = {"at": time.time(), "text": "GitHub 가 25초 넘게 답이 없어 이번엔 건너뛰었어요(시간 넘김)"}
ps = diag.check_links()
check("GitHub 로그인 문제는 신호 줄로 안 냄(로그인 카드 하나로)", not any(p["id"] == "link:signal:github" for p in ps), ps)
check("늦은 확인은 '건너뛰었어요'", any(p["id"] == "link:signal:calendar" and "건너뛰었어요" in p["say"] for p in ps), ps)
signals._S["err"].clear()
try:
    signals._gh.__code__  # 존재
    src = open(os.path.join(HERE, "signals.py"), encoding="utf-8").read()
    check("signals._gh 가 시간 넘김을 쉬운 말로", "TimeoutExpired" in src and "이번엔 건너뛰었어요" in src)
except AttributeError:
    pass

print("3. GitHub 로그인(919)")
os.makedirs(T + "/home/.config/gh")
open(T + "/home/.config/gh/hosts.yml", "w").write("github.com:\n")
diag._gh_bin = lambda: "/bin/gh-fake"
bad = diag.check_gh(force=True, run=lambda *a, **k: types.SimpleNamespace(returncode=1, stdout="", stderr="not logged"))
check("풀렸으면 login 카드", bad and bad["kind"] == "login" and bad["name"] == "GitHub" and bad["action"]["do"] == "login", bad)
check("한 시간 안엔 다시 안 돌림", diag.check_gh(run=lambda *a, **k: 1 / 0) == bad)


def slow(*a, **k):
    raise subprocess.TimeoutExpired("gh", 15)


check("gh 가 늦으면 건너뜀(916)", diag.check_gh(force=True, run=slow) is None)
check("로그인돼 있으면 없음", diag.check_gh(force=True, run=lambda *a, **k: types.SimpleNamespace(returncode=0)) is None)
os.remove(T + "/home/.config/gh/hosts.yml")
check("gh 로그인을 한 적 없는 Mac 은 묻지 않음", diag.check_gh(force=True, run=lambda *a, **k: types.SimpleNamespace(returncode=1)) is None)

print("4. AI 새 판(936)")
import detect  # noqa: E402
detect.find_bin = lambda names, env=None, extra=(): {"claude": T + "/home/.local/bin/claude", "codex": "/Applications/ChatGPT.app/Contents/x/codex"}[names[0]] if names[0] in ("claude", "codex") else None
ver = lambda *a, **k: types.SimpleNamespace(stdout="2.1.333 (Claude Code)", stderr="")
items = diag.check_updates(st, force=True, fetch=lambda pkg: "2.1.341", run=ver)
check("Claude 옛 판이면 update 카드", len(items) == 1 and items[0]["id"] == "update:claude" and items[0]["say"] == "Claude 새 판이 있어요" and items[0].get("detail") == "2.1.333 → 2.1.341", items)   # tests-1211-words3
check("ChatGPT 앱 안 Codex 는 앱이 바꾸니 안 냄", not any(i["id"] == "update:codex" for i in items))
check("하루 한 번(kv 기억)", diag.check_updates(st, fetch=lambda p: 1 / 0, run=ver) == items)
check("최신이면 없음", diag.check_updates(st, force=True, fetch=lambda pkg: "2.1.333", run=ver) == [])
check("배포처를 못 읽으면 없음(조용히)", diag.check_updates(st, force=True, fetch=lambda pkg: None, run=ver) == [])
check("Claude 는 공식 'claude update'", diag._how("claude", "/x/claude") == ["/x/claude", "update"])

print("5. 모아 보기·고치기·state")
_orig_upd = diag.check_updates
diag.check_updates = lambda store=None, now=None, force=False, fetch=None, run=None: _orig_upd(store, now, force, lambda pkg: "9.0.0", ver)


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class H:
    def __init__(self, b=None):
        self._b = b or {}

    def body(self, *a, **k):
        return self._b


srv = types.SimpleNamespace(STORE=st, ROUTES=[], Bad=Bad, WORKER=types.SimpleNamespace(paused=False, active={1: 1}))
check("붙이기", diag.install(srv))
R = {(r[0], r[1]): r[2] for r in srv.ROUTES}
out = R[("/diag/check", "POST")](H(), {})
check("다시 살피기에 update 카드", any(p["id"] == "update:claude" for p in out["problems"]), out)
started = []
r = diag.fix(st, "update:claude", popen=lambda f: started.append(f))
check("업데이트는 뒤에서 시작", r == {"ok": True, "started": "update"} and len(started) == 1)
check("하는 중이면 단추 대신 busy", any(p["id"] == "update:claude" and p.get("busy") and "action" not in p for p in diag.problems()), diag.problems())
try:
    R[("/diag/fix", "POST")](H({"id": "없는것"}), {})
    check("모르는 것 404", False)
except Bad as e:
    check("모르는 것 404", e.code == 404)
diag._S["fix"].clear()

print("6. 진단 묶음(927)")
channels.LAST_ERR["tg"] = {"at": time.time(), "why": "HTTPError"}
open(D + "/server.log", "w").write("[hub] error POST /x: KeyError a.py:1\n" + "[hub] 키 sk-ant-abcdefghijklmnop12345 " + T + "/home/Work\n" + "[hub] error GET /y: ValueError " + T + "/home/Work/z\n")
txt = R[("/diag", "GET")](H(), {})["text"]
check("판·macOS·파이썬", "판 " in txt and "macOS" in txt and "파이썬" in txt, txt[:300])
check("일꾼·문제 줄", "도는 일 1" in txt and "[link]" in txt and "[update]" in txt, txt)
check("서버 오류 줄은 담고 집 경로는 ~ 로", "KeyError" in txt and T + "/home" not in txt and "~/Work/z" in txt, txt)
check("키처럼 생긴 것은 (뺌)", "sk-ant-abcdef" not in diag.scrub("sk-ant-abcdefghijklmnop12345") and "(뺌)" in diag.scrub("ghp_" + "a" * 30))
channels.LAST_ERR.clear()

print("7. 준비 명령(916)")
src = open(os.path.join(HERE, "worksite.py"), encoding="utf-8").read()
check("준비 명령은 입력 없이·시간 제한(setup_timeout)", "stdin=subprocess.DEVNULL" in src and "setup_timeout" in src)
import worksite  # noqa: E402
check("건너뛴 준비 명령은 일 AI 에게 그렇게 알림", "건너뛰었어요" in worksite.prep_line({"setup": "npm ci", "policy": "run", "rc": 124}))
check("보통은 끝 코드", "끝 코드 0" in worksite.prep_line({"setup": "npm ci", "policy": "run", "rc": 0}))
repo = T + "/repo"
os.makedirs(repo)
json.dump({"setup": "read x; echo got", "policy": "run", "setup_timeout": 30}, open(repo + "/plop.json", "w"))
site = T + "/site"
os.makedirs(site)
import siteopts  # noqa: E402
siteopts.save_rules("diag", {"dir": repo, "setup": ["read x; echo got"], "policy": "run"})   # 12-17 점검: run 은 내 쪽 규칙이 허락해야
t0 = time.time()
out = worksite._prepare(repo, site)
check("입력을 기다리는 준비 명령도 바로 끝남(멈추지 않음)", out and time.time() - t0 < 20 and out["rc"] is not None, out)
print("통과 %d" % ok_n)
