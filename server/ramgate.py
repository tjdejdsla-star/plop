#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""램 문지기. 램이 모자라면 새 일을 시작하지 않고 기다리게 한다. 설치 없음(기본 python3).
플롭(worker.py)이 새 일을 출발시키기 전에 check() 로 묻고, 플롭 밖의 무거운 명령은 run 으로 감싸 쓴다.
아무것도 끄지 않는다. 기다리게만 한다. macOS 와 리눅스에서 램을 읽고, 못 읽는 곳에서는 늘 "여유"로 본다.

  python3 ramgate.py status                 지금 램 상태와 많이 쓰는 쪽
  python3 ramgate.py wait [--need 8]        램이 넉넉해질 때까지 기다렸다가 끝남(0)
  python3 ramgate.py run [--need 8] -- 명령  기다렸다가 명령 실행. 여럿이 기다리면 한 번에 하나씩 출발
  python3 ramgate.py watch                  계속 지켜보다 나빠지면 맥 알림 (끄지는 않음)
  python3 ramgate.py test                   판정 규칙 자체 시험

판정: 압박 단계(macOS) 1·2·4 와 바로 쓸 수 있는 램(GB).
  ok   : 단계 1, 여유 >= need
  warn : 단계 2, 또는 여유 < need     -> 무거운 일은 기다림. 플롭은 한 번에 하나만
  crit : 단계 4, 또는 여유 < crit     -> 플롭도 새 일 시작 안 함
