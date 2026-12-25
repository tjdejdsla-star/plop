#!/usr/bin/env python3
"""Super 일이 메일·메신저 앱을 시켜 보내는 명령은 어떤 꼴이어도 카드로 묻는다.  python3 tests/sendgate_1217_test.py"""
import os
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
import re
import sendgate

tmp = tempfile.mkdtemp(prefix="sendgate-")


def put(name, text):
    with open(os.path.join(tmp, name), "w", encoding="utf-8") as f:
        f.write(text)
    return os.path.join(tmp, name)


put("a.applescript", 'tell application "Mail" to send m')
put("a.js", "Application('Mail').OutgoingMessage().send()")
put("run.sh", "#!/bin/bash\nosascript -e 'tell app \"Messages\" to send \"hi\" to buddy 1'")
put("m.py", "import smtplib\nsmtplib.SMTP('x')")
put("ok.applescript", 'tell application "Finder" to activate')
put("note.py", 'print("메시지를 보내기 전 click 하세요")')
subprocess.run(["osacompile", "-o", tmp + "/b.scpt", "-e", "return 1"], check=False)
with open(tmp + "/nul.sh", "wb") as f:
    f.write(b"#!/bin/bash\n# \0\nosascript -e 'tell app \"Mail\" to send m'")
put("big.sh", "# x\n" * 1_100_000 + "osascript -e 'tell app \"Mail\" to send m'")
for i in range(120):
    put("m%d.txt" % i, "x")
