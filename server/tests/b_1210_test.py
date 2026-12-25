#!/usr/bin/env python3
"""b-1210 시험: /health features(b1), 보고 있으면 푸시 안 함(b2 presence), 작업 자리 준비 파일 plop.json(b3).
python3 tests/b_1210_test.py"""
import http.client, json, os, socket, subprocess, sys, tempfile, time
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="b1210-")
DATA = os.path.join(TMP, "data")
os.makedirs(DATA)
json.dump({"engines": {}, "roles": {}}, open(os.path.join(DATA, "config.json"), "w"))
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=os.path.join(DATA, "config.json"), PLOP_SIGNALS="0", PLOP_LOCKWATCH="0")
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
bad = 0


def check(name, cond, extra=None):
    global bad
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or extra is None else "  %r" % (extra,)), flush=True)
    bad += 0 if cond else 1


print("1. 보고 있음(presence)")
import presence
now = time.time()
check("기척 없으면 안 보고 있음", not presence.watching(now))
presence.note("iphone", True, 3, "ios", now=now - 10)
check("10초 전 보이는 기척이면 보고 있음", presence.watching(now))
check("60초 넘으면 안 보고 있음", not presence.watching(now + 61))
presence.note("iphone", False, None, "ios", now=now)
check("앱을 내리면(visible false) 안 보고 있음", not presence.watching(now))
presence.note("mac", True, None, "mac", now=now)
lst = presence.listing(now)
check("목록에 기기 둘", len(lst["devices"]) == 2 and lst["watching"], lst)

print("2. 보고 있으면 푸시 대신 앱 안 알림만")
from channels import apns
src = open(os.path.join(PLOP, "channels", "apns.py"), encoding="utf-8").read()
check("apns.plan 이 presence 를 본다", "presence.watching(now" in src)   # tests-1211: mac_away 를 함께 넘김
P = apns.Push() if hasattr(apns, "Push") else None
if P is not None:
    P.idle_fn = lambda: 5   # tests-1211: Mac 을 쓰는 중(자리 비움이면 Mac 앱 기척은 세지 않음, notify1)
    P.badge = lambda: None
    check("보고 있는 동안 내 차례 알림도 푸시 안 함", P.plan("ask", "시험", "", {"level": 1, "id": 1}, now) is None)
    P._idle = (0, 0)
    P.idle_fn = lambda: 999
    presence.note("iphone", False, None, "ios", now=now)
    check("Mac 앱 창만 열고 자리 비우면 폰으로 감(notify1)", P.plan("ask", "시험", "", {"level": 1, "id": 1}, now) is not None)
    presence.note("mac", False, None, "mac", now=now)
    presence.note("iphone", False, None, "ios", now=now)
    n = P.plan("ask", "시험", "", {"level": 1, "id": 1}, now)
    check("아무도 안 보면 예전처럼 푸시", n is not None and n["payload"]["aps"]["alert"]["title"] == "내 차례예요", n)
else:
    print("  (APNs 틀 이름이 달라 푸시 판단은 건너뜀)")

