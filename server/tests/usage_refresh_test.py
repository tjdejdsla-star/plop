#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-451: POST /usage/refresh 쿨다운 해제 + aiusage.refresh() 강제 실행 시험.
임시 폴더와 가짜 CLI 만 쓴다:  HUB_RAM_GATE=0 python3 tests/usage_refresh_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub451-"))
DATA = os.path.join(tmp, "data")
os.makedirs(DATA)
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
now = time.time()


def iso(t):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))


def prog(name, body):
    p = os.path.join(tmp, name)
    with open(p, "w", encoding="utf-8") as f:
        f.write("#!/usr/bin/env python3\nimport json, os, sys\na = sys.argv[1:]\n" + body)
    os.chmod(p, 0o755)
    return p


AGY_LOG = os.path.join(tmp, "agy.calls")
CLAUDE_LOG = os.path.join(tmp, "claude.calls")
AGY_DATA = {"command": {"data": {"groups": [
    {"name": "Gemini Models", "buckets": [
        {"id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.65, "reset_time": iso(now + 5 * 86400)},
        {"id": "gemini-5h", "window": "5h", "remaining_fraction": 0.88, "reset_time": iso(now + 7200)},
    ]}
]}}}
CLAUDE_USAGE = (
    "Current session: 14% used · resets 11pm (Asia/Seoul)\n"
    "Current week (all models): 32% used · resets " + time.strftime("%b ", time.localtime(now + 2 * 86400)) + str(time.localtime(now + 2 * 86400).tm_mday) + " at 1am (Asia/Seoul)\n"  # polish-1210 날짜를 박아 두면 그날이 지나 깨짐
)

fake_agy = prog("agy", (
    "open(%r, 'a').write(' '.join(a) + '\\n')\n"
    "if a == ['usage', '--json']:\n"
    "  print(%r)\n"
) % (AGY_LOG, json.dumps(AGY_DATA)))

fake_claude = prog("claude", (
    "open(%r, 'a').write(' '.join(a) + '\\n')\n"
    "if a == ['auth', 'status']:\n"
    "  print(json.dumps({'planTier': 'max_20x'}))\n"
    "elif '-p' in a:\n"
    "  print(json.dumps({'result': %r}))\n"
) % (CLAUDE_LOG, CLAUDE_USAGE))

# 서버 켜기 전에 쿨다운(engine_cool, model_cool, limit_wait)을 DB 에 넣어 두어 _restore_cool 이 메모리에 올리게 한다
sys.path.insert(0, HUB)
import store as S  # noqa: E402

st_init = S.Store(os.path.join(DATA, "hub.db"), owner=True)
st_init.set("engine_cool", {"claude": now + 3600, "gemini": now + 1800})
st_init.set("model_cool", {"until": {"claude:opus": now + 3600}, "default": {"claude": "opus"}})
st_init.set("limit_wait", {"until": now + 1800})
st_init.db.close()

env = dict(
    os.environ,
    HUB_DATA=DATA,
    HUB_WORK_DIR=tmp,
    HUB_PORT=str(PORT),
    HUB_CLAUDE=fake_claude,
    HUB_AGY=fake_agy,
    HUB_CODEX=os.path.join(tmp, "none"),
    HUB_RAM_GATE="0",
    HUB_PROBE="0",
    HUB_SELF_RESTART="0",
    PYTHONDONTWRITEBYTECODE="1",
)

ok_n = 0


def check(name, cond, extra=""):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name + ((" :: " + str(extra)) if extra and not cond else ""), flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(
        BASE + path,
        data=json.dumps(body).encode("utf-8") if body is not None else None,
        headers={"Content-Type": "application/json"},
        method="POST" if body is not None else "GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, json.loads(r.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        return e.code, json.loads((e.read() or b"{}").decode("utf-8"))


srv = subprocess.Popen([sys.executable, os.path.join(HUB, "server.py")], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
line = srv.stdout.readline()
try:
    check("서버 기동", bool(line) and call("/health")[0] == 200)

    # 1. 호출 전: 쿨다운이 복원돼 있고 사용량은 아직 비어 있음
    code, state0 = call("/state")
    check("초기 상태 조회", code == 200)
    eng0 = {e["name"]: e for e in state0.get("engines") or []}
    check("초기 claude 쿨다운 활성", bool(eng0["claude"].get("cool")), eng0["claude"])
    check("초기 gemini 쿨다운 활성", bool(eng0["gemini"].get("cool")), eng0["gemini"])
    check("초기 claude 모델 쿨다운 활성", "opus" in (eng0["claude"].get("models_cool") or {}), eng0["claude"])
    check("초기 limit 주의 표시", (state0.get("limit") or {}).get("level") == "warn", state0.get("limit"))

    # 2. clear_cooldown=False 로 호출: 사용량만 새로 받고 쿨다운은 유지
    code, r0 = call("/usage/refresh", {"clear_cooldown": False})
    check("clear_cooldown=false 응답 200", code == 200 and r0.get("ok") is True and r0.get("refreshed") is True, r0)
    check("clear_cooldown=false 는 쿨다운 유지", r0["cleared"]["engines"] == [] and r0["cleared"]["models"] == [], r0["cleared"])
    plans0 = {p["ai"]: p for p in (r0.get("usage") or {}).get("plans") or []}
    check("aiusage.refresh() 로 gemini 사용량 갱신", [(w["name"], w["pct"]) for w in plans0["gemini"]["windows"]] == [("5시간", 12), ("이번 주", 35)], plans0["gemini"])
    check("aiusage.refresh() 로 claude 사용량 갱신", r0["usage"].get("five") == 14 and r0["usage"].get("week") == 32, r0["usage"])
    check("실제 agy·claude CLI 호출 확인", os.path.exists(AGY_LOG) and os.path.exists(CLAUDE_LOG))

    # 3. engine="gemini" 로 호출: gemini 쿨다운만 해제되고 claude 는 남음
    code, r1 = call("/usage/refresh", {"engine": "gemini"})
    check("특정 엔진 쿨다운 해제 응답", code == 200 and r1["cleared"]["engines"] == ["gemini"], r1)
    eng1 = {e["name"]: e for e in call("/state")[1].get("engines") or []}
    check("gemini 쿨다운 해제됨", not eng1["gemini"].get("cool"), eng1["gemini"])
    check("claude 쿨다운은 그대로 유지", bool(eng1["claude"].get("cool")), eng1["claude"])

    # 4. 기본 POST /usage/refresh ({}): 남은 모든 쿨다운 해제 + 강제 새로 고침
    code, r2 = call("/usage/refresh", {})
    check("전체 쿨다운 해제·새로 고침 응답 200", code == 200 and r2.get("ok") is True and r2.get("refreshed") is True, r2)
    check("claude 엔진·모델 쿨다운 해제 보고", "claude" in r2["cleared"]["engines"] and "claude:opus" in r2["cleared"]["models"], r2["cleared"])
    state2 = call("/state")[1]
    eng2 = {e["name"]: e for e in state2.get("engines") or []}
    check("모든 엔진 쿨다운 사라짐", not eng2["claude"].get("cool") and not eng2["gemini"].get("cool"), eng2)
    check("모델 쿨다운 사라짐", not eng2["claude"].get("models_cool"), eng2["claude"])
    check("limit 주의 사라짐", not state2.get("limit"), state2.get("limit"))

    # DB kv 상태 확인
    conn = sqlite3.connect(os.path.join(DATA, "hub.db"))
    kv = dict(conn.execute("SELECT k, v FROM kv WHERE k IN ('engine_cool','model_cool','limit_wait')").fetchall())
    conn.close()
    check("DB engine_cool 비워짐", json.loads(kv.get("engine_cool") or "{}") == {}, kv)
    check("DB model_cool.until 비워짐", (json.loads(kv.get("model_cool") or "{}").get("until") or {}) == {}, kv)
    check("DB limit_wait 비워짐", json.loads(kv.get("limit_wait") or "null") is None, kv)

    # 5. 모르는 엔진은 400
    code, r_bad = call("/usage/refresh", {"engine": "no_such_engine"})
    check("모르는 엔진 요청은 400", code == 400, (code, r_bad))

    print("ok %d" % ok_n)
finally:
    srv.terminate()
    try:
        srv.wait(timeout=5)
    except subprocess.TimeoutExpired:
        srv.kill()
