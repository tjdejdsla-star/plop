#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.11.3 시험: 확인 카드에 어느 일에서, 무엇을 하려는지, 허용하면 어떻게 되는지가 보인다.  python3 tests/v112_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub112-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
os.makedirs(WORK + "/수업")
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


def ask(tool, inp, job=None):
    body = {"tool_name": tool, "tool_input": inp}
    if job:
        body["job_id"] = job
    made = call("/internal/asks", body)[1]
    return made["id"], made.get("status")


def card(aid):
    return next((a for a in call("/state")[1]["asks"] if a["id"] == aid), None)


def clear():
    for a in call("/state")[1]["asks"]:
        call("/ask/%d" % a["id"], {"allow": False, "remember": False})


print("1. 명령을 쉬운 말로 풀기 (서버 없이)")
sys.path.insert(0, HUB)
os.environ["HUB_DATA"], os.environ["HUB_WORK_DIR"] = tmp + "/data", WORK
import permissions as P  # noqa: E402


def does(cmd, cat="command"):
    return P.explain(cat, "Bash", {"command": cmd}, WORK)["does"]


sleeper = subprocess.Popen(["sleep", "60"])
try:
    d = does("kill %d" % sleeper.pid, "system")
    check("끄려는 프로그램의 이름과 번호가 보인다", d and "sleep" in d[0] and str(sleeper.pid) in d[0] and d[0].startswith("프로그램 끄기"))
    e = P.explain("system", "Bash", {"command": "kill %d" % sleeper.pid}, WORK)
    check("끄면 어떻게 되는지 말한다", "꺼져요" in e["if_yes"] and "건너뛰고" in e["if_no"])
finally:
    sleeper.kill()
check("지우기는 무엇을 지우는지", does("rm -rf build dist", "delete") == ["지우기: build, dist"])
check("지우면 되돌릴 수 없다고 말한다", "되돌릴 수 없어요" in P.explain("delete", "Bash", {"command": "rm a"}, WORK)["if_yes"])
check("설치는 무엇을 어디서", does("brew install ffmpeg", "install") == ["설치: ffmpeg (Homebrew)"])
check("깃 올리기는 차례대로", does("git add -A && git commit -m x && git push origin main", "send") == ["기록할 파일 고르기(add)", "바뀐 것 기록하기(commit)", "깃 저장소에 올리기(push)"])
check("읽기만 하는 깃 명령은 적지 않는다", does("git status && git log -3") == ["파일이나 목록 읽기만 해요."])
check("주소를 읽는 것과 보내는 것을 가른다", does("curl -s https://api.github.com/x", "web") == ["인터넷 주소 읽기: api.github.com"]
      and does("curl -X POST -d @a.json https://hooks.example.com/x", "send") == ["인터넷 주소로 보내기: hooks.example.com"])
check("자동 실행을 다시 켜는 것", does("launchctl kickstart -k gui/501/com.example.app", "system") == ["늘 켜 둔 프로그램 다시 켜기: com.example.app"])
check("스크립트는 파일 이름으로", does("python3 tests/run.py --fast") == ["스크립트 실행: tests/run.py"])
check("적어 넣은 코드는 그렇다고 말한다", does("python3 - <<'X'\nprint(1)\nX") == ["적어 넣은 코드 실행 (python3)"])
check("옮기기는 어디에서 어디로", does("mv a.txt old/a.txt", "write_work") == ["옮기기: a.txt → old/a.txt"])
check("돌려 가며 정해지는 이름은 여러 파일로", does("for f in *.md; do mv $f old/; done", "write_work") == ["옮기기: 여러 파일 → old/"])
check("파일로 내보내는 것", does("echo hi > out.txt", "write_work") == ["파일 쓰기: out.txt"])
check("관리자 권한은 따로 알린다", does("sudo chmod 755 /usr/local/bin/x", "system")[0] == "관리자 권한으로 실행"
      and "관리자 권한" in P.explain("system", "Bash", {"command": "sudo chmod 755 /usr/local/bin/x"}, WORK)["if_yes"])