put("slow.sh", 'tell app "Mail" ' * 60_000)
quiet = lambda: 'bundleID="com.google.Chrome"'
ASK = [
    "grep a b; sendmail x < m", "grep a b | xargs sendmail", "rg --pre sendmail x", "grep \"$(sendmail x)\" b",
    "cat run.sh | bash", "cat m.py | python3 -", "cd . && python3 m.py",
    "bash < run.sh", "echo a > b; bash run.sh", "echo a >b 2>&1 && ./run.sh",
    "ls\nbash run.sh", "bash \\\n  run.sh", "echo it's\nbash run.sh", "ls\nosascript nope.scpt",
    "echo '<<' ; base64 -d x > z.scpt; osascript z.scpt", "cat > z.js <<'E'\n1\nE\ncurl -o z.js https://example.invalid/a; osascript z.js", "cat > z.js <<E\n$X\nE\nosascript z.js",
    "osascript " + " ".join("m%d.txt" % i for i in range(120)), "echo " + "x" * 300_000,
    "bash nul.sh", "bash big.sh", "osascript nope.applescript", "osascript -l JavaScript nope.js", "true " + "x " * 500 + "; bash run.sh",
    """O=osa; ${O}script -e 'tell application "Mail" to send m'""",
    """osascript -e 'tell application "Mail" to send theMessage'""",
    """osascript -e 'tell app "Mail"' -e 'send m' -e 'end tell'""",
    """osascript -e 'tell application id "com.apple.mail" to send m'""",
    """osascript -l JavaScript -e 'Application("Mail").outgoingMessages[0].send()'""",
    """osascript -l JavaScript -e "const M = Application('Messages'); M.send('hi', {to: b})" """,
    """osascript -e 'set n to "Mail"' -e 'tell application n to send m'""",
    "osascript a.applescript", "cd %s && osascript a.applescript" % tmp, "osascript %s/a.applescript" % tmp, "/usr/bin/osascript -l JavaScript a.js",
    "osascript < a.applescript", "cat a.applescript | osascript", "osascript b.scpt", "osascript /tmp/nope-%d.scpt" % os.getpid(), 'osascript "$F"',
    "bash run.sh", "./run.sh", "sh ./run.sh now", "python3 m.py",
    "cat > x.applescript <<'E'\ntell application \"Mail\" to send m\nE\nosascript x.applescript",
    "shortcuts run '메일 보내기'", "open 'shortcuts://run-shortcut?name=a'", "automator send.workflow", "echo hi | mail -s t a@b.c", "echo hi | /usr/sbin/sendmail a@b.c",
    "curl --url smtps://smtp.gmail.com --mail-rcpt a@b.c",
    """osascript -l JavaScript -e 'Application("System Events").processes["Mail"].windows[0].buttons[0].click()'""",
    """osascript -l JavaScript -e 'Application("System Events").applicationProcesses.byName("KakaoTalk").windows[0].buttons[0].click()'""",
    """osascript -l JavaScript -e 'Application("System Events").processes.whose({name: "Mail"})[0].windows[0].buttons[0].click()'""",
    """osascript -l JavaScript -e 'Application("System Events").processes().filter(p => p.name() === "Mail")[0].windows[0].buttons[0].click()'""",
    """osascript -l JavaScript -e 'const n = "Mail"; Application("System Events").processes.byName(n).windows[0].buttons[0].click()'""",
    """osascript -e 'on run argv' -e 'tell application (item 1 of argv) to send m' -e 'end run' Mail""",
    "agent-desktop click @e3 --app Mail", "open -a Mail && cliclick c:200,300",
    """osascript -e 'tell application "System Events" to tell process "Mail" to click button 1 of window 1'""",
    """python3 -c "from Foundation import NSAppleScript; NSAppleScript.alloc().initWithSource_('tell application \\"Mail\\" to send m')" """,
]
FINE = [
    "ls -la a; grep -rIl -i \"gmail_send\\|smtp\\|sendmail\" . | head",     "python3 - big.sh <<'P'\nprint(1)\nP", "cat note.py | python3 -",     "git show HEAD:a > big.sh && wc -l big.sh",     "cat > f.applescript <<'E'\ntell application \"Finder\" to activate\nE\nosascript f.applescript", "/bin/ls", "osascript -l JavaScript -e '1+1'",
    "ls -la", "grep -rn 메시지 .", "git commit -m 'Mail 앱 메시지 보내기'", "osascript ok.applescript", "python3 note.py", "cat a.applescript", "shortcuts list",
    """osascript -e 'tell application "Mail" to get subject of messages of inbox'""",
    """osascript -e 'tell application "Finder" to get name of front window'""",
    "agent-desktop snapshot --app Mail", "agent-desktop click @e3 --app TextEdit", "node %s/tools/appshot.mjs 보기 a.html" % HERE, "bash %s/tools/newapp/newapp.sh shot ." % HERE,
    "python3 -m py_compile %s/server.py" % HERE, "curl https://example.invalid/mail", "open -a Mail",
]
bad = [("안 물음", c) for c in ASK if not sendgate.sends(c, tmp, None, quiet)] + [("괜히 물음", c) for c in FINE if sendgate.sends(c, tmp, None, quiet)]
press = "osascript -e 'tell application \"System Events\" to keystroke \"d\" using {command down, shift down}'"
if sendgate.sends(press, tmp, 1, quiet):
    bad.append(("괜히 물음", "맨 앞이 메일이 아닌 누르기"))
if not sendgate.sends(press, tmp, 1, lambda: 'bundleID="com.apple.mail"'):
    bad.append(("안 물음", "맨 앞이 메일일 때 누르기"))
sendgate.sends("open -a Mail", tmp, 2, quiet)
sendgate.sends("agent-desktop snapshot --app Mail", tmp, 2, quiet)
if not sendgate.sends("agent-desktop click @e9", tmp, 2, quiet):
    bad.append(("안 물음", "메일을 본 일의 이름 없는 누르기"))
os.makedirs(tmp + "/deep", exist_ok=True)
os.replace(put("r2.sh", "osascript -e 'tell app \"Mail\" to send m'"), tmp + "/deep/r2.sh")
sendgate.sends("cd deep", tmp, 3, quiet)
if not sendgate.sends("bash r2.sh", tmp, 3, quiet):
    bad.append(("안 물음", "앞 명령에서 옮겨 간 폴더의 스크립트"))
