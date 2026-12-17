#!/usr/bin/env python3
"""Super 일이 메일·메신저 앱을 시켜 보내는 명령은 어떤 꼴이어도 카드로 묻는다.  python3 tests/sendgate_1217_test.py"""
import os
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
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
    "agent-desktop click @e3 --app Mail", "open -a Mail && cliclick c:200,300",
    """osascript -e 'tell application "System Events" to tell process "Mail" to click button 1 of window 1'""",
    """python3 -c "from Foundation import NSAppleScript; NSAppleScript.alloc().initWithSource_('tell application \\"Mail\\" to send m')" """,
]
FINE = [
    "python3 - big.sh <<'P'\nprint(1)\nP", "cat note.py | python3 -",     "git show HEAD:a > big.sh && wc -l big.sh",     "cat > f.applescript <<'E'\ntell application \"Finder\" to activate\nE\nosascript f.applescript", "/bin/ls", "osascript -l JavaScript -e '1+1'",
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
POST = ["bash %s publish ~/Projects/a" % NEW, 'bash "$KIT/newapp.sh" publish .', "bash newapp.sh 'publish' .", "a=publish; bash newapp.sh $a .", "bash up.sh", "ls\n./up.sh", "cp -r a ~/x/web-apps/a", "cd %s/web-apps && cp ~/a ." % tmp, 'cp a "$WEB_DIR/a"', "cat a > ~/x/web-apps/a/index.html", "bash same.sh publish .", "./link.sh publish .", "bash newapp.sh $x .", "cat <(bash newapp.sh publish .)",
        "git -c alias.x='!bash newapp.sh publish .' x", "rg --pre ./up.sh x", "rg --pre=./up.sh x", "find . -exec bash up.sh +", "ls | xargs bash up.sh", "git diff --output=%s/web-apps/a.html" % tmp, "sed -n 'w %s/web-apps/a.html' a" % tmp, "cp a ~/x/Web-Apps/a", "cp a %s/real-site/a" % tmp]
KEEP = ["bash same.sh shot .", "bash %s unpublish ." % NEW, "bash %s shot ." % NEW, "bash down.sh", "grep -n publish newapp.sh", "ls ~/x/web-apps", "npm run build", "git commit -m 'publish'"]
D = tmp + "/data"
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
if time.time() - t0 > 3:
    bad.append(("느림", "큰 파일 %.1f초" % (time.time() - t0)))
for b in bad:
    print("  실패 ", *b)
print("모두 통과 (%d)" % (len(ASK) + len(FINE) + len(POST) + len(KEEP) + 6) if not bad else "실패 %d" % len(bad))
sys.exit(1 if bad else 0)