check("Mac 설정 값", does("defaults write com.apple.dock autohide -bool true", "system") == ["Mac 설정 값 바꾸기: com.apple.dock autohide"])
check("다른 컴퓨터 접속", does("ssh me@example.com 'ls'", "send") == ["다른 컴퓨터에 접속: example.com"])
check("앱 열기", does("open -a Safari https://example.com", "apps") == ["열기: Safari"])
long = does(" && ".join("mkdir d%d" % i for i in range(3)) + " && brew install a && git push && npm test && pytest", "send")
check("많으면 네 줄까지만 보이고 나머지는 센다", len(long) == 4 and long[-1].startswith("그 밖에"))
check("읽어 낼 수 없는 명령은 그렇다고 말한다", "읽어 내지 못했어요" in does("echo $(( 1 + ", "unclear")[0])
e = P.explain("command", "Bash", {"command": "npm test", "description": "  고친 것이 맞는지\n시험을 돌려 보려고  "}, WORK)
check("AI 가 적은 까닭은 한 줄로 다듬어 따로 담는다", e["say"] == "고친 것이 맞는지 시험을 돌려 보려고" and e["does"] == ["시험 돌리기 (npm)"] and e["detail"] == "npm test")
check("AI 의 까닭이 길면 자른다", len(P.explain("command", "Bash", {"command": "ls", "description": "가" * 500}, WORK)["say"]) == 140)
check("AI 가 까닭을 안 적으면 say 가 없다", "say" not in P.explain("command", "Bash", {"command": "npm test"}, WORK))
e = P.explain("write_work", "Edit", {"file_path": WORK + "/수업/a.md"}, WORK)
check("파일 고치기는 자리와 되돌릴 수 있음을", e["does"] == ["파일 고치기: 수업/a.md"] and "되돌릴 수 있어요" in e["if_yes"])
open(WORK + "/수업/있음.md", "w").write("x")
check("새로 만드는 것과 덮어쓰는 것을 가른다", P.explain("write_work", "Write", {"file_path": WORK + "/수업/새.md"}, WORK)["does"] == ["새 파일 만들기: 수업/새.md"]
      and P.explain("write_work", "Write", {"file_path": WORK + "/수업/있음.md"}, WORK)["does"] == ["있는 파일 덮어쓰기: 수업/있음.md"])
check("웹 페이지와 검색", P.explain("web", "WebFetch", {"url": "https://docs.python.org/3/x"}, WORK)["does"] == ["웹 페이지 읽기: docs.python.org"]
      and P.explain("web", "WebSearch", {"query": "미술 수업 자료"}, WORK)["does"] == ["인터넷 검색: 미술 수업 자료"])
