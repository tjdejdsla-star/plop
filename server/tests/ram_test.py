#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.11.4 시험: 램 문지기. 램이 모자라면 한 번에 하나씩, 거의 없으면 새 일을 기다리게 한다. 하던 일은 끄지 않는다.
python3 tests/ram_test.py   (이 컴퓨터의 진짜 램은 보지 않고, HUB_RAM_FAKE 파일에 적은 값으로 돈다)"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub112-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
RAM = tmp + "/ram.json"
ok_n = 0


def shim(name, script):
    with open("%s/%s" % (tmp, name), "w") as f:
        f.write('#!/bin/sh\nexec "%s" "%s/%s" "$@"\n' % (sys.executable, HERE, script))
    os.chmod("%s/%s" % (tmp, name), 0o755)
    return "%s/%s" % (tmp, name)


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


CFG = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "engines": {"claude": {"type": "claude_code", "bin": shim("claude", "fake_claude.py")}},
    "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude"]},
    "permissions": {"write_shop": "allow", "write_work": "allow"},
    "route": {"missions": "off", "council": "off"},
    "ram_check_sec": 0,
}


def conf(**kw):
    """설정을 바꿔 쓰고 플롭이 다시 읽을 때까지 기다린다 (2초마다 본다)."""
    json.dump(dict(CFG, **kw), open(tmp + "/data/config.json", "w"), ensure_ascii=False)
    time.sleep(2.6)


def ram(avail=None, level=1, total=32):
    """램 수치를 바꾼다. avail 이 None 이면 파일을 치워 '못 읽음'으로."""
    if avail is None:
        if os.path.exists(RAM):
            os.rename(RAM, RAM + ".off")
        return
    with open(RAM + ".tmp", "w") as f:
        json.dump({"level": level, "avail_gb": avail, "total_gb": total}, f)
    os.replace(RAM + ".tmp", RAM)


json.dump(CFG, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1",
           FAKE_PLAN_DELAY="0.1", FAKE_SLOW="3", HUB_RAM_FAKE=RAM, HUB_RAM_GATE="1", HUB_CARDS=HERE + "/cards-test.json")
env.pop("HUB_PARALLEL", None)

# ---------------------------------------------------------------- 1. 서버 없이
os.environ["HUB_RAM_FAKE"] = RAM
sys.path.insert(0, HUB)
import ramgate   # noqa: E402

print("1. 판정 규칙")
f = lambda lv, av, tot=32: {"level": lv, "avail_gb": av, "total_gb": tot, "swap_gb": 0}
check("넉넉하면 여유", ramgate.judge(f(1, 10))[0] == "ok")
check("남은 램이 필요한 만큼 안 되면 경고", ramgate.judge(f(1, 3))[0] == "warn" and ramgate.judge(f(2, 10))[0] == "warn")
check("거의 없거나 압박 4단계면 위험", ramgate.judge(f(1, 1))[0] == "crit" and ramgate.judge(f(4, 10))[0] == "crit")
check("램을 못 읽으면 막지 않는다", ramgate.judge(None)[0] == "ok")
check("작은 컴퓨터는 기준도 작게 (8GB: 1GB·0.5GB)", ramgate.need_for(f(1, 1, 8)) == (1.0, 0.5) and ramgate.judge(f(1, 1.2, 8))[0] == "ok"
      and ramgate.judge(f(1, 0.8, 8))[0] == "warn" and ramgate.judge(f(1, 0.4, 8))[0] == "crit")
check("시험용 파일이 없으면 못 읽은 것", ramgate.read() is None)
ram(7.5, 2)
check("시험용 파일의 값을 읽는다", ramgate.read() == {"level": 2, "avail_gb": 7.5, "total_gb": 32.0, "swap_gb": 0.0})
ram(6)
check("막 출발한 일은 곧 쓸 램을 미리 뺀다", ramgate.check(ttl=0)[0] == "ok" and (ramgate.note_start(), ramgate.note_start(), ramgate.check(ttl=0)[0])[2] == "warn"
      and ramgate.last()["avail_gb"] == 3.0)
ramgate._starts.clear()
ram(None)


# ---------------------------------------------------------------- 서버에서
def call(path, body=None, raw=False):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            b = r.read()
            return r.status, (b.decode() if raw else json.loads(b))
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.15)
    return None


def status(jid):
    return call("/jobs/%d" % jid)[1]["job"]["status"]


def add(n, word):
    """느린 일 n 개를 넣고 번호를 돌려준다 (나누기가 끝나 줄에 설 때까지 기다림)."""
    ids = []
    for i in range(n):
        c, d = call("/capture", {"text": "천천히 %s%d 문서 만들기" % (word, i + 1)})
        assert c == 200, d
        ids.append(d["parts"][0]["id"])
    assert wait_for(lambda: all(status(i) != "planning" for i in ids)), "나누기가 안 끝남"
    return ids