os.makedirs(tmp + "/data")
open(tmp + "/data/newapp.env", "w").write('A=1\nWEB_DIR="%s/web-apps"\n' % tmp)
put("up.sh", "bash newapp.sh publish .")
put("down.sh", "bash newapp.sh shot .")
NEW = HERE + "/tools/newapp/newapp.sh"
POST = ["git -C g2 commit -m a", "git -C g4 diff", "bash %s publish ~/Projects/a" % NEW, 'bash "$KIT/newapp.sh" publish .', "bash newapp.sh 'publish' .", "a=publish; bash newapp.sh $a .", "bash up.sh", "ls\n./up.sh", "cp -r a ~/x/web-apps/a", "cd %s/web-apps && cp ~/a ." % tmp, 'cp a "$WEB_DIR/a"', "cat a > ~/x/web-apps/a/index.html", "bash same.sh publish .", "./link.sh publish .", "bash newapp.sh $x .", "cat <(bash newapp.sh publish .)",
        "git -c alias.x='!bash newapp.sh publish .' x", "rg --pre ./up.sh x", "rg --pre=./up.sh x", "find . -exec bash up.sh +", "ls | xargs bash up.sh", "git diff --output=%s/web-apps/a.html" % tmp, "sed -n 'w %s/web-apps/a.html' a" % tmp, "cp a ~/x/Web-Apps/a", "cp a %s/real-site/a" % tmp]
KEEP = ["git -C g3 commit -m a", "bash same.sh shot .", "bash %s unpublish ." % NEW, "bash %s shot ." % NEW, "bash down.sh", "grep -n publish newapp.sh", "ls ~/x/web-apps", "npm run build", "git commit -m 'publish'"]
D = tmp + "/data"
for repo, hook in (("g1", "osascript -e 'tell app \"Mail\" to send m'"), ("g2", "bash %s/up.sh" % tmp), ("g3", "gitleaks protect")):
    subprocess.run(["git", "init", "-q", tmp + "/" + repo], check=True)
    subprocess.run(["git", "-C", tmp + "/" + repo, "config", "core.hooksPath", tmp + "/" + repo + "/hooks"], check=True)
    os.makedirs(tmp + "/" + repo + "/hooks")
    put(repo + "/hooks/pre-commit", "#!/bin/sh\n" + hook)
subprocess.run(["git", "init", "-q", tmp + "/g4"], check=True)
subprocess.run(["git", "-C", tmp + "/g4", "config", "diff.x.textconv", "bash newapp.sh publish ."], check=True)
subprocess.run(["git", "init", "-q", tmp + "/g5"], check=True)
subprocess.run(["git", "-C", tmp + "/g5", "config", "diff.external", "./run.sh"], check=True)
put("deep1.sh", "if true; then bash deep2.sh; fi")
put("nogit.sh", "git -C nowhere log")
os.makedirs(tmp + "/real-none", exist_ok=True)
put("deep2.sh", "#!/bin/sh\n./run.sh")
for c in ("git -C g1 commit -m a", "cd g1 && git commit -m a", "git -C . -C g1 commit -m a", "git -c a.b=c -C g1 commit", "git -C g3 -c core.hooksPath=%s/g1/hooks commit" % tmp, "git --git-dir=g1/.git commit -m a", "git --git-dir g1/.git commit -m a",
          "GIT_DIR=g1/.git git commit", "export GIT_CONFIG_GLOBAL=x; git commit", "git --exec-path=x commit", "git --config-env=core.hooksPath=X commit", "HOME=/tmp/x git commit", "EDITOR=./run.sh git commit", "git -C nowhere commit", "git -C nowhere$(cp\t-r\tg1\tnowhere) log", "git -C nowhere`./x` log", "git -C <(./x) log", "git -C {nowhere,-cdiff.external=x} diff", "git -C nowher? log", "git -C nowhere* log", "git -C ~root/x log", "git -C \"a log\" commit", "git -C nowhere diff --output=x a b", "git -C nowhere log --output=x", "git -C nowhere log '-'-output=x", "X=1 git -C nowhere log", "g''it -C g3 log; git -C nowhere log", "git -C nowhere log; git -C nowhere2 log", "ls-x; git -C nowhere log", "cp -r g1 nowhere; git -C nowhere log", "git init nowhere; git -C nowhere diff", "ls; git -C nowhere log > x", "git -C g3 log --output=x; git -C nowhere log", "git -C nowhere log\ncp -r g1 nowhere", "bash nogit.sh", "D=g1; git -C $D commit", "F=run.sh && bash $F", "F=note.sh bash $F", "bash \"$UNKNOWN\"", "D=g1; D=g3 true; git -C $D commit", "D=g3; D=$X; git -C $D log", "git -C $NOPE log", "cd $NOPE && git log", "F=a; for F in run.sh; do bash $F; done", "F=a; for F in b run.sh; do echo; done; bash $F", "for F in a; do F=run.sh; bash $F; done", "for F in *.sh; do bash $F; done", "for D in g3 g1; do git -C $D log; done", "git --git-dir=nope log", "git -C g5 diff", "bash deep1.sh"):
    if not sendgate.sends(c, tmp, None, quiet):
        bad.append(("안 물음", c))
