#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""backup-1211: 통째 백업(231·233). 임시 폴더만 쓴다: python3 tests/backup1_1211_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, types, zipfile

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


T = os.path.realpath(tempfile.mkdtemp(prefix="backup1211-"))
D = T + "/data"
os.makedirs(D + "/secrets")
os.makedirs(D + "/memory/프로젝트")
os.makedirs(D + "/addons/school-meeting")
os.makedirs(D + "/addons/.trash/old")
os.makedirs(D + "/drops/2026-12-11")
os.makedirs(D + "/run/77")
os.makedirs(D + "/link")
os.environ.update(HUB_DATA=D, HUB_CONFIG=D + "/config.json", HOME=T + "/home")
os.makedirs(T + "/home/.Trash")
json.dump({"ram_gate": False, "apns": {"team_id": "ABCDE12345"}, "telegram": {"bot_token": "123:abc", "chat": 5},
           "openai_api_key": "sk-proj-aaaaaaaa", "notify": {"quiet": "23:00-07:00"}, "work_dir": "/Users/x/plop",
           "keep": "ghp_" + "a" * 36, "hash": "b3" * 24, "tools": ["mcp__claude_ai_Google_Calendar__list_events_and_more_x1"]}, open(D + "/config.json", "w"))
open(D + "/secrets/AuthKey_X.p8", "w").write("PRIVATE")
open(D + "/access-token.txt", "w").write("TOKEN")
open(D + "/push-devices.json", "w").write('{"devices": [{"token": "ab"}]}')
open(D + "/link/keys.json", "w").write("{}")
open(D + "/run/77/out.txt", "w").write("찌꺼기")
open(D + "/memory/나.md", "w").write("# 나\n- 무채색 좋아함\n")
open(D + "/memory/프로젝트/정원.md", "w").write("정원 메모")
json.dump({"name": "주간회의 정리", "kind": "addon", "when": "매주 월"}, open(D + "/addons/school-meeting/addon.json", "w"), ensure_ascii=False)
open(D + "/addons/school-meeting/prompt.md", "w").write("정리해 줘")
open(D + "/addons/.trash/old/addon.json", "w").write("{}")
open(D + "/drops/2026-12-11/사진.jpg", "wb").write(b"\xff\xd8x")
open(D + "/memory/나.md.bak-x", "w").write("옛")
import config  # noqa: E402
config.reload()
import store, backup  # noqa: E402
st = store.Store(D + "/hub.db")
st.x("CREATE TABLE IF NOT EXISTS sched(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, att TEXT, want TEXT, kind TEXT DEFAULT 'run', rule TEXT, say TEXT, next REAL, status TEXT DEFAULT 'on', src TEXT, created REAL, last REAL, last_note TEXT, last_ref TEXT, runs INTEGER DEFAULT 0, updated REAL)")
st.x("INSERT INTO sched(text,rule,say,status,src,created) VALUES('하루 정리','{}','매일 밤 9시','on','plop',?)", (time.time(),))
st.x("INSERT INTO sched(text,rule,say,status,src,created) VALUES('주간 리포트','{}','매주 월 8시','on','me',?)", (time.time(),))
jid = st.add_job(None, "백업 시험 일", "백업 시험 일", "plop", [], status="done")

print("1. 만들기")
out = backup.make("손으로", D)
p = os.path.join(D, "backups", out["name"])
check("압축이 생김", out["ok"] and os.path.isfile(p) and backup.NAME_RE.match(out["name"]), out)
z = zipfile.ZipFile(p)
names = z.namelist()
check("hub.db·설정·기억·내 기능·보낸 파일·읽을거리", all(n in names for n in ("hub.db", "config.json", "memory/나.md", "memory/프로젝트/정원.md",
      "addons/school-meeting/addon.json", "addons/school-meeting/prompt.md", "drops/2026-12-11/사진.jpg", "예약.json", "내기능.json", "읽어보기.txt")), names)
