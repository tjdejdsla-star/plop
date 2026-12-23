"""묶음 6 시험 (b6-1211): 사이트별 로그인 묶음·playwright 붙이기·네트워크 오류 한 줄·Mac 앱 조작 확인 카드·시뮬레이터 끄기.
진짜 AI·브라우저·시뮬레이터를 띄우지 않는다(PLOP_BROWSER_DRY, 가짜 xcrun). python3 tests/browser_b6_1211_test.py"""
import json, os, stat, subprocess, sys, tempfile, time, urllib.error, urllib.request
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(HERE, "tests"))
from _kit import free_port  # noqa

OK, BAD = 0, []


def check(n, c, i=""):
    global OK
    if c:
        OK += 1
    else:
        BAD.append(n)
        print("실패:", n, str(i)[:600])


S = os.path.realpath(tempfile.mkdtemp(prefix="b6-"))
D = S + "/data"
os.makedirs(D + "/browser")
os.makedirs(S + "/Work")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True},
           "engines": {"claude": {"type": "claude_code", "bin": "/usr/bin/false"}},
           "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude"]}}, open(D + "/config.json", "w"))
port = free_port()
env = dict(os.environ, PLOP_DATA=D, PLOP_CONFIG=D + "/config.json", PLOP_WORK_DIR=S + "/Work", PLOP_SERVER_PORT=str(port), PLOP_ADDONS="0",
           PLOP_SIGNALS="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_AWAKE="0", PLOP_CARDS=HERE + "/tests/cards-test.json",
           PYTHONDONTWRITEBYTECODE="1", PLOP_BROWSER_DRY="1", PLOP_SUPER="0")
B = "http://127.0.0.1:%d" % port


def call(path, body=None):
    req = urllib.request.Request(B + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read().decode() or "{}")
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode() or "{}")