print("3. 작업 자리 준비 파일(plop.json)")
import worksite
repo = os.path.join(TMP, "repo")
os.makedirs(os.path.join(repo, "node_modules", "x"))
open(os.path.join(repo, "node_modules", "x", "i.js"), "w").write("1")
open(os.path.join(repo, ".gitignore"), "w").write("node_modules/\n")
open(os.path.join(repo, "a.txt"), "w").write("a")
json.dump({"setup": "echo 준비됨 > ready.txt", "share": ["node_modules", "../etc"], "policy": "run"}, open(os.path.join(repo, "plop.json"), "w"))
g = lambda *a: subprocess.run(["git", "-C", repo] + list(a), capture_output=True, text=True)
g("init", "-q"); g("config", "user.email", "t@t"); g("config", "user.name", "t")
g("add", "-A"); g("commit", "-qm", "첫")
os.environ["PLOP_SITE_ROOT"] = os.path.join(TMP, "sites")
worksite.root = lambda: os.path.join(TMP, "sites")
import siteopts
check("저장소 plop.json 만으로는 run 이 아니라 묻기", (siteopts.setup_spec(repo, json.load(open(os.path.join(repo, "plop.json")))) or {}).get("policy") == "ask")
siteopts.save_rules("시험", {"dir": repo, "setup": ["echo 준비됨 > ready.txt"], "policy": "run"})   # 내 쪽 규칙이 같은 명령을 허락
r = worksite.open_site(repo, 7, "시험", data=DATA)
check("자리를 연다", not r.get("error") and os.path.isdir(r.get("dir") or ""), r)
site = r.get("dir") or ""
pr = r.get("prep") or {}
check("함께 쓸 폴더는 원본에 이음", os.path.islink(os.path.join(site, "node_modules")) and pr.get("shared") == ["node_modules"], pr)
check("밖으로 나가는 경로(../)는 안 잇음", not os.path.lexists(os.path.join(TMP, "etc")))
check("policy run 이면 준비 명령을 돌림", os.path.exists(os.path.join(site, "ready.txt")) and pr.get("rc") == 0, pr)
st = subprocess.run(["git", "-C", site, "status", "--porcelain"], capture_output=True, text=True).stdout
check("이은 폴더는 git 이 모름(커밋에 안 들어감)", "node_modules" not in st, st)
check("일 AI 에게 보이는 한 줄", "plop 이 돌렸어요" in worksite.prep_line(pr) and "node_modules" in worksite.prep_line(pr))
check("ask 면 AI 에게 돌리라고 알림", "한 번 돌려요" in worksite.prep_line({"setup": "npm ci", "policy": "ask"}))
check("skip 이면 아무 말 없음", worksite.prep_line({"setup": "npm ci", "policy": "skip"}) == "")
check("plop.json 없으면 None", worksite._prepare(TMP, TMP) is None)

print("4. /health 에 features")
s = socket.socket(); s.bind(("127.0.0.1", 0)); PORT = s.getsockname()[1]; s.close()
D2 = os.path.join(TMP, "srv")
os.makedirs(D2)
json.dump({"engines": {}, "roles": {}, "app": {"min_app": "202612100000"}}, open(os.path.join(D2, "config.json"), "w"))
env = dict(os.environ, PLOP_DATA=D2, PLOP_CONFIG=os.path.join(D2, "config.json"), PLOP_WORK_DIR=os.path.join(TMP, "work"), PLOP_SERVER_PORT=str(PORT))
p = subprocess.Popen([sys.executable, "-B", os.path.join(PLOP, "server.py")], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
try:
    p.stdout.readline()
    c = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    c.request("GET", "/health")
    h = json.loads(c.getresponse().read())
    f = h.get("features") or {}
    check("features 에 붙은 기능과 판", f.get("flow") == 3 and f.get("presence") == 1 and f.get("pace") == 1, f)
    check("min_app 은 설정 값", h.get("min_app") == "202612100000", h.get("min_app"))
    check("어느 컴퓨터의 plop 인지", (h.get("computer") or {}).get("name") and h["computer"]["os"] == "mac", h.get("computer"))
    from selfupdate import current
    check("서버와 설치판의 기본 버전 일치", h.get("version") == current().split("-")[0], h.get("version"))
    check("판은 1.21.0", h.get("version") == "1.21.0", h.get("version"))
    c.request("POST", "/presence", body=json.dumps({"device": "t", "visible": True}).encode(), headers={"Content-Type": "application/json"})
    r = json.loads(c.getresponse().read())
    check("POST /presence", r.get("ok") and r.get("watching"), r)
finally:
    p.terminate()
    p.wait(10)

print("\n모두 통과" if not bad else "\n실패 %d개" % bad)
sys.exit(1 if bad else 0)