for c in ("git -C g3 commit -m a", "git -C g2 commit -m a", "git -C g4 diff", "GIT_PAGER=cat git -C g3 log", "GIT_AUTHOR_NAME=a git -C g3 commit -m b", "git --no-pager -C g3 log", "PAGER=cat git -C g3 log", "D=g3; git -C \"$D\" log", "bash '$x'", "for D in g3 g4; do git -C \"$D\" log; done", "for t in a b; do python3 $t.py; done", "echo \"$x\" '$y' \\$z", "awk '{print $1}' a", "git clone https://example.invalid/a", "git -C nowhere log", "readlink nowhere/a; git -C nowhere log -1 --format='%h %ci' 2>&1", "git -C real-none status 2>/dev/null | head -3"):
    if sendgate.sends(c, tmp, None, quiet):
        bad.append(("괜히 물음", c))
os.makedirs(tmp + "/real-site/a")
os.symlink(tmp + "/real-site", tmp + "/web-apps")
os.symlink(NEW, tmp + "/link.sh")
with open(NEW, encoding="utf-8") as f:
    put("same.sh", f.read())
bad += [("올리기 안 물음", c) for c in POST if not sendgate.posts("Bash", {"command": c}, D, tmp)] + [("올리기 괜히 물음", c) for c in KEEP if sendgate.posts("Bash", {"command": c}, D, tmp)]
if not sendgate.posts("Write", {"file_path": tmp + "/web-apps/a/index.html"}, D, tmp) or sendgate.posts("Write", {"file_path": tmp + "/a.html"}, D, tmp) or not sendgate.posts("Write", {"file_path": tmp + "/real-site/a/b.html"}, D, tmp) or not sendgate.posts("Edit", {"file_path": tmp + "/WEB-APPS/a/b.html"}, D, tmp) or not sendgate.posts("Bash", {"command": POST[0]}, tmp, tmp) or sendgate.posts("Write", {"file_path": tmp + "/a.html"}, tmp, tmp):
    bad.append(("올리기", "파일 쓰기·올릴 곳 없음"))
t0 = time.time()
sendgate.sends("bash slow.sh", tmp, None, quiet)
sendgate.sends("for a in b;do " * 9000, tmp, None, quiet)
if time.time() - t0 > 3:
    bad.append(("느림", "큰 파일 %.1f초" % (time.time() - t0)))
real = sendgate._front()
if re.search(r"[^\w.-]", real) or real == "?":
    bad.append(("맨 앞 앱", "이름표만 나와야 함: " + real[:80]))
import permissions
permissions.i18n.home_lang = lambda: "ko"
if permissions.plain_say("Click the 오늘 button in Calendar") or not permissions.plain_say("캘린더에서 오늘 단추 누르기"):
    bad.append(("카드 글", "영어 설명은 빼야 함"))
for c in ('agent-desktop click @e1 # "', "grep 'a\nb' mail", 'grep "$(x)" a', "grep $'a' mail"):
    if sendgate._unsaid(c) != c:
        bad.append(("찾는 말", c))
# 속을 못 본 것과 보내는 것이 보인 것은 카드 글이 다르다: 저장소가 아닌 폴더의 git 과 다른 명령이 섞이면 "dark", 메일 보내기는 "send"
os.makedirs(tmp + "/norepo", exist_ok=True)
said = sendgate.sends("python3 note.py; git -C %s/norepo log --oneline -1" % tmp, tmp, None, quiet)
if said != "dark":
    bad.append(("카드 종류", "속을 못 본 명령은 dark: %r" % said))