check("비밀·찌꺼기는 없음", not any(n.startswith(("secrets/", "run/", "link/")) or n in ("access-token.txt", "push-devices.json") for n in names), names)
check("숨은 폴더(.trash)·.bak 없음", not any(".trash" in n or ".bak" in n for n in names), names)
cfg = json.loads(z.read("config.json"))
check("설정 비밀 값은 (뺌)", cfg["telegram"]["bot_token"] == "(뺌)" and cfg["openai_api_key"] == "(뺌)" and cfg["keep"] == "(뺌)" and cfg["hash"] == "(뺌)", cfg)
check("보통 값은 그대로", cfg["telegram"]["chat"] == 5 and cfg["notify"]["quiet"] == "23:00-07:00" and cfg["work_dir"] == "/Users/x/plop" and cfg["tools"][0].startswith("mcp__") and cfg["apns"]["team_id"] == "ABCDE12345", cfg)
tmpdb = T + "/check.db"
open(tmpdb, "wb").write(z.read("hub.db"))
c = sqlite3.connect(tmpdb)
check("hub.db 안 일이 온전", c.execute("SELECT title FROM jobs WHERE id=?", (jid,)).fetchone()[0] == "백업 시험 일")
c.close()
sch = json.loads(z.read("예약.json"))
check("예약.json 에 예약 둘(233)", [s["say"] for s in sch] == ["매일 밤 9시", "매주 월 8시"], sch)
ads = json.loads(z.read("내기능.json"))
check("내기능.json 에 내 기능(233)", ads == [{"id": "school-meeting", "name": "주간회의 정리", "kind": "addon", "off": False, "when": "매주 월"}], ads)
check("읽어보기에 까닭·되살리는 법", "손으로" in z.read("읽어보기.txt").decode() and "되살리는 법" in z.read("읽어보기.txt").decode())
check("parts 요약", out["parts"]["예약"] == 2 and out["parts"]["내 기능"] == 1 and out["parts"]["memory/"] == 2, out["parts"])
check("임시 폴더 안 남음", [x for x in os.listdir(D + "/backups") if x.startswith("plop-backup-")] == [])

print("2. 목록·오래된 것 정리")
for i in range(6):
    backup.make("자동 %d" % i, D, now=time.time() + 10 + i)   # 이름은 앞날이지만 만든 차례는 뒤
lst = backup.listing(D)
check("최근 5개만", len(lst["items"]) == 5 and lst["keep"] == 5, lst)
check("만든 차례로 새것이 위, 까닭 기록", lst["items"][0]["why"] == "자동 5" and lst["items"][4]["why"] == "자동 1", lst["items"])
check("밀려난 것은 지우지 않고 휴지통으로", len([x for x in os.listdir(T + "/home/.Trash") if x.startswith("plop-백업-")]) == 2, os.listdir(T + "/home/.Trash"))

print("3. 주소")


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class H:
    sent = None

    def __init__(self, b=None):
        self._b = b or {}

    def body(self, *a, **k):
        return self._b

    def _send_file_range(self, path, ctype, csp=None, cache="no-store", attachment_name=None):
        H.sent = (path, ctype, attachment_name)


srv = types.SimpleNamespace(ROUTES=[], Bad=Bad)
check("붙이기", backup.install(srv))
R = {(r[0], r[1]): r[2] for r in srv.ROUTES}


def call(path, method, h, *g):
    try:
        return 200, R[(path, method)](h, {}, *g)
    except Bad as e:
        return e.code, e.msg


c, out = call(r"/backup", "POST", H({"why": "설정에서"}))
check("POST /backup", c == 200 and out["why"] == "설정에서", (c, out))
c, lst = call(r"/backup", "GET", H())
check("GET /backup", c == 200 and lst["items"][0]["name"] == out["name"] and lst["busy"] is False, lst)
from urllib.parse import quote  # noqa: E402
c, _ = call(r"/backup/([^/]+)", "GET", H(), quote(out["name"]))
check("내려받기(주소에 한글 이름이 인코딩돼 와도)", c == 200 and H.sent[1] == "application/zip" and H.sent[2] == out["name"], H.sent)
c, msg = call(r"/backup/([^/]+)", "GET", H(), "..%2Fconfig.json")
check("다른 파일은 404", c == 404, (c, msg))
backup._busy["on"] = True
c, msg = call(r"/backup", "POST", H())
check("만드는 중이면 409", c == 409, (c, msg))
backup._busy["on"] = False

print("4. 줄 명령(설치하기가 새 판 전에)")
r = subprocess.run([sys.executable, os.path.join(HERE, "backup.py"), "--why", "새 판으로 바꾸기 전"], env=dict(os.environ, HUB_DATA=D),
                   capture_output=True, text=True, timeout=120)
check("줄 명령으로 백업", r.returncode == 0 and "백업을 남겼어요" in r.stdout, (r.stdout, r.stderr))
check("까닭 기록", backup.listing(D)["items"][0]["why"] == "새 판으로 바꾸기 전")
E = T + "/empty"
os.makedirs(E)
r = subprocess.run([sys.executable, os.path.join(HERE, "backup.py")], env=dict(os.environ, HUB_DATA=E), capture_output=True, text=True, timeout=60)
check("자료가 없으면 건너뜀(설치는 이어 감)", r.returncode == 0 and "건너뛰었어요" in r.stdout, r.stdout)
inst = open(os.path.join(HERE, "tools/install/install.command"), encoding="utf-8").read()
check("설치하기가 rsync 전에 backup.py 를 부름", "backup.py\" --why" in inst and inst.index("backup.py\" --why") < inst.index("/usr/bin/rsync -a --delete"))
r = subprocess.run(["/bin/bash", "-n", os.path.join(HERE, "tools/install/install.command")], capture_output=True, text=True)
check("설치하기 bash 문법", r.returncode == 0, r.stderr)
print("통과 %d" % ok_n)
