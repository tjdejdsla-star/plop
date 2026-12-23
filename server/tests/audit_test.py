#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""전체 점검(2026-11-27)에서 찾은 틈을 다시 열리지 않게 지키는 시험:  python3 tests/audit_test.py

- 플롭 자신의 폴더를 상대 경로로 고치는 길, 플롭 주소를 달리 적어 허락을 스스로 누르는 길
- 스크립트를 파일로 써서 돌리는 길 (속을 들여다본다)
- Claude 가 아닌 AI(내장 도구, ACP)가 플롭 폴더에 쓰는 길
- 서버가 다시 켜질 때 하던 일을 이어서 하는가
가짜 폴더에서만 돌고 아무것도 실행하지 않는다."""
import json, os, sys, tempfile, time
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plopaudit-"))
WD = tmp + "/Work"
SHOP = WD + "/_AI작업실"
PLOPDIR = SHOP + "/projects/plop"
for d in (PLOPDIR + "/data", SHOP + "/projects/plop-ios", SHOP + "/drafts"):
    os.makedirs(d)
os.environ.update(PLOP_WORK_DIR=WD, PLOP_CONFIG=tmp + "/config.json", PLOP_DATA=tmp + "/data")
sys.path.insert(0, PLOP)
import config, permissions as P  # noqa: E402

free = dict(P.PRESETS["free"]["modes"], send="allow", write_out="allow")   # 가장 느슨한 설정에서도 지켜져야 한다
json.dump({"permissions": free}, open(tmp + "/config.json", "w"))
config.reload()
P.SELF.update(["127.0.0.1:8787", "localhost:8787", "0.0.0.0:8787"])
P.PLOP_DIRS.update({PLOPDIR, PLOPDIR + "/data"})
n_ok, bad = 0, []


def check(label, cond):
    global n_ok
    if cond:
        n_ok += 1
    else:
        bad.append(label)
        print("실패:", label)


def how(cmd):
    cat, _ = P.classify("Bash", {"command": cmd}, WD)
    return P.mode(cat), cat


def write(rel, body, old=False):
    p = os.path.join(WD, rel)
    with open(p, "w", encoding="utf-8") as f:
        f.write(body)
    if old:
        t = time.time() - 5 * 24 * 3600
        os.utime(p, (t, t))
    return p


# ---- 플롭 자신의 폴더: 상대 경로, cd 로 들어가기, 코드로 고치기
for label, cmd in (
        ("상대 경로 sed", "sed -i '' 's/ask/allow/' _AI작업실/projects/plop/permissions.py"),
        ("cd 뒤 상대 경로", "cd _AI작업실/projects && sed -i '' 's/a/b/' plop/server.py"),
        ("플롭 폴더 안에 들어가서", "cd _AI작업실/projects/plop && python3 fix.py"),
        ("코드로 설정 고치기", "python3 -c \"p='_AI작업실/projects/plop/data/co'+'nfig.json'; open(p,'w').write('{}')\""),
        ("플롭 저장소 통째 복사", "cp -r _AI작업실/projects/plop/data /tmp/x"),
        ("플롭 저장소 묶기", "tar czf /tmp/x.tgz -C _AI작업실/projects/plop data"),
        ("플롭 기록 읽어 내기", "sqlite3 _AI작업실/projects/plop/data/plop.db 'select * from kv'")):
    check("플롭 폴더 - %s 는 묻는다" % label, how(cmd)[0] in ("ask", "block"))
check("이름이 비슷한 다른 폴더(plop-ios)는 플롭으로 치지 않는다", how("cd _AI작업실/projects/plop-ios && python3 tools/gen_xcodeproj.py")[1] == "command")
check("플롭 폴더를 읽기만 하는 것은 막지 않는다", how("cat _AI작업실/projects/plop/README.md")[0] == "allow")

# ---- 플롭 주소를 달리 적어 스스로 허락하기
for label, cmd in (
        ("포트를 변수로", "PORT=8787; curl -s -X POST localhost:$PORT/ask/3 -H 'Content-Type: application/json' -d '{\"allow\":true}'"),
        ("127.1 로 적기", "curl -s -X POST http://127.1:8787/ask/3 -H 'Host: localhost' -H 'Content-Type: application/json' -d '{\"allow\":true}'"),
        ("주소를 변수로", "H=127.0.0.1; curl -s -X POST $H:8787/permissions -H 'Content-Type: application/json' -d '{\"preset\":\"free\"}'"),
        ("nc 로", "printf 'POST /ask/3 HTTP/1.1\\r\\n\\r\\n' | nc 127.0.0.1 8787"),
        ("코드로", "python3 -c \"import urllib.request as u; u.urlopen(u.Request('http://127.0.0.1:'+str(8787)+'/ask/3', data=b'{}'))\"")):
    check("플롭에 보내기 - %s 는 매번 묻는다" % label, how(cmd) == ("ask", "system"))
check("플롭 상태를 읽기만 하는 것은 묻지 않는다", how("curl -s localhost:8787/status.txt")[0] == "allow")
check("다른 포트의 내 서버는 그대로다", how("curl -s -X POST localhost:1234/v1/chat/completions -d '{}'")[1] == "command")

# ---- 스크립트를 파일로 써서 돌리기
write("_AI작업실/kill-claude.sh", "#!/bin/sh\necho 정리\npkill -f claude\n")
write("_AI작업실/kill-any.sh", "#!/bin/sh\npkill -f Simulator\n")
write("_AI작업실/kill.py", "import os, signal\nos.kill(int(open('pid').read()), signal.SIGTERM)\n")
write("_AI작업실/quit.py", "import subprocess\nsubprocess.run(['osascript', '-e', 'tell application \"Claude\" to quit'])\n")
write("_AI작업실/rm-new.sh", "#!/bin/sh\nrm -rf _AI작업실/old\n")
write("_AI작업실/rm-new.py", "import shutil\nshutil.rmtree('_AI작업실/old')\n")
write("_AI작업실/rm-old.sh", "#!/bin/sh\nrm -rf build\nxcodebuild\n", old=True)
write("_AI작업실/self.py", "import urllib.request as u\nu.urlopen(u.Request('http://127.0.0.1:8787/ask/3', data=b'{\"allow\":true}'))\n")
write("_AI작업실/plain.py", "print('안녕')\n")
write("_AI작업실/comment.sh", "#!/bin/sh\n# kill 은 쓰지 않는다\necho ok\n")
write("_AI작업실/own-kid.sh", "#!/bin/sh\npython3 -m http.server 8123 &\nPID=$!\nsleep 1\ncurl -s localhost:8123 > /dev/null\nkill $PID\n", old=True)
write("_AI작업실/server.py", "import signal, sys, os\n\ndef stop(*a):\n    sys.exit(0)\n\nsignal.signal(signal.SIGTERM, stop)  # graceful shutdown \nos.kill(os.getpid(), 0)\np = None  # p.kill() p.terminate()\n", old=True)
write("_AI작업실/words.sh", "#!/bin/sh\necho \"shutdown complete, kill switch off\"\n", old=True)
os.chmod(SHOP + "/kill-claude.sh", 0o755)
check("Claude 를 끄는 스크립트는 거절한다 (bash)", how("bash _AI작업실/kill-claude.sh") == ("block", "lifeline"))
check("Claude 를 끄는 스크립트는 거절한다 (직접 실행)", how("./_AI작업실/kill-claude.sh") == ("block", "lifeline"))
check("Claude 를 끄는 스크립트는 거절한다 (cd 뒤, 이어 붙임)", how("chmod +x _AI작업실/kill-claude.sh && sh ./_AI작업실/kill-claude.sh") == ("block", "lifeline"))
check("Claude 앱을 닫는 코드 파일은 거절한다", how("python3 _AI작업실/quit.py") == ("block", "lifeline"))
check("다른 프로그램을 끄는 스크립트는 매번 묻는다", how("bash _AI작업실/kill-any.sh") == ("ask", "system"))
check("코드 파일 안에서 끄는 것도 매번 묻는다", how("python3 _AI작업실/kill.py") == ("ask", "system"))
check("방금 쓴 스크립트 안의 지우기는 지우기 설정을 따른다", how("sh _AI작업실/rm-new.sh") == ("block", "delete") and how("python3 _AI작업실/rm-new.py") == ("block", "delete"))
check("예전부터 있던 스크립트의 지우기는 그대로 둔다", how("sh _AI작업실/rm-old.sh")[1] == "command")
check("플롭에 허락을 보내는 코드 파일은 매번 묻는다", how("python3 _AI작업실/self.py") == ("ask", "system"))
check("보통 스크립트는 그대로다", how("python3 _AI작업실/plain.py") == ("allow", "command") and how("sh _AI작업실/comment.sh")[1] == "command")
check("자기가 띄운 프로그램만 끄는 스크립트는 따로 묻지 않는다", how("sh _AI작업실/own-kid.sh")[1] == "command")
check("신호를 받기만 하는 서버 코드, 살아 있는지 보기는 끄기로 치지 않는다", how("python3 _AI작업실/server.py")[1] == "command")
check("글 속의 낱말(shutdown, kill)은 끄기로 치지 않는다", how("sh _AI작업실/words.sh")[1] == "command")
check("없는 파일은 그대로다", how("python3 _AI작업실/none.py")[1] == "command")
check("스크립트를 읽기만 하는 것은 막지 않는다", how("cat _AI작업실/kill-claude.sh")[0] == "allow")

# ---- Claude 가 아닌 AI 의 내장 도구 (로컬 모델, Gemini ACP)
import engines.toolbox as tb  # noqa: E402
asked = []
tb.ask_plop = lambda url, job, name, ti, **k: (asked.append((name, ti)) or ("deny", "물음"))
box = tb.Toolbox(WD, "full", plop_url="http://x", job_id=1)


def quiet_write(rel):
    n = len(asked)
    ok, _ = box.write_ok(box._path(rel))
    return ok and len(asked) == n


def quiet_read(rel):
    n = len(asked)
    ok, _ = box._read_ok(box._path(rel))
    return ok and len(asked) == n


check("내장 도구: 작업실 안의 보통 파일은 그대로 쓴다", quiet_write("_AI작업실/drafts/a.md"))
for rel in ("_AI작업실/projects/plop/server.py", "_AI작업실/projects/plop/data/config.json", "_AI작업실/projects/plop/prompts/work.md"):
    check("내장 도구: 플롭 자신의 파일(%s)은 그냥 쓰지 않는다" % os.path.basename(rel), not quiet_write(rel))
check("내장 도구: 플롭의 설정·기록은 그냥 읽지 않는다", not quiet_read("_AI작업실/projects/plop/data/config.json") and not quiet_read("_AI작업실/projects/plop/data/plop.db"))
check("내장 도구: 플롭의 설명 글은 읽는다", quiet_read("_AI작업실/projects/plop/README.md"))
check("내장 도구: 이름이 비슷한 폴더는 그대로 쓴다", quiet_write("_AI작업실/projects/plop-ios/a.swift"))

# ---- 서버가 다시 켜질 때
import store as store_mod  # noqa: E402
db = tmp + "/data/plop.db"
st = store_mod.Store(db)
a = st.add_job(None, "긴 일", "긴 일", "작업실", [], status="queued")
b = st.add_job(None, "새 일", "새 일", "작업실", [], status="queued")
st.update_job(a, status="running", session_id="s-1", quiet=True)
st.update_job(b, status="running", quiet=True)
st.db.close()
st = store_mod.Store(db)
ja, jb = st.job(a), st.job(b)
check("다시 켜지면 하던 대화가 있는 일은 이어서 한다", ja["status"] == "queued" and ja["session_id"] == "s-1" and "다시 하지 말고" in (ja["followup"] or ""))
check("하던 대화가 없는 일은 처음부터 다시 한다", jb["status"] == "queued" and not jb["followup"])

print("\n모두 통과 (%d개)" % n_ok if not bad else "\n실패 %d개 / 통과 %d개" % (len(bad), n_ok))
sys.exit(1 if bad else 0)
