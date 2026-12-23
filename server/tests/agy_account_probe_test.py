#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-449: agy 계정 확인 주기 최적화 단위 시험.
- 최초(서버 시작) 1회만 가상 터미널 배너 확인을 실행하고, 이후 1분 주기 갱신에서는 반복 실행하지 않는다.
- 사용량 수치가 크게 바뀌거나 새로 고침(force_account / POST /usage/refresh / GET /state?refresh=1)을 요청하면 다시 확인한다.
실행: PLOP_RAM_GATE=0 python3 tests/agy_account_probe_test.py
"""
import json, os, sys, tempfile, time, threading, urllib.request
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
from http.server import ThreadingHTTPServer

T = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(T)
sys.path.insert(0, PLOP)

tmp = tempfile.mkdtemp(prefix="plop449-")
os.makedirs(tmp + "/data")
state_file = os.path.join(tmp, "agy_state.json")
probe_log = os.path.join(tmp, "probe_calls.log")


def write_agy_state(five_rem, week_rem, reset_5h, reset_wk, email):
    with open(state_file, "w", encoding="utf-8") as f:
        json.dump({
            "five_rem": five_rem,
            "week_rem": week_rem,
            "reset_5h": reset_5h,
            "reset_wk": reset_wk,
            "email": email,
        }, f)


def iso(t):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))


now = time.time()
r5 = iso(now + 7200)
rw = iso(now + 5 * 86400)
write_agy_state(0.90, 0.60, r5, rw, "first@example.com")

fake_agy = os.path.join(tmp, "agy")
with open(fake_agy, "w", encoding="utf-8") as f:
    f.write("""#!/usr/bin/env python3
import json, os, sys
st = json.load(open(%r, encoding="utf-8"))
a = sys.argv[1:]
if a == ["usage", "--json"]:
    out = {"command": {"data": {"groups": [
        {"name": "Gemini Models", "buckets": [
            {"id": "gemini-5h", "window": "5h", "remaining_fraction": st["five_rem"], "reset_time": st["reset_5h"]},
            {"id": "gemini-weekly", "window": "weekly", "remaining_fraction": st["week_rem"], "reset_time": st["reset_wk"]},
        ]}
    ]}}}
    print(json.dumps(out))
    sys.exit(0)
# TUI 배너 실행(가상 터미널) 기록
with open(%r, "a", encoding="utf-8") as lf:
    lf.write(st["email"] + "\\n")