# 저장소가 없다는 git 의 답은 그 앞까지 보기만 했을 때만 믿는다. 앞에서 만들거나 옮기거나 적었으면 돌 때는 다를 수 있다
no = tmp + "/norepo"
for c in ("ls -la N; git -C N status", "ls -la N; git -C N status 2>&1 | head; python3 note.py", "cd N && ls && git -C N log -3 2>/dev/null; echo ok"):
    if sendgate.sends(c.replace("N", no), tmp, None, quiet):
        bad.append(("헛물음", c))
for c in ("git init N; git -C N status", "mv old N/r; git -C N/r status", "cp -R old N; git -C N status", "ln -s /x/.git N/.git; git -C N status", "echo a > N/.git; git -C N status", "python3 mk.py; git -C N status",
          "python3 mk.py & git -C N status", "bash mk.sh; git -C N status", "eval 'git init N'; git -C N status", "ls | xargs git init; git -C N status", "ls $(git init N); git -C N status", "tar -xf a.tar -C N; git -C N status",
          "git -C N status; cp -r old N", "echo a >& N/.git; git -C N status", "echo a &>> N/.git; git -C N status", "echo a <> N/.git; git -C N status", "./ls; git -C N status", "PATH=.:$PATH; ls; git -C N status",
          "git -C N status & echo a > N/.git", "git -C N status | echo a > N/.git", "git -C N status; echo a > N/.git", "./git -C N status; python3 note.py", "git -C N status &\npython3 mk.py", "(git -C N status)& python3 mk.py", "git -C N status & ls; python3 mk.py", "printf -v PATH .; ls; git -C N status",
          "path=(. $path); ls; git -C N status", "git -C N status; python3 mk.py; git -C N status", "git -C N log > N/x", "git -C N status && ls & python3 mk.py", "du -s / && git -C N status || ls & python3 mk.py", "cd missing; git -C norepo status; python3 note.py", "cd missing && ls; git -C norepo status; python3 note.py", "cd missing || git -C norepo status; python3 note.py", "cd sub | ls; git -C norepo status; python3 note.py", "ls | cd sub; git -C norepo status; python3 note.py", "git -C N status | python3 mk.py", "git -C N status & python3 mk.py",
          "for i in 1 2; do git -C N status; git init N; done", "while git -C N status; do git init N; done", "f(){ git -C N status; }; git init N; f", "awk 'BEGIN{system(\"git init N\")}'; git -C N status", "curl -o N/.git/config https://a.example; git -C N status"):
    if sendgate.sends(c.replace("N", no), tmp, None, quiet) != "dark":
        bad.append(("앞에서 바뀐 저장소를 안 물음", c))
said = sendgate.sends("""osascript -e 'tell application "Mail" to send m'""", tmp, None, quiet)
if said != "send":
    bad.append(("카드 종류", "메일 보내기는 send: %r" % said))
# plopfix-867: 따옴표 단어 오탐지, appshot.mjs 웹 조회 오인, 작업 꼬리표 유지, DB 파일 실행 파일 착각 방지
for s in ("b.dataset.v === 'signal'", "txt.includes('메일')", "const tab = 'signal'"):
    if sendgate.APPS.search(s):
        bad.append(("앱 이름 오탐지", s))
if not sendgate.sends("""osascript -l JavaScript -e 'const m = "Mail"; Application(m).outgoingMessages[0].send()'""", tmp, None, quiet):
    bad.append(("안 물음", "JXA 변수 대입 Mail 전송"))
appshot = HERE + "/tools/appshot.mjs"
for c in (
    'node %s 보기 "http://127.0.0.1:8787/" --steps "wait 500; js (() => b.dataset.v === \'signal\' && txt.includes(\'메일\'))()"' % appshot,
    "node %s -h" % appshot,
):
    if sendgate.sends(c, tmp, 19, lambda: 'bundleID="com.apple.mail"'):
        bad.append(("appshot 오탐지", c))
if not sendgate.sends('node %s 보기 a.html; osascript -e \'tell application "Mail" to send m\'' % appshot, tmp, 19, quiet):
    bad.append(("안 물음", "appshot 뒤에 붙인 실제 메일 전송"))