need 와 crit 을 따로 주지 않으면 컴퓨터의 전체 램에 맞춘다(32GB 이상 4GB·1.5GB, 16GB 는 2GB·1GB, 8GB 는 1GB·0.5GB).
"""
from __future__ import annotations
from contextlib import suppress
import argparse, json, os, re, signal, subprocess, sys, threading, time
import macproc
try:
    import fcntl
except ImportError:   # 윈도우: run 의 줄 세우기만 빠진다
    fcntl = None

NEED_GB = 4.0      # 새 무거운 일을 받기 전에 남아 있어야 할 램 (전체 램이 작으면 need_for 가 줄여 준다)
CRIT_GB = 1.5
SETTLE = 60        # 하나가 출발한 뒤 다음 출발까지 (새 일이 램을 다 잡을 때까지)
START_GB = 1.5     # 막 출발한 Claude 세션 하나가 곧 잡을 램(본체+node+MCP 들, 2026-11-28 어림)
LOCK = os.environ.get("RAMGATE_LOCK") or os.path.join(os.path.expanduser("~"), ".ramgate.lock")   # 사본이 여럿이어도 한 줄로
_cache = {"t": 0, "v": None, "used": None}
_starts = []       # 이 프로그램이 막 출발시킨 일의 (시각, 곧 잡을 램) (note_start)


def _sysctl(name):
    return subprocess.run(["/usr/sbin/sysctl", "-n", name], capture_output=True, text=True, timeout=5).stdout.strip()


_total = []        # 전체 램은 바뀌지 않으니 한 번만 잰다


def read(swap=True):
    """지금 램 수치. 실패하면 None (판정 쪽은 ok 로 본다: 문지기가 고장 나도 일은 막지 않게).
    swap=False 면 판정에 안 쓰는 스왑은 재지 않는다(플롭이 10초마다 부를 때 가볍게)."""
    fake = os.environ.get("PLOP_RAM_FAKE")   # 시험용: {"level":1,"avail_gb":10} 이 든 파일. 파일이 없으면 못 읽은 것으로
    if fake:
        try:
            with open(fake, encoding="utf-8") as f:
                d = json.load(f)
            return {"level": int(d.get("level", 1)), "avail_gb": float(d["avail_gb"]),
                    "total_gb": float(d.get("total_gb", 32)), "swap_gb": float(d.get("swap_gb", 0))}
        except Exception:
            return None
    try:
        if sys.platform == "darwin":
            try:   # 화면 상태를 만들 때도 부르므로 프로그램을 띄우지 않고 읽는다 (fast5-1223)
                got = macproc.memory()
            except Exception:
                got = None
            if got:
                return got
            vm = subprocess.run(["/usr/bin/vm_stat"], capture_output=True, text=True, timeout=5).stdout
            page = int(re.search(r"page size of (\d+)", vm).group(1))
            pg = lambda k: int((re.search(r"Pages %s:\s+(\d+)" % k, vm) or [0, 0])[1])
            avail = (pg("free") + pg("inactive") + pg("speculative") + pg("purgeable")) * page
            sw = re.search(r"used = ([\d.]+)M", _sysctl("vm.swapusage")) if swap else None
            if not _total:
                _total.append(int(_sysctl("hw.memsize")) / 2**30)
            return {"level": int(_sysctl("kern.memorystatus_vm_pressure_level") or 1),
                    "avail_gb": avail / 2**30,
                    "total_gb": _total[0],
                    "swap_gb": float(sw.group(1)) / 1024 if sw else 0.0}
        if sys.platform.startswith("linux"):
            with open("/proc/meminfo") as f:
                kb = {m.group(1): int(m.group(2)) for m in re.finditer(r"^(\w+):\s+(\d+) kB", f.read(), re.M)}
            return {"level": 1, "avail_gb": kb["MemAvailable"] / 2**20, "total_gb": kb["MemTotal"] / 2**20,
                    "swap_gb": (kb.get("SwapTotal", 0) - kb.get("SwapFree", 0)) / 2**20}
        return None
    except Exception:
        return None


def need_for(info):
    """따로 정하지 않았을 때의 (need, crit). 전체 램의 1/8 과 1/16, 위로는 4GB 와 1.5GB 까지."""
    total = (info or {}).get("total_gb") or 32
    return min(NEED_GB, total / 8), min(CRIT_GB, total / 16)


def judge(info, need=None, crit=None):
    """(상태, 까닭). 상태는 'ok' | 'warn' | 'crit'. need·crit 을 안 주면 전체 램에 맞춘 값."""
    if not info:
        return "ok", "램을 못 읽음"
    n0, c0 = need_for(info)
    need = n0 if need is None else need
    crit = min(c0, need) if crit is None else crit
    lv, av = info["level"], info["avail_gb"]
    if lv >= 4 or av < crit:
        return "crit", "램 위험(압박 %d단계, 남은 램 %.1fGB)" % (lv, av)
    if lv >= 2 or av < need:
        return "warn", "램 부족(압박 %d단계, 남은 램 %.1fGB, 필요 %.1fGB)" % (lv, av, need)
    return "ok", "램 여유(남은 램 %.1fGB)" % av


def check(need=None, ttl=10, crit=None):
    """다른 프로그램(플롭)이 부르는 곳. 10초 동안은 지난 값을 다시 쓴다. 판정에 쓴 수치는 last() 로."""
    now = time.time()
    if now - _cache["t"] > ttl or now < _cache["t"]:
        _cache.update(t=now, v=read(swap=False))
    _starts[:] = [x for x in _starts if now - x[0] < SETTLE]
    info = _cache["v"]
    if info and _starts:  # 막 출발한 일은 아직 램을 덜 잡았으니 곧 쓸 만큼 미리 빼고 본다
        info = dict(info, avail_gb=info["avail_gb"] - sum(gb for _, gb in _starts))
    _cache["used"] = info
    return judge(info, need, crit)


def last():
    """방금 check() 가 판정에 쓴 수치 (level·avail_gb·total_gb·swap_gb). 없으면 None."""
    return _cache.get("used")


def note_start(gb=START_GB):
    """플롭이 새 일을 출발시킬 때 부른다. 한꺼번에 여럿이 출발해 램을 넘기지 않게. gb 는 그것이 곧 잡을 램. → note_end 에 넘길 표"""
    t = (time.time(), gb)
    _starts.append(t)
    return t


def note_end(t):
    """그 일이 벌써 끝났다. 잡아 둔 몫을 돌려주어 기다리는 일이 SETTLE 을 다 채우지 않고 시작하게."""
    with suppress(ValueError):
        _starts.remove(t)


# 이름으로 묶어 보기. shortcut: 이름 규칙이 고정, 새 프로그램이 늘면 여기에 한 줄 더하기
# Claude 를 먼저 본다: 세션 실행 인자(MCP 설정 등)에 다른 이름이 섞여 있어 잘못 묶이지 않게
GROUPS = [("Claude Code 세션", r"claude-code|\.local/bin/claude|/claude( |$)|^claude |2\.1\.\d+"),
          ("Claude 앱", r"Claude\.app"),
          ("로컬 모델(LM Studio)", r"lmstudio|Bionic|ollama|llama|mlx"),
          ("가상머신", r"Virtualization|qemu|docker|OrbStack"),
          ("iOS 시뮬레이터", r"CoreSimulator|Simulator\.app|SimRender"),
          ("폰트 작업", r"hwfont|handwriting-font|fontforge|class_build"),
          ("Chrome", r"Google Chrome"),
          ("node·MCP", r"node|mcp")]


def groups():
    """종류별 실제 차지량(GB, 압축·스왑 포함한 footprint). top 의 MEM 값을 쓴다."""
    out = subprocess.run(["top", "-l", "1", "-o", "mem", "-n", "300", "-stats", "pid,mem"],
                         capture_output=True, text=True).stdout
    mem = {}
    for m in re.finditer(r"^(\d+)\s+([\d.]+)([BKMG])\+?-?\s*$", out, re.M):
        mem[m.group(1)] = float(m.group(2)) * {"B": 2**-30, "K": 2**-20, "M": 2**-10, "G": 1}[m.group(3)]
    ps = subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout
    tot = {}
    for line in ps.splitlines():
        pid, _, cmd = line.strip().partition(" ")
        if pid not in mem:
            continue
        name = next((n for n, rx in GROUPS if re.search(rx, cmd[:200])), "기타")
        tot[name] = tot.get(name, 0) + mem[pid]
    return sorted(tot.items(), key=lambda x: -x[1])


def status():
    info = read()
    st, why = judge(info)
    print({"ok": "여유", "warn": "경고", "crit": "위험"}[st] + " - " + why)
    if info:
        print("전체 %.0fGB, 스왑 %.1fGB 사용" % (info["total_gb"], info["swap_gb"]))
    print("\n많이 쓰는 쪽 (위에서 300개 프로그램 기준)")
    for name, gb in groups()[:9]:
        print("  %6.1fGB  %s" % (gb, name))
    return 0


def wait(need=None, timeout=0, quiet=False):
    """연달아 두 번(10초 간격) ok 가 나올 때까지 기다림. 시간 넘기면 False."""
    start, good, said = time.time(), 0, 0
    while True:
        st, why = judge(read(), need)
        good = good + 1 if st == "ok" else 0
        if good >= 2:
            return True
        if timeout and time.time() - start > timeout:
            print("기다리다 그만둠: " + why, file=sys.stderr)
            return False
        if st != "ok" and not quiet and time.time() - said > 60:
            print(time.strftime("%H:%M ") + why + " - 기다리는 중", file=sys.stderr)
            said = time.time()
        time.sleep(10)


def run(cmd, need=None, timeout=0):
    with open(LOCK, "w") as lk:
        if fcntl:
            fcntl.flock(lk, fcntl.LOCK_EX)   # 기다리는 일끼리 한 줄로
        if not wait(need, timeout):
            return 75
        p = subprocess.Popen(cmd)
        # Ctrl+C 는 터미널이 명령에게 직접 준다. 문지기가 받아서 명령(claude 등)을 끄지 않게 무시
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        print(time.strftime("%H:%M ") + "램 여유 확인, 시작함", file=sys.stderr)
        held = threading.Event()

        def release():
            held.wait(SETTLE)
            with suppress(OSError, ValueError):   # 일이 먼저 끝나 파일이 닫혔으면 이미 풀린 것
                if fcntl:
                    fcntl.flock(lk, fcntl.LOCK_UN)
        threading.Thread(target=release, daemon=True).start()
        try:
            return p.wait()
        finally:
            held.set()


def notify(text):
    subprocess.run(["/usr/bin/osascript", "-e", "display notification %s with title \"램 문지기\"" % _aq(text)],
                   capture_output=True)


def _aq(s):  # AppleScript 문자열로 감싸기
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def watch(every=30, again=600):
    """나빠질 때(여유->경고->위험) 알림. 같은 상태가 이어지면 again 초마다 다시. 아무것도 끄지 않는다."""
    rank = {"ok": 0, "warn": 1, "crit": 2}
    last, said = "ok", 0
    while True:
        st, why = judge(read())
        if rank[st] > rank[last] or (st != "ok" and time.time() - said > again):
            top = ", ".join("%s %.1fGB" % g for g in groups()[:3] if g[0] != "기타")
            notify(why + (" · 많이 쓰는 쪽: " + top if top else ""))
            print(time.strftime("%m-%d %H:%M ") + why + " · " + top, flush=True)
            said = time.time()
        if st == "ok" and last != "ok":
            print(time.strftime("%m-%d %H:%M ") + "다시 여유", flush=True)
        last = st
        time.sleep(every)


def test():
    f = lambda lv, av: {"level": lv, "avail_gb": av, "total_gb": 32, "swap_gb": 0}
    assert judge(f(1, 10))[0] == "ok"
    assert judge(f(1, 3))[0] == "warn"           # 단계는 정상인데 여유가 need 보다 적음
    assert judge(f(1, 10), need=12)[0] == "warn"
    assert judge(f(2, 10))[0] == "warn"
    assert judge(f(4, 10))[0] == "crit"
    assert judge(f(1, 1))[0] == "crit"
    assert judge(None)[0] == "ok"                # 못 읽으면 막지 않음
    g = lambda lv, av, tot: {"level": lv, "avail_gb": av, "total_gb": tot, "swap_gb": 0}
    assert need_for(g(1, 1, 8)) == (1.0, 0.5) and need_for(g(1, 1, 64)) == (4.0, 1.5)
    assert judge(g(1, 1.2, 8))[0] == "ok"        # 작은 컴퓨터는 기준도 작게
    assert judge(g(1, 0.8, 8))[0] == "warn" and judge(g(1, 0.4, 8))[0] == "crit"
    assert judge(f(1, 1.2), need=1)[0] == "ok"   # need 를 작게 주면 crit 도 그 아래로
    # 막 출발한 일은 1.5GB 씩 미리 뺀다: 여유 6GB 에 둘이 출발하면 3GB -> 경고
    _cache.update(t=time.time(), v=f(1, 6))
    assert check()[0] == "ok"
    note_start(); note_start()
    assert check()[0] == "warn"
    _starts[0] = (_starts[0][0] - SETTLE, START_GB)      # 60초 지난 출발은 더 이상 빼지 않음
    assert check()[0] == "ok"
    assert last()["avail_gb"] == 4.5               # 아직 60초 안 된 출발 하나만큼 뺀 값
    _starts.clear(); _cache.update(t=0, v=None, used=None)
    assert _aq('a"b\\') == '"a\\"b\\\\"'
    if sys.platform == "darwin" or sys.platform.startswith("linux"):
        assert read() is not None, "이 컴퓨터에서 램 수치를 못 읽음"
    print("시험 통과")
    return 0


def main(argv):
    ap = argparse.ArgumentParser(prog="ramgate")
    ap.add_argument("what", choices=["status", "wait", "run", "watch", "test"])
    ap.add_argument("--need", type=float, default=None, help="남아 있어야 할 램 GB (안 적으면 전체 램에 맞춤)")
    ap.add_argument("--timeout", type=float, default=0, help="최대 기다릴 초 (0=끝까지)")
    cmd = []
    if "--" in argv:  # -- 뒤는 통째로 실행할 명령
        i = argv.index("--")
        argv, cmd = argv[:i], argv[i + 1:]
    a = ap.parse_args(argv)
    if a.what == "status":
        return status()
    if a.what == "test":
        return test()
    if a.what == "watch":
        return watch()
    if a.what == "wait":
        return 0 if wait(a.need, a.timeout) else 75
    if not cmd:
        ap.error("run 뒤에 -- 명령 을 적어 주세요")
    return run(cmd, a.need, a.timeout)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