check("Gemini 는 Google 로 간다고 말한다", "Google" in P.explain("tools", "mcp__gemini-pro__gemini_ask", {"q": "x"}, WORK)["if_yes"])
check("연결된 도구가 돌리는 명령도 푼다", P.explain("command", "mcp__desktop-commander__start_process", {"command": "brew install jq"}, WORK)["does"] == ["설치: jq (Homebrew)"])
check("Apple 허용 창이 뜰 동작은 그렇게 알린다", "허용 창" in P.explain("system", "Bash", {"command": "tccutil reset All"}, WORK, mac=True)["if_yes"])
check("이상한 입력에도 멈추지 않는다", isinstance(P.explain("command", "Bash", None, WORK), dict) and isinstance(P.explain("x", "Bash", {"command": 3}, None), dict)
      and isinstance(P.explain("tools", "mcp__a", {"path": 5}, WORK), dict))

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("2. 카드에 풀이가 실려 온다")
    check("버전 1.11.3 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:3]) >= (1, 11, 3))
    call("/permissions", {"preset": "careful"})
    aid, st = ask("Bash", {"command": "brew install ffmpeg", "description": "영상 자르는 프로그램이 없어서 깔려고"})
    c = card(aid)
    check("설치 카드가 뜬다", st == "pending" and c and c["cat"] == "install")
    check("AI 가 적은 까닭이 say 로 온다", c.get("say") == "영상 자르는 프로그램이 없어서 깔려고")
    check("플롭이 읽은 것이 does 로 온다", c.get("does") == ["설치: ffmpeg (Homebrew)"])
    check("허용하면·거절하면이 온다", "깔려요" in c.get("if_yes", "") and "건너뛰고" in c.get("if_no", ""))
    check("원래 명령은 detail 로 온다", c.get("detail") == "brew install ffmpeg")
    check("예전 항목은 그대로다", c["title"] and c["what"] and c["why"] and c["kind"] == "설치")
    check("일 없이 온 카드에는 job 이 없다", "job" not in c)
    aid2, _ = ask("Write", {"file_path": tmp + "/else/밖.md", "content": "x"})
    c2 = card(aid2)
    check("파일 카드에도 풀이가 온다", c2 and c2.get("does") == ["새 파일 만들기: " + P._short(tmp + "/else/밖.md", WORK)] and c2.get("if_yes"))
    made = call("/internal/asks", {"kind": "명령", "title": "직접 올린 카드", "what": "무엇", "say": "까닭", "if_yes": "허용하면 이렇게 돼요."})[1]
    c3 = card(made["id"])
    check("글로 올린 카드도 까닭과 결과를 실을 수 있다", c3 and c3.get("say") == "까닭" and c3.get("if_yes") == "허용하면 이렇게 돼요." and "does" not in c3)
    clear()

    print("3. 어느 일에서 온 카드인지")
    call("/permissions", {"preset": "normal"})
    a = call("/capture", {"text": "수업 자료 깃에 push 해줘", "mode": "task"})[1]["parts"][0]["id"]
    held = wait_for(lambda: next((x for x in call("/state")[1]["asks"] if x.get("cat") == "send"), None))
    check("일이 보내기 카드에서 기다린다", held is not None)
    j = held.get("job") or {}
    title = call("/jobs/%d" % a)[1]["job"]["title"]
    check("카드에 일 번호와 이름이 온다", j.get("id") == a and j.get("title") == title and title)
    check("처음에 맡긴 말이 온다", j.get("asked") == "수업 자료 깃에 push 해줘")
    check("지금 단계가 온다", isinstance(j.get("step"), str) and j["step"])
    check("플롭이 읽은 것과 결과", held.get("does") == ["깃 저장소에 올리기(push)"] and "밖으로 나가요" in held.get("if_yes", ""))

    print("4. 방금 한 동작들 (/acts)")
    code, acts = call("/acts?sec=120")
    check("주소가 열린다", code == 200 and isinstance(acts.get("acts"), list) and isinstance(acts.get("running"), list))
    mine = [x for x in acts["acts"] if (x.get("job") or {}).get("id") == a]
    check("기다리는 카드가 그 일의 동작으로 보인다", any(x["status"] == "pending" and x["does"] == ["깃 저장소에 올리기(push)"] for x in mine))
    check("돌고 있는 일 목록에 그 일이 있다", any(r["id"] == a and r["title"] == title for r in acts["running"]))
    check("시각과 지난 시간이 온다", all(len(x["at"]) == 8 and x["ago_sec"] >= 0 for x in acts["acts"]))
    call("/ask/%d" % held["id"], {"allow": True})
    check("허락하면 일이 끝난다", wait_for(lambda: call("/jobs/%d" % a)[1]["job"]["status"] == "done", 25))
    acts = call("/acts?sec=120")[1]
    auto = [x for x in acts["acts"] if (x.get("job") or {}).get("id") == a and x.get("auto")]
    check("묻지 않고 지나간 동작도 남는다", any("폴더 만들기" in " ".join(x["does"]) for x in auto))
    check("끝난 일은 돌고 있는 목록에서 빠진다", not any(r["id"] == a for r in acts["running"]))
    check("잘못된 값에도 열린다", call("/acts?sec=abc")[0] == 200)
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
