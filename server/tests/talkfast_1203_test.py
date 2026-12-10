#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""talkfast-1203 시험: 대화는 가볍게 켠 Claude(플러그인·훅·스킬 없음)를 켜 둔 채 쓰고, 이어 묻는 말은 같은 대화로,
긴 대화가 도는 동안 짧은 물음이 기다리지 않는다. 일 하기는 예전처럼 켠다.  python3 tests/talkfast_1203_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ.pop("HUB_FEEDBACK_MODE", None)

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubtf-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", FAKE_TALK_SLOW="5")
env.pop("HUB_PARALLEL", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "roles": {"talk": [{"engine": "claude", "model": "sonnet"}]}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
fails = []


def check(name, cond):
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        fails.append(name)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.1)
    return None


def talk_row(tid):
    return next((t for t in call("/state")[1]["talk"] if t["id"] == tid), None)


def ask(text):
    c, d = call("/capture", {"text": text, "mode": "ask"})
    return (d.get("talk") or {}).get("reply_id")


def done(rid):
    return lambda: (lambda r: r if r and r.get("done") else None)(talk_row(rid))


def log():
    p = tmp + "/Work/talk.log"
    return open(p).read().splitlines() if os.path.exists(p) else []


print("1. 가볍게 켜기 (대화·나누기만)")
chk = ("import os, json\n"
       "os.environ['HOME'] = %r\n"
       "os.makedirs(os.path.expanduser('~/.claude'), exist_ok=True)\n"
       "json.dump({'enabledPlugins': {'a@x': True, 'b@y': True}, 'hooks': {'PermissionRequest': []}}, open(os.path.expanduser('~/.claude/settings.json'), 'w'))\n"
       "from engines.claude_code import ClaudeCode, lean_args\n"
       "from engines.base import Req\n"
       "e = ClaudeCode('claude', {'bin': %r})\n"
       "a = lean_args({})\n"
       "s = json.loads(a[a.index('--settings') + 1])\n"
       "assert s['disableAllHooks'] is True and s['enabledPlugins'] == {'a@x': False, 'b@y': False}, s\n"
       "assert '--disable-slash-commands' in a\n"
       "assert lean_args({'lean': False}) == []\n"
       "r = Req('talk', 'q', system='s', tools='read', data_dir=%r, here='.', hub_url='http://x')\n"
       "assert '--disable-slash-commands' in e.start(r).cmd\n"
       "r = Req('talk', 'q', system='s', tools='read', allow=['mcp__cal__list'], data_dir=%r, here='.', hub_url='http://x')\n"
       "assert '--disable-slash-commands' not in e.start(r).cmd, '연결 도구를 쓰면 플러그인을 끄지 않는다'\n"
       "r = Req('work', 'q', system='s', tools='full', job_id=1, data_dir=%r, here='.', hub_url='http://x')\n"
       "assert '--disable-slash-commands' not in e.start(r).cmd, '일 하기는 그대로'\n"
       "r = Req('talk', 'q', system='s', tools='read', resume='abc', data_dir=%r, here='.', hub_url='http://x'); r.warm = True\n"
       "w = e.start(r)\n"
       "assert type(w).__name__ == 'WarmTalk' and '--resume' not in w.cmd and w.cmd[-2:] == ['--input-format', 'stream-json'], w.cmd\n"
       % (tmp + "/home", tmp + "/claude", tmp + "/data", tmp + "/data", tmp + "/data", tmp + "/data"))
r = subprocess.run([sys.executable, "-c", chk], cwd=HUB, env=env, capture_output=True, text=True)
check("대화는 플러그인·훅·스킬 끄고, 연결 도구·일 하기는 그대로" + ("" if r.returncode == 0 else " " + r.stderr[-500:]), r.returncode == 0)

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, cwd=tmp + "/Work")
srv.stdout.readline()
try:
    print("2. 대화는 켜 둔 길로, 이어 묻는 말은 같은 대화로")
    rid = ask("빠른대화 하나")
    got = wait_for(done(rid))
    check("첫 답이 왔다", bool(got) and "바로 답합니다" in (got or {}).get("text", ""))
    lg = log()
    check("켜 둔 길·가볍게로 켰다: %s" % lg[-1:] , bool(lg) and "warm" in lg[-1] and "lean" in lg[-1])
    rid2 = ask("빠른대화 둘")
    got2 = wait_for(done(rid2))
    check("이어 묻는 말은 같은 대화를 잇는다", bool(got2) and "이어서 답" in (got2 or {}).get("text", ""))
    check("지시문은 늘 같고 현황·덧붙인 지시는 받은 말 앞에", bool(log()) and "fixed-system" in log()[-1])

    print("3. 긴 대화가 도는 동안 짧은 물음이 기다리지 않는다")
    slow = ask("느린대화 오래 걸리는 것")
    time.sleep(0.6)
    t0 = time.time()
    quick = ask("빠른대화 셋")
    gq = wait_for(done(quick), sec=20)
    took = time.time() - t0
    srow = talk_row(slow)
    check("짧은 물음이 %.1f초에 답함 (긴 대화 끝나기 전)" % took, bool(gq) and not (srow or {}).get("done"))
    gs = wait_for(done(slow), sec=20)
    check("긴 대화도 끝까지 답함", bool(gs) and "바로 답합니다" in (gs or {}).get("text", ""))
    st = call("/state")[1]
    check("서버가 살아 있다", "talk" in st)
finally:
    srv.terminate()
    try:
        srv.wait(timeout=10)
    except Exception:
        srv.kill()
print("모두 통과" if not fails else "실패 %d: %s" % (len(fails), fails))
sys.exit(1 if fails else 0)