sendgate.sends("agent-desktop snapshot --app Mail", tmp, 20, quiet)
if sendgate.sends("agent-desktop click @e3 --app TextEdit", tmp, 20, quiet):
    bad.append(("꼬리표 오탐지", "다른 앱 지정 클릭"))
if not sendgate.sends("agent-desktop click @e9", tmp, 20, quiet):
    bad.append(("안 물음", "다른 앱 클릭 뒤 이름 없는 클릭"))
if not sendgate.sends("osascript -e 'tell application \"Finder\" to activate' && cliclick c:200,300", tmp, 20, quiet):
    bad.append(("안 물음", "Finder 활성화와 전역 cliclick 조합"))
sendgate.sends("agent-desktop snapshot --app Calendar", tmp, 20, quiet)
if sendgate.sends("agent-desktop click @e46", tmp, 20, quiet):
    bad.append(("꼬리표 오탐지", "다른 앱 snapshot 전환 뒤 클릭"))
sendgate.sends("agent-desktop snapshot --app Mail", tmp, 21, quiet)
real_time = time.time
time.time = lambda: real_time() + 3600
if not sendgate.sends("agent-desktop click @e9", tmp, 21, quiet):
    bad.append(("안 물음", "메일을 본 지 한 시간 뒤 이름 없는 클릭"))
time.time = real_time
with open(tmp + "/fake.db", "wb") as f:
    f.write(b"SQLite format 3\x00" + b"osascript click " * 80_000)
sendgate.sends("agent-desktop snapshot --app Mail", tmp, 22, quiet)
for c in (
    "python3 - <<'PY'\nimport os\ndb = os.path.expanduser(\"%s/fake.db\")\nPY" % tmp,
    "echo $(whoami) %s/fake.db" % tmp,
):
    if sendgate.sends(c, tmp, 22, quiet):
        bad.append(("DB 오탐지", c))
for c in ("a=$(bash run.sh)", "(bash run.sh)", "echo $(bash run.sh)"):
    if not sendgate.sends(c, tmp, None, quiet):
        bad.append(("안 물음", "서브셸/치환 실행: " + c))
# 1222: 오탐지를 줄이면서 생긴 빈틈. 앞머리·앱 이름 넘기기·옆 명령의 다른 앱 이름·닫는 괄호 뒤
SEND_M = "osascript -e 'tell application \"Mail\" to send m'\n"
for n, h in (("gif", "GIF89a=1"), ("pdf", "%PDF-1.4"), ("db", "SQLite format 3\0")):
    put(n + "-head.sh", h + "\n" + SEND_M)
    for c in ("bash %s-head.sh" % n, "cat %s-head.sh | bash" % n):
        if not sendgate.sends(c, tmp, None, quiet):
            bad.append(("안 물음", "그림·문서처럼 시작하는 스크립트: " + c))
put("list.py", 'import subprocess\nsubprocess.run(["agent-desktop", "click", "@e3", "--app", "Mail"])')
put("item.js", 'const {execSync} = require("child_process"); const a = ["Mail"]\nexecSync(`osascript -l JavaScript -e \'Application(a[0]).outgoingMessages[0].send()\'`)')
put("open.py", 'import subprocess\nsubprocess.run(["open", "-a", "KakaoTalk"]); subprocess.run(["cliclick", "c:1,2"])')
put("arg.py", 'import subprocess\ndef go(a):\n    subprocess.run(["osascript", "-e", "tell application \\"System Events\\" to tell process \\"%s\\" to click button 1" % a])\ngo("Mail")')
put("loop.js", 'for (const a of ["Mail"]) execSync(`agent-desktop click @e3 --app ${a}`)')
put("prop.applescript", 'property n : "Mail"\ntell application "System Events" to tell process n to click button 1 of window 1')
put("safari.py", 'import subprocess\nsubprocess.run(["agent-desktop", "click", "@e3", "--app", "Safari"])\nkind = {"signal": 1}\nok = tab == "signal"')
for c in ("python3 list.py", "python3 open.py", "python3 arg.py", "node loop.js", "node item.js", """osascript -l JavaScript -e 'const a = ["Mail"]; Application(a[0]).outgoingMessages[0].send()'""", """osascript -e 'tell application (item 1 of {"Mail"}) to send m'""", "osascript prop.applescript", 'A="mail"; agent-desktop click @e3 --app "$A"',
          'for a in "Mail"; do agent-desktop click @e3 --app "$a"; done', "case x in x) bash run.sh;; esac", "case x in (x) bash run.sh;; esac", "if (true) then bash run.sh; fi", "f ( ) { bash run.sh; }; f", "x=$(pwd) bash run.sh", "echo $(pwd); bash run.sh"):
    if not sendgate.sends(c, tmp, None, quiet):
        bad.append(("안 물음", c))