def py(code, extra=None):
    r = subprocess.run([sys.executable, "-c", "import json, preview\n" + code], cwd=HERE, env=dict(env, **(extra or {})),
                       capture_output=True, text=True, timeout=60)
    try:
        return json.loads(r.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return "ERR " + r.stderr[-400:]


log = open(S + "/server.log", "a")
p = subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], cwd=HERE, env=env, stdout=log, stderr=log)
try:
    for _ in range(120):
        try:
            if call("/health")[0] == 200:
                break
        except Exception:
            time.sleep(0.25)
    # 1006·1007 사이트별 로그인 묶음
    json.dump([{"name": "sid", "value": "v1", "domain": ".example.com", "path": "/", "expires": 2e9, "httpOnly": True, "secure": True,
                "sameSite": "Lax"},
               {"name": "other", "value": "x", "domain": "other.org", "path": "/", "expires": -1, "session": True}],
              open(D + "/browser/dry_cookies.json", "w"))
    c, j = call("/browser")
    check("GET /browser sites 빈 목록", c == 200 and j.get("sites") == [], j)
    c, j = call("/browser/save", {"site": "https://www.example.com/login"})
    check("사이트 로그인 저장", c == 200 and j.get("site") == "example.com" and j.get("n") == 1, (c, j))
    sf = D + "/browser/sites/example.com.json"
    check("저장 파일 0600·storageState 꼴", os.path.exists(sf) and stat.S_IMODE(os.stat(sf).st_mode) == 0o600 and
          json.load(open(sf))["cookies"][0]["sameSite"] == "Lax" and json.load(open(sf))["origins"] == [], sf)
    c, j = call("/browser/save", {"site": "nothere.net"})
    check("로그인 없는 사이트 400", c == 400, (c, j))
    c, j = call("/browser/save", {"site": "../etc"})
    check("이상한 사이트 이름 400", c == 400, (c, j))
    c, j = call("/browser")
    check("GET /browser sites 에 보임", c == 200 and [x["site"] for x in j["sites"]] == ["example.com"] and j["sites"][0]["saved_at"] > 0, j)
    got = py("print(json.dumps(preview.gate_mcp({'playwright': {'command': 'npx', 'args': ['-y', '@playwright/mcp@latest', '--headless']}}, {'id': 5})))")
    a = (got.get("playwright") or {}).get("args", []) if isinstance(got, dict) else []
    rf = D + "/browser/run/5.json"
    check("playwright 에 그 일 몫 로그인", "--isolated" in a and "--storage-state" in a and a[a.index("--storage-state") + 1] == rf and
          os.path.exists(rf) and stat.S_IMODE(os.stat(rf).st_mode) == 0o600, got)
    got = py("print(json.dumps(preview.gate_mcp({'chrome-devtools': {'command': 'npx', 'args': []}}, {'id': 5})))")
    check("다른 도구는 그대로", got == {"chrome-devtools": {"command": "npx", "args": []}}, got)
    got = py("print(json.dumps([__import__('workwhere').is_secret(p) for p in [%r, %r]]))" % (sf, S + "/Work/a.txt"))
    check("브라우저 자리는 비밀(트리에 자물쇠)", got == [True, False], got)
    c, j = call("/browser/forget", {"site": "example.com"})
    check("잊기", c == 200 and not os.path.exists(sf) and len(os.listdir(D + "/browser/forgotten")) == 1, (c, j))
    c, j = call("/browser/forget", {"site": "example.com"})
    check("없는 것 잊기 404", c == 404, (c, j))
    got = py("print(json.dumps(preview.gate_mcp({'playwright': {'command': 'npx', 'args': ['--headless']}}, {'id': 6})))")
    check("저장된 로그인 없으면 그대로", got == {"playwright": {"command": "npx", "args": ["--headless"]}}, got)

    # 1008 네트워크 실패도 콘솔 한 줄로
    os.makedirs(D + "/shots/console", exist_ok=True)
    open(D + "/shots/console/9.txt", "w").write("TypeError: x is undefined\n네트워크 404 http://localhost:3000/api/a\n")
    got = py("print(json.dumps(preview.console_line(9)))")
    check("콘솔·네트워크 한 줄", isinstance(got, str) and got.startswith("화면 콘솔·네트워크 오류 2개"), got)
    open(D + "/shots/console/10.txt", "w").write("TypeError: y\n")
    got = py("print(json.dumps(preview.console_line(10)))")
    check("콘솔만이면 예전 말", got == "화면 콘솔 오류 1개: TypeError: y", got)
    r = subprocess.run(["node", "--check", os.path.join(HERE, "tools", "appshot.mjs")], capture_output=True, text=True)
    check("appshot 문법", r.returncode == 0, r.stderr[-300:])

    # 1009 Mac 앱 조작 확인 카드
    FAKE = ("class St:\n"
            "    asks = []; decided = []\n"
            "    def job(self, j): return {'title': '메모 앱 눌러 보기'}\n"
            "    def add_ask(self, kind, title, what, frm, **k): St.asks.append((kind, title, k.get('blocking'), k.get('job_id'))); return len(St.asks)\n"
            "    def decide(self, aid, allow, note=None, status=None): St.decided.append((aid, allow, note))\n"
            "    def wait_ask(self, aid, s): return {'status': ANSWER}\n"
            "class Srv: STORE = St()\n"
            "preview._SRV['srv'] = Srv()\n")
    srvs = "{'computer-use': {'command': 'x'}, 'playwright': {'command': 'npx', 'args': []}}"
    got = py("ANSWER = 'allowed'\n" + FAKE + "a = preview.gate_mcp(%s, {'id': 11}); b = preview.gate_items([{'name': 'macos-control'}], {'id': 11})\n"
             "print(json.dumps([sorted(a), [x['name'] for x in b], St.asks, json.load(open(%r))]))" % (srvs, D + "/macgrant.json"))
    check("허용하면 그 일 동안 켬·카드는 한 번", isinstance(got, list) and got[0] == ["computer-use", "playwright"] and got[1] == ["macos-control"]
          and len(got[2]) == 1 and got[2][0][0] == "Mac에서 직접" and got[2][0][2] is True and got[3].get("11") == "allow", got)
    got = py("ANSWER = 'denied'\n" + FAKE + "a = preview.gate_mcp(%s, {'id': 12}); a2 = preview.gate_mcp(%s, {'id': 12})\n"
             "print(json.dumps([sorted(a), sorted(a2), len(St.asks)]))" % (srvs, srvs))
    check("거절하면 빼고 다시 안 물음", got == [["playwright"], ["playwright"], 1], got)
    got = py("ANSWER = 'allowed'\n" + FAKE + "preview._super = lambda j: True\na = preview.gate_mcp(%s, {'id': 13})\n"
             "print(json.dumps([sorted(a), St.asks[0][2], St.decided[0][2]]))" % srvs)
    check("Super 면 묻지 않고 켬·기록은 Super", isinstance(got, list) and got[0] == ["computer-use", "playwright"] and got[1] is False
          and str(got[2]).startswith("Super"), got)
    got = py("ANSWER = 'allowed'\n" + FAKE + "a = preview.gate_mcp({'playwright': {'command': 'npx', 'args': []}}, {'id': 14})\nprint(json.dumps(len(St.asks)))")
    check("Mac 도구를 안 바라면 카드 없음", got == 0, got)
    got = py("ANSWER = 'allowed'\n" + FAKE + "class R: job_id = 15; prompt = '웹 화면 고치기'\nclass R2: job_id = 16; prompt = '메모 앱을 눌러 보고 확인'\n"
             "print(json.dumps([preview.codex_keep_computer(R), preview.codex_keep_computer(R2), len(St.asks)]))")
    check("Codex: 바랄 때만 카드 뒤 켬", got == [False, True, 1], got)
    got = py("ANSWER = 'allowed'\n" + FAKE + "a = preview.gate_mcp(%s, {'id': 17})\nprint(json.dumps(sorted(a)))" % srvs, {"PLOP_MACASK": "0"})
    check("PLOP_MACASK=0 이면 묻지 않고 뺌", got == ["playwright"], got)

    # 1010 시뮬레이터: 창 없이 켜고, 이 일이 켠 것만 끔
    fx = S + "/xcrun"
    xl = S + "/xcrun.log"
    open(fx, "w").write("#!/bin/bash\necho \"$@\" >> %s\n"
                        "if [ \"$1 $2\" = 'simctl list' ]; then echo '{\"devices\":{\"com.apple.CoreSimulator.SimRuntime.iOS-26-0\":["
                        "{\"name\":\"iPhone 18 Pro\",\"udid\":\"11111111-2222-3333-4444-555555555555\",\"state\":\"Shutdown\"},"
                        "{\"name\":\"iPad Air\",\"udid\":\"66666666-2222-3333-4444-555555555555\",\"state\":\"Booted\"}]}}'; fi\n" % xl)
    os.chmod(fx, 0o755)
    os.makedirs(D + "/sim", exist_ok=True)
    sl = D + "/sim/21.txt"
    sh = os.path.join(HERE, "tools", "simshot.sh")
    r = subprocess.run(["bash", sh, "boot"], env=dict(env, PLOP_XCRUN=fx, PLOP_SIM_LOG=sl), capture_output=True, text=True)
    check("boot: 꺼진 iPhone 켜고 기록", r.stdout.strip() == "11111111-2222-3333-4444-555555555555" and
          open(sl).read().strip() == "11111111-2222-3333-4444-555555555555" and "simctl boot 11111111" in open(xl).read()
          and "Simulator.app" not in open(xl).read() and "create" not in open(xl).read(), (r.stdout, r.stderr))
    r = subprocess.run(["bash", sh, "boot", "iPad Air"], env=dict(env, PLOP_XCRUN=fx, PLOP_SIM_LOG=sl), capture_output=True, text=True)
    check("boot: 이미 켜진 건 기록 안 함", r.stdout.strip().startswith("66666666") and "66666666" not in open(sl).read(), r.stdout)
    r = subprocess.run(["bash", sh, "off", "66666666-2222-3333-4444-555555555555"], env=dict(env, PLOP_XCRUN=fx, PLOP_SIM_LOG=sl),
                       capture_output=True, text=True)
    check("off: 남이 켠 기기는 그대로", "shutdown 66666666" not in open(xl).read() and "그대로" in r.stderr, r.stderr)
    r = subprocess.run(["bash", sh, "shot", "11111111-2222-3333-4444-555555555555", S + "/a.png"], env=dict(env, PLOP_XCRUN=fx),
                       capture_output=True, text=True)
    check("shot: simctl io screenshot", "io 11111111-2222-3333-4444-555555555555 screenshot" in open(xl).read(), r.stderr)
    got = py("print(json.dumps(preview._sim_off(21)))", {"PLOP_XCRUN": fx})
    check("일이 끝나면 이 일이 켠 기기만 끔", got == ["11111111-2222-3333-4444-555555555555"] and
          "simctl shutdown 11111111" in open(xl).read() and os.path.exists(sl + ".done"), got)
    got = py("import ports\nports.LOADED['on'] = True\nclass R: job_id = 22\nprint(json.dumps(ports.env_for(R)))")
    check("일 AI env 에 PLOP_SIM_LOG·PLOP_JOB", isinstance(got, dict) and got.get("PLOP_JOB") == "22" and got.get("PLOP_SIM_LOG") == D + "/sim/22.txt", got)
finally:
    p.terminate()
    try:
        p.wait(10)
    except subprocess.TimeoutExpired:
        p.kill()

print("통과 %d, 실패 %d" % (OK, len(BAD)))
if BAD:
    print("서버 기록:", S + "/server.log")
sys.exit(1 if BAD else 0)
