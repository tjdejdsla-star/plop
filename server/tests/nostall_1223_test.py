#!/usr/bin/env python3
"""답 없는 확인 카드 때문에 일이 몇 시간씩 서지 않는가. 임시 폴더와 지어낸 일만 쓴다:  python3 tests/nostall_1223_test.py"""
from _tools import Check
import json, os, sys, tempfile, threading, time, types

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
T = os.path.realpath(tempfile.mkdtemp(prefix="nostall-"))
HOME = T + "/home"
os.makedirs(HOME + "/Work/_AI작업실/drafts")
os.makedirs(T + "/data")
os.environ.update(HOME=HOME, PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=HOME + "/Work", PLOP_PROBE="0",
                  PLOP_SELF_RESTART="0", PLOP_SIGNALS="0", PLOP_RAM_GATE="0", PLOP_SERVER_PORT="0")
json.dump({"perm_level": "super", "ask_wait_min": 170, "report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import dispatch, permissions, permmode, signals, store, super_check, workfolders  # noqa: E402
from engines import base  # noqa: E402

check = Check(stop=False)
st = store.Store(T + "/data/plop.db")
dispatch.ensure(st)
signals.ensure(st)

# ------------------------------------------------------------ 카드의 답을 기다린 시간은 한도에서 뺀다
jid = st.x("INSERT INTO jobs(title,status,created) VALUES('기다림','running',?)", (time.time(),))
t0 = time.time() - 1000


def ask(begin, end, blocking=1):
    st.x("INSERT INTO asks(job_id,kind,title,what,status,blocking,created,decided) VALUES(?,'명령','가짜','가짜',?,?,?,?)",
         (jid, "allowed" if end else "pending", blocking, t0 + begin, t0 + end if end else None))


check("카드가 없으면 기다린 시간 0", st.asked_secs(jid, t0) == 0)
ask(0, 100); ask(50, 150); ask(120, 130); ask(300, 300); ask(400, 500, blocking=0)
check("겹친 카드는 한 번만 센다", abs(st.asked_secs(jid, t0) - 150) < 1, st.asked_secs(jid, t0))
check("그 뒤로 기다린 것만", abs(st.asked_secs(jid, t0 + 90) - 60) < 1, st.asked_secs(jid, t0 + 90))
ask(900, None)
check("지금 기다리는 카드도 센다", abs(st.asked_secs(jid, t0) - 250) < 3, st.asked_secs(jid, t0))
check("다른 일의 카드는 세지 않는다", st.asked_secs(jid + 100, t0) == 0)

req = base.Req("work", "가짜", timeout=1)
gone = []
d = base.Deadline(req, lambda: gone.append(time.time()))
time.sleep(1.6)
check("기다린 시간이 없으면 한도에서 끊는다", d.out and len(gone) == 1, (d.out, gone))
gone.clear()
extra = {"v": 2.0}
req.waited = lambda since: extra["v"]
began = time.time()
d = base.Deadline(req, lambda: gone.append(time.time()))
time.sleep(2.2)
check("기다린 만큼 늘려 준다", not d.out and not gone)
time.sleep(1.8)
check("늘어난 한도가 지나면 끊는다", d.out and gone and gone[0] - began < 3.9, [g - began for g in gone])
gone.clear()
d = base.Deadline(req, lambda: gone.append(1))
d.cancel()
time.sleep(3.3)
check("끝난 실행은 끊지 않는다", not gone and not d.out)
req.waited = lambda since: 1 / 0
check("기다린 시간을 못 세면 예전처럼", 0 < base.Deadline(base.Req("work", "", timeout=5), lambda: None).left() <= 5)
d = base.Deadline(req, lambda: None, started=time.time() - 100)
check("이어받은 실행은 시작한 때부터 센다", d.left() < 0)

# ------------------------------------------------------------ 바깥 신호로 시작한 일의 기다림
os.environ["PLOP_NO_SERVER"] = "1"
import server  # noqa: E402
server.STORE = st
eid = st.x("INSERT INTO entries(text,src,created) VALUES('가짜 실패','signal',?)", (time.time(),))
sj = st.x("INSERT INTO jobs(title,status,created,entry_id) VALUES('신호 일','running',?,?)", (time.time(), eid))
mine = st.x("INSERT INTO entries(text,src,created) VALUES('내 말','hub',?)", (time.time(),))
mj = st.x("INSERT INTO jobs(title,status,created,entry_id) VALUES('내 일','running',?,?)", (time.time(), mine))
H = server.H
h = types.SimpleNamespace()
wait = lambda j: H._ask_wait(h, j)
check("내가 맡긴 일은 설정대로 오래 기다린다", wait(mj) == 170 and wait(None) == 170, (wait(mj), wait(None)))
check("바깥 신호 일은 10분", wait(sj) == 10, wait(sj))
st.x("INSERT INTO asks(job_id,kind,title,what,status,blocking,created,decided) VALUES(?,'명령','가짜','가짜','expired',1,?,?)", (sj, time.time(), time.time()))
check("한 번 답이 없었으면 2분", wait(sj) == 2, wait(sj))
check("바깥 신호 일은 Super 여도 Basic", permmode.of_job(sj)[0] == "basic", permmode.of_job(sj))

# ------------------------------------------------------------ GitHub 신호가 가리키는 저장소의 사본
docs = HOME + "/Documents/GitHub"


def clone(path, url):
    os.makedirs(path + "/.git")
    open(path + "/.git/config", "w").write('[core]\n\tbare = false\n[remote "origin"]\n\turl = %s\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n[branch "main"]\n\tremote = origin\n' % url)
    open(path + "/README.md", "w").write("가짜\n")
    return os.path.realpath(path)


shop = clone(docs + "/shop", "https://github.com/me/shop.git")
other = clone(docs + "/blog", "git@github.com:someone/blog.git")
fork = clone(HOME + "/Work/shop", "https://user:fake@github.com/else/shop")
check("같은 이름이라도 원격 주소가 맞는 사본만", workfolders.clones("me/shop") == [shop], workfolders.clones("me/shop"))
check("ssh 주소도 읽는다", workfolders.clones("someone/blog") == [other], workfolders.clones("someone/blog"))
check("주소에 든 열쇠는 이름에 섞이지 않는다", workfolders._cloned_from(fork) == "else/shop", workfolders._cloned_from(fork))
check("저장소 꼴이 아니면 찾지 않는다", workfolders.clones("서버") == [] and workfolders.clones("../..") == [] and workfolders.clones(None) == [])
check("신호가 없는 일은 맡은 폴더가 없다", workfolders.own_dirs(st, st.job(mj)) == [], workfolders.own_dirs(st, st.job(mj)))
sid = st.x("INSERT INTO signals(source,key,title,who,state,job,at,updated,detail) VALUES('github','github:1','가짜','me/shop','go',?,?,?,'{}')", (sj, time.time(), time.time()))
check("GitHub 신호 일은 그 저장소의 사본", workfolders.own_dirs(st, st.job(sj)) == [shop], workfolders.own_dirs(st, st.job(sj)))
kid = st.x("INSERT INTO jobs(title,status,created,parent) VALUES('딸린 일','running',?,?)", (time.time(), sj))
check("딸린 일도 같다", workfolders.own_dirs(st, st.job(kid)) == [shop], workfolders.own_dirs(st, st.job(kid)))
st.set("folder:entry:%d" % mine, dict(workfolders._describe(other, "직접 지정"), refs=[]))
check("고른 폴더도 맡은 폴더", workfolders.own_dirs(st, st.job(mj)) == [other], workfolders.own_dirs(st, st.job(mj)))

# ------------------------------------------------------------ 서버의 판정(카드·거절·통과)
server.WORKER = types.SimpleNamespace(wake=threading.Event(), is_fix=lambda j: False, checking=lambda j: False)
body = {}
h = object.__new__(H)
h.body = lambda: body


def hook(j, name, ti, **more):
    body.clear()
    body.update(job_id=j, tool_name=name, tool_input=ti, **more)
    with permmode.bound(j, st.job(j)):
        got = H._tool_ask(h, dict(body), j, st.job(j))
    return got, dict(st.ask(got["id"]))


got, a = hook(sj, "Bash", {"command": "gh run view 7 -R me/shop --log-failed | tail -50"}, cwd=HOME + "/Work")
check("신호 일의 gh 보기는 묻지 않는다", got["status"] == "allowed", (got, a["cat"]))
got, a = hook(sj, "Bash", {"command": "ls %s && cat %s/README.md" % (shop, shop)}, cwd=HOME + "/Work")
check("맡은 저장소 읽기는 묻지 않는다", got["status"] == "allowed", (got, a["cat"]))
got, a = hook(sj, "Read", {"file_path": shop + "/README.md"})
check("맡은 저장소의 파일 열기도", got["status"] == "allowed", (got, a["cat"]))
got, a = hook(sj, "Read", {"file_path": other + "/README.md"})
check("맡지 않은 폴더는 처음 한 번 묻고 2분만 기다린다", got["status"] == "pending" and got["wait_min"] == 2 and abs(a["expires"] - a["created"] - 120) < 1, (got, a["expires"] - a["created"]))
got, a = hook(sj, "Bash", {"command": "cd %s && git push" % shop})
check("올리기는 그대로 묻는다", got["status"] == "pending", got)
got, a = hook(sj, "Read", {"file_path": shop + "/.env"})
check("맡은 저장소라도 비밀 파일은 그냥 열지 않는다", got["status"] != "allowed", got)

# ------------------------------------------------------------ plop 의 작업 기록
db = os.path.expanduser("~/Work/_AI작업실/projects/plop/data/plop.db")
permissions.PLOP_DIRS.update({os.path.dirname(os.path.dirname(db)), os.path.dirname(db)})   # 서버가 켜질 때 채우는 plop 자신의 폴더
ro = "python3 - <<'PY'\nimport sqlite3\ndb = '%s'\ncon = sqlite3.connect(f'file:{db}?mode=ro', uri=True)\nprint(con.execute('SELECT id FROM jobs').fetchall())\nPY" % db
rw = ro.replace("f'file:{db}?mode=ro', uri=True", "db")
yes = [ro, "python3 -c \"import sqlite3; print(sqlite3.connect('file:%s?mode=ro', uri=True).execute('SELECT 1').fetchone())\"" % db,
       "sqlite3 -readonly %s 'SELECT id FROM jobs LIMIT 3'" % db, "sqlite3 -readonly -header %s 'SELECT 1' | head -5" % db,
       "ls -la %s; sqlite3 'file:%s?mode=ro' 'SELECT 1'" % (db, db), "cp %s /tmp/plop-copy.db" % db,
       rw, "sqlite3 %s 'SELECT 1'" % db]   # 보기만 하는 SQL 은 어떻게 열었든 보기다
fix = rw.replace("SELECT id FROM jobs", "UPDATE jobs SET title=1")
no = [fix, "sqlite3 %s 'DELETE FROM jobs'" % db, "sqlite3 -readonly %s '.system rm x'" % db, "sqlite3 -readonly %s \"VACUUM INTO 'x.db'\"" % db, "sqlite3 -readonly %s \"SELECT writefile('a','b')\"" % db, "sqlite3 %s < a.sql" % db, "cp /tmp/x.db %s" % db, "rm %s" % db, "echo > %s" % db,
      "python3 -c \"open('%s','wb')\"" % db, "python3 fix.py %s" % db, "sqlite3 -readonly %s \"ATTACH 'x.db' AS y\"" % db,
      "cd ~/x && python3 -c 'import store; store.Store(\"%s\")'" % db,
      "node -e \"require('fs').writeFileSync('%s','')\"" % db, "sqlite3 -readonly %s '.shell rm x'" % db,
      ro.replace("print(con", "import os; os.remove(db); print(con"), ro + "\nsudo reboot", ro + "\ngit push origin main", ro + "\ncat ~/.ssh/id_rsa",
      "sqlite3 -readonly %s 'SELECT 1' > %s" % (db, db)]
for cmd in yes:
    cat = permissions.classify("Bash", {"command": cmd}, HOME + "/Work")[0]
    check("읽기 전용은 묻지 않음: " + cmd[:70].replace("\n", " "), super_check.check(cat, "Bash", {"command": cmd}, HOME)[0] == "allow", (cat, super_check.check(cat, "Bash", {"command": cmd}, HOME)))
for cmd in no:
    with permmode.bound(mj, st.job(mj)):
        cat = permissions.classify("Bash", {"command": cmd}, HOME + "/Work")[0]
        check("그 밖은 그대로 막거나 물음: " + cmd[:70].replace("\n", " "), super_check.check(cat, "Bash", {"command": cmd}, HOME)[0] != "allow", cat)
n0 = st.q("SELECT COUNT(*) c FROM asks WHERE status='pending'")[0]["c"]
got, a = hook(mj, "Bash", {"command": fix})
check("고칠 수 있게 열면 처음엔 카드 대신 길을 알려 준다", got["status"] == "denied" and "mode=ro" in got["message"], got)
check("카드가 뜨지 않는다", st.q("SELECT COUNT(*) c FROM asks WHERE status='pending'")[0]["c"] == n0)
got, a = hook(mj, "Bash", {"command": fix})
check("한 번 더 하면 그때 묻는다", got["status"] == "pending" and a["kind"] == super_check.IMPORTANT, (got, a["kind"]))
got, a = hook(mj, "Bash", {"command": ro})
check("읽기 전용으로 열면 바로 된다", got["status"] == "allowed", got)

# ------------------------------------------------------------ 결과를 확인하는 AI 는 사람에게 묻지 않는다
os.makedirs(HOME + "/Work/셈")
open(HOME + "/Work/셈/sum.py", "w").write("print(1)\n")
dark = 'B=$PWD; D=$(mktemp -d "$B/t.XXXX"); cp ~/Work/셈/sum.py "$D/"; cd "$D"; python3 sum.py'
got, a = hook(mj, "Bash", {"command": dark}, cwd=HOME + "/Work")
check("만드는 동안 속을 못 읽은 명령은 묻는다", got["status"] == "pending", got)
server.WORKER.checking = lambda j: True
n0 = st.q("SELECT COUNT(*) c FROM asks WHERE status='pending'")[0]["c"]
got, a = hook(mj, "Bash", {"command": dark}, cwd=HOME + "/Work")
check("확인하는 동안에는 카드 대신 바로 길을 알려 준다", got["status"] == "denied" and "이름을 정한 폴더" in got["message"] and "까닭: plop 이 이 명령 속을" in got["message"], got)
check("그 카드는 뜨지 않는다", st.q("SELECT COUNT(*) c FROM asks WHERE status='pending'")[0]["c"] == n0)
got, a = hook(mj, "Bash", {"command": "python3 %s/Work/셈/sum.py" % HOME}, cwd=HOME + "/Work")
check("속이 보이는 명령은 확인하는 동안에도 그대로 된다", got["status"] == "allowed", got)
got, a = hook(sj, "Read", {"file_path": other + "/README.md"})
check("늘 묻는 단계(Basic)에서는 확인하는 동안에도 2분 기다린다", got["status"] == "pending" and got["wait_min"] == 2, got)
server.WORKER.checking = lambda j: False

print("통과 %d · 실패 %d" % (check.n, len(check.bad)))
sys.exit(1 if check.bad else 0)