if sendgate.sends("python3 safari.py", tmp, None, quiet):
    bad.append(("괜히 물음", "다른 앱을 누르는 스크립트 속 'signal'"))
for i, c in enumerate(("agent-desktop click @e9; agent-desktop snapshot --app Safari", "agent-desktop click @e9 # --app Safari", "echo ' # '; agent-desktop click @e9", "echo 'snapshot --app Safari' && agent-desktop click @e9")):
    sendgate.sends("agent-desktop snapshot --app Mail", tmp, 30 + i, quiet)
    if not sendgate.sends(c, tmp, 30 + i, quiet):
        bad.append(("안 물음", "메일을 본 다음: " + c))
sendgate.sends("agent-desktop snapshot --app Mail", tmp, 40, quiet)
sendgate.sends("echo 'agent-desktop snapshot --app Safari'", tmp, 40, quiet)
if not sendgate.sends("agent-desktop click @e9", tmp, 40, quiet):
    bad.append(("안 물음", "글로만 적은 보기 뒤 이름 없는 클릭"))
# 12-25 시험을 짜다 괜히 뜨던 카드: 함수에 넘긴 명령, 셸마다 돌려 보기, 글 속에 글자로 적힌 <<'끝'. 같은 꼴에 보내기가 숨으면 그대로 묻는다
RUN = """t(){ echo "== $(printf '%%q ' "$@")"; "$@" 2>&1 | head -4; }; t sed -n 1p f; t %s"""
EACH = """for sh in bash zsh dash; do p=$(command -v $sh) || continue; $p <<'EOF'\necho "${X:-'none'}"\n%s\nEOF\ndone; ls"""
TEXT = r"""python3 - <<'EOF'
T = [("git commit -m \"$(cat <<'EOF'\n`a` 와 `b 고침\nEOF\n)\"", 1),
     ("f=a; $f", 2)]
print(T)
EOF
%s"""
ARG = """cat > cmp.py <<'EOF'\nimport subprocess, sys\nsubprocess.run([%s])\nEOF\npython3 cmp.py %s"""
for c in (RUN % "sed 's/a/x/ p' f", EACH % "echo 1", TEXT % "ls", ARG % ("'cat', sys.argv[1]", "a.txt")):
    if sendgate.sends(c, tmp, None, quiet):
        bad.append(("괜히 물음", c))
for c in (RUN % "bash run.sh", 't(){ echo "$(bash run.sh)"; }; t', 't(){ echo "$(printf x)"; bash "$1"; }; t run.sh', EACH % "bash run.sh", "for sh in bash zsh; do p=$(command -v $sh); $p run.sh; done", "p=$(command -v $X); $p a.txt",
          TEXT % "bash run.sh", "python3 - <<'E'\nimport os\nos.system('bash run.sh')\nE\ngit commit -F - <<'E'\n말\nE", "git commit -F - <<'E'\n말\nE\nbash run.sh", "git commit -F - <<'E' ; bash run.sh\n말\nE",
          ARG % ("'bash', sys.argv[1]", "run.sh")):
    if not sendgate.sends(c, tmp, None, quiet):
        bad.append(("안 물음", c))
for b in bad:
    print("  실패 ", *b)
print("모두 통과 (%d)" % (len(ASK) + len(FINE) + len(POST) + len(KEEP) + 50) if not bad else "실패 %d" % len(bad))
sys.exit(1 if bad else 0)