print(st["email"] + " (Google AI Pro)", flush=True)
""" % (state_file, probe_log))
os.chmod(fake_agy, 0o755)

os.environ.update(
    PLOP_DATA=tmp + "/data",
    PLOP_WORK_DIR=tmp,
    PLOP_RAM_GATE="0",
    PLOP_AGY=fake_agy,
    PLOP_CLAUDE=tmp + "/no-claude",
    PLOP_CODEX=tmp + "/no-codex",
)

import aiusage, engines, store as S  # noqa: E402
from engines import agy as agy_mod  # noqa: E402


def probe_count():
    if not os.path.exists(probe_log):
        return 0
    with open(probe_log, encoding="utf-8") as f:
        return len([l for l in f if l.strip()])


n = 0


def ok(cond, what=""):
    global n
    assert cond, what
    n += 1


st = S.Store(tmp + "/data/plop.db", owner=True)
switches = []
aiusage.ON_SWITCH = lambda name, old_a, new_a: switches.append((name, old_a, new_a))

# 1. 최초 실행(서버 시작 1회): 가상 터미널 확인이 정확히 1회 실행되고 계정이 저장된다
aiusage.refresh(st, force_account=True)
ok(probe_count() == 1, "최초 1회 프로브 예상, 실제=%d" % probe_count())
ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "first@example.com", st.get(aiusage.KV))

# 2. 이후 일반 주기 갱신(사용량 변화 없음 / 소폭 +3%p 변화): 가상 터미널을 다시 띄우지 않고 기존 계정 유지
aiusage.refresh(st)
ok(probe_count() == 1, "변화 없을 때 프로브하면 안 됨, 실제=%d" % probe_count())
ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "first@example.com", "기존 계정 유지")

write_agy_state(0.87, 0.59, r5, rw, "first@example.com")  # 10% -> 13% (+3%p 소폭 증가)
aiusage.refresh(st)
ok(probe_count() == 1, "소폭 변화(+3%%p)에서는 프로브하면 안 됨, 실제=%d" % probe_count())
ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "first@example.com", "소폭 변화 후 계정 유지")

# 3. 사용량 수치가 크게 바뀜(+25%p 급변): 자동으로 가상 터미널 확인을 실행하고 계정 전환 감지
write_agy_state(0.62, 0.59, r5, rw, "second@example.com")  # 13% -> 38% (+25%p)
aiusage.refresh(st)
ok(probe_count() == 2, "사용량 급변(+25%%p) 시 프로브 실행 예상, 실제=%d" % probe_count())
ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "second@example.com", "새 계정 반영")
ok(switches == [("gemini", "first@example.com", "second@example.com")], "계정 전환 콜백 호출: %r" % (switches,))

# 4. 사용량이 줄어든 경우(-10%p 하락): 계정 전환·초기화로 보고 프로브 실행
write_agy_state(0.72, 0.59, r5, rw, "second@example.com")  # 38% -> 28% (-10%p)
aiusage.refresh(st)
ok(probe_count() == 3, "사용량 하락(-10%%p) 시 프로브 실행 예상, 실제=%d" % probe_count())

# 5. 리셋 시각이 크게 바뀐 경우(비율 동일해도 다른 계정일 수 있음): 프로브 실행
write_agy_state(0.72, 0.59, iso(now + 14400), rw, "third@example.com")
aiusage.refresh(st)
ok(probe_count() == 4, "리셋 시각 변경 시 프로브 실행 예상, 실제=%d" % probe_count())
ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "third@example.com", "리셋 시각 변경 후 새 계정 반영")

# 6. 사용량 변화 없어도 수동 새로 고침(force_account=True) 시 프로브 실행
write_agy_state(0.72, 0.59, iso(now + 14400), rw, "fourth@example.com")
aiusage.refresh(st)
ok(probe_count() == 4, "수동 새로 고침 전에는 프로브 안 함")
aiusage.refresh(st, force_account=True)
ok(probe_count() == 5, "수동 새로 고침 시 프로브 실행 예상, 실제=%d" % probe_count())
ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "fourth@example.com", "새로 고침 후 새 계정 반영")

# 7. allow_probe=False 직접 호출 검증
eng = engines.get("gemini")
before = probe_count()
res = agy_mod.active_account(eng, {"command": {"data": {"groups": []}}}, allow_probe=False)
ok(probe_count() == before and res == "", "allow_probe=False 는 가상 터미널을 열지 않는다")

# 8. server.py 의 POST /usage/refresh 및 GET /state?refresh=1 경로 검증
import server as srv  # noqa: E402
srv.STORE = st
srv.WORKER = type("W", (), {
    "status": lambda self: {}, "jobs": lambda self: [], "engines_state": lambda self: {"engines": []},
    "cool": {}, "paused_until": 0, "wake": threading.Event(),
})()
aiusage.ON = True
httpd = ThreadingHTTPServer(("127.0.0.1", 0), srv.H)
port = httpd.server_address[1]
t = threading.Thread(target=httpd.serve_forever, daemon=True)
t.start()
try:
    write_agy_state(0.72, 0.59, iso(now + 14400), rw, "fifth@example.com")
    req = urllib.request.Request(
        "http://127.0.0.1:%d/usage/refresh" % port,
        data=json.dumps({"sync": True}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        body = json.loads(resp.read().decode("utf-8"))
    ok(body.get("ok") is True, body)
    ok(probe_count() == 6, "POST /usage/refresh 시 프로브 실행 예상, 실제=%d" % probe_count())
    ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "fifth@example.com", "POST /usage/refresh 후 새 계정 반영")

    write_agy_state(0.72, 0.59, iso(now + 14400), rw, "sixth@example.com")
    with urllib.request.urlopen("http://127.0.0.1:%d/state?refresh=1" % port, timeout=10) as resp:
        ok(resp.status == 200)
    deadline = time.time() + 5
    while time.time() < deadline and probe_count() < 7:
        time.sleep(0.05)
    ok(probe_count() == 7, "GET /state?refresh=1 시 프로브 실행 예상, 실제=%d" % probe_count())
    ok((st.get(aiusage.KV) or {}).get("gemini", {}).get("account") == "sixth@example.com", "GET /state?refresh=1 후 새 계정 반영")
finally:
    httpd.shutdown()
    httpd.server_close()

print("ok %d" % n)