def watch(ids, sec=40):
    """모두 끝날 때까지 보면서 한꺼번에 돌던 일의 가장 큰 수를 잰다."""
    most, end = 0, time.time() + sec
    while time.time() < end:
        sts = [status(i) for i in ids]
        most = max(most, sts.count("running"))
        if all(s in ("done", "failed", "canceled") for s in sts):
            return most, sts
        time.sleep(0.15)
    return most, [status(i) for i in ids]


def ram_now():
    return call("/state")[1].get("ram")


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("2. 램을 못 읽거나 넉넉하면 예전처럼")
    check("버전 1.11.4 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:3]) >= (1, 11, 4))
    check("램을 못 읽으면 알림이 없다", ram_now() is None and "ram" not in call("/health")[1])
    most, sts = watch(add(3, "가"))
    check("세 일이 한꺼번에 돈다", most >= 2 and sts == ["done"] * 3)
    time.sleep(1)
    ram(100)
    check("넉넉하면 알림이 없다", ram_now() is None)

    print("3. 압박 2단계라도 남은 램이 넉넉하면 함께, 남은 램이 모자라면 한 번에 하나씩")
    ram(100, level=2)
    most, sts = watch(add(3, "압"))
    check("압박 2단계만으로는 늘리기를 막지 않는다 (plopfix-248)", most >= 2 and sts == ["done"] * 3 and ram_now() is None)
    conf(ram_need_gb=200)   # 남은 램이 기준보다 적다 (막 출발한 일 몫을 빼는 것과 상관없이)
    ids = add(3, "나")
    r = wait_for(ram_now)
    check("화면에 까닭이 보인다", r and r["state"] == "warn" and "한 번에 하나씩" in r["text"] and "since" in r and r.get("avail_gb") is not None)
    check("/health 와 현황 글에도 보인다", call("/health")[1].get("ram", {}).get("state") == "warn"
          and "한 번에 하나씩" in call("/status.txt", raw=True)[1])
    most, sts = watch(ids)
    check("한 번에 하나만 돌고 모두 끝난다", most == 1 and sts == ["done"] * 3)
    conf()
    ram(100)
    check("풀리면 알림이 사라진다", wait_for(lambda: ram_now() is None, 5))

    print("4. 거의 없으면 새 일은 기다리고, 하던 일은 그대로")
    a = add(1, "다")[0]
    check("넉넉할 때 넣은 일은 바로 돈다", wait_for(lambda: status(a) == "running", 8))
    ram(0.5)
    b = add(1, "라")[0]
    check("하던 일은 끄지 않고 끝까지 한다", wait_for(lambda: status(a) == "done", 15))
    time.sleep(2.5)
    r = ram_now()
    check("새 일은 줄에서 기다린다", status(b) == "queued" and r and r["state"] == "crit" and "기다리게" in r["text"])
    ram(100)
    check("램이 돌아오면 저절로 시작해 끝난다", wait_for(lambda: status(b) == "done", 20))

    print("5. 너무 오래 기다리면 하나만 보낸다 (가장 높은 압박일 때는 빼고)")
    ram(0.5)
    conf(ram_max_wait_min=0.07)   # 4초쯤
    c = add(1, "마")[0]
    t0 = time.time()
    time.sleep(1.5)
    check("처음에는 기다린다", status(c) == "queued")
    check("정한 시간이 지나면 하나를 보낸다", wait_for(lambda: status(c) in ("running", "done"), 20) and time.time() - t0 >= 3.5)
    check("그 일은 끝난다", wait_for(lambda: status(c) == "done", 15))
    ram(50, level=4)
    d = add(1, "바")[0]
    time.sleep(8)
    check("압박이 가장 높을 때는 시간이 지나도 보내지 않는다", status(d) == "queued")
    conf(ram_max_wait_min=0)
    ram(0.5)
    time.sleep(6)
    check("0 으로 두면 끝까지 기다린다", status(d) == "queued")

    print("6. 끄기와 기준 바꾸기")
    conf(ram_gate=False)
    check("문지기를 끄면 램이 없어도 시작한다", wait_for(lambda: status(d) == "done", 20) and ram_now() is None)
    ram(40)
    conf(ram_need_gb=50)
    r = ram_now()
    check("필요한 램을 설정으로 올리면 그 기준으로 본다", r and r["state"] == "warn")
    conf()
    check("처음 기준으로 돌리면 넉넉하다", ram_now() is None)

    print("7. 한꺼번에 출발해 램을 넘기지 않기")
    time.sleep(1)
    ram(5)   # 필요한 램은 4GB: 하나가 출발하면 그 일이 곧 쓸 1.5GB 를 빼고 3.5GB 로 본다
    most, sts = watch(add(2, "사"))
    check("여유가 한 일 몫뿐이면 하나씩 출발한다", most == 1 and sts == ["done"] * 2)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()

print("\n모두 통과 (%d가지)" % ok_n)
