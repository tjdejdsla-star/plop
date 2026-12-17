#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""cli-1211 터미널 명령 tools/plop 과 서버 몫(cli.py) 시험.  python3 tests/cli_1211_test.py
임시 폴더·빈 포트·가짜 claude·가짜 집 폴더만 쓴다. launchctl·open 은 가짜로 바꿔 무엇을 불렀는지만 본다."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import _kit  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="plopcli-"))
HOME, DATA, PORT = T + "/home", T + "/data", _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
for d in (HOME, DATA, T + "/Work", T + "/proj"):
    os.makedirs(d)
json.dump({}, open(DATA + "/config.json", "w"))
with open(T + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
with open(T + "/fake-cmd", "w") as f:   # 가짜 launchctl·open: 받은 인자를 한 줄씩 적는다
    f.write('#!/bin/sh\necho "$@" >> "%s/calls.txt"\n[ "$1" = print ] && exit 1\nexit 0\n' % T)
for x in ("claude", "fake-cmd"):
    os.chmod(T + "/" + x, 0o755)
env = dict(os.environ, HOME=HOME, HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_WORK_DIR=T + "/Work",
           HUB_PORT=str(PORT), HUB_CLAUDE=T + "/claude", HUB_CODEX=T + "/none", HUB_AGY=T + "/none",
           HUB_PROBE="0", HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0", HUB_AWAKE="0", HUB_RAM_GATE="0",
           PLOP_LINK_OFF="1", PYTHONDONTWRITEBYTECODE="1", HUB_URL=BASE,
           PLOP_LAUNCHCTL=T + "/fake-cmd", PLOP_OPEN=T + "/fake-cmd", PLOP_LABEL="test.plop")
for k in ("HUB_PARALLEL", "PLOP_INSIDE", "HUB_KEY"):
    env.pop(k, None)
PLOP = os.path.join(HUB, "tools", "plop")
bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:800]), flush=True)
    if not ok:
        bad.append(name)


def plop(*args, extra=None, timeout=90):
    r = subprocess.run([sys.executable, PLOP] + list(args), env=dict(env, **(extra or {})),
                       capture_output=True, text=True, timeout=timeout)
    return r.returncode, r.stdout, r.stderr


def pj(*args, **kw):
    rc, out, err = plop("--json", *args, **kw)
    try:
        return rc, json.loads(out)
    except ValueError:
        return rc, {"raw": out, "err": err}


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def calls():
    try:
        return open(T + "/calls.txt").read()
    except OSError:
        return ""


# 0) 출력 기록 풀기(서버 없이)
import cli  # noqa: E402
check("Claude 출력 풀기", cli.render(json.dumps({"type": "assistant", "message": {"content": [
    {"type": "text", "text": "읽어 볼게요"}, {"type": "tool_use", "name": "Bash", "input": {"command": "ls -la"}}]}}))
      == ["말 · 읽어 볼게요", "도구 · Bash ls -la"])
check("끝 줄·모르는 꼴·빈 줄", cli.render('{"type":"result","result":"다 했어요"}') == ["끝 · 다 했어요"]
      and cli.render("그냥 글") == ["그냥 글"] and cli.render("  ") == [] and cli.render('{"type":"user"}') == [])

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "w"))
srv.stdout.readline()
try:
    rc, out, _ = plop("status")
    check("status 켜짐", rc == 0 and "켜짐" in out and "1." in out, out)
    rc, d = pj("status")
    check("status --json", rc == 0 and d.get("on") is True and d.get("problems") == [], d)
    rc, out, err = plop("status", extra={"HUB_URL": "http://127.0.0.1:9"})
    check("꺼진 서버는 1", rc == 1 and "꺼져" in out, out + err)

    # 1) 맡기기·목록·보기·기다리기·멈추기 (일꾼 멈춤)
    call("/worker", {"action": "pause"})
    rc, d = pj("안내문 초안 써 줘")
    j1 = (d.get("jobs") or [0])[0]
    check("맡기기 → 일 번호", rc == 0 and j1 > 0, d)
    rc, out, _ = plop("capture", "학급 회의 안건 정리")
    check("capture 글 출력", rc == 0 and "맡겼어요" in out and "번" in out, out)
    rc, d = pj("ls")
    check("ls 에 보임", rc == 0 and j1 in [j["id"] for j in d["jobs"]], d)
    rc, d = pj("show", str(j1))
    check("show", rc == 0 and d.get("id") == j1 and d.get("status") in ("planning", "queued"), d)
    t0 = time.time()
    rc, d = pj("wait", str(j1), "--timeout", "2")
    check("wait 시간 다 되면 124", rc == 124 and time.time() - t0 < 20, (rc, d))
    c, plain = call("/jobs/%d" % j1)
    c2, waited = call("/jobs/%d?wait=1" % j1)
    check("?wait 답 꼴 그대로", c == c2 == 200 and set(plain["job"]) <= set(waited["job"]), (sorted(plain["job"]), sorted(waited["job"])))
    check("없는 일 ?wait 는 404", call("/jobs/99999?wait=3")[0] == 404)

    # 내 답이 필요한 일
    c, a = call("/internal/asks", {"job_id": j1, "kind": "명령", "title": "rm 해도 될까요", "what": "rm x", "timeout": 600})
    rc, d = pj("wait", str(j1), "--timeout", "10")
    check("답 필요하면 2", rc == 2 and (d.get("need") or {}).get("kind") == "ask", (c, a, rc, d))
    c, d = call("/jobs/%d?need=1" % j1)
    check("?need=1 에 need", c == 200 and d["job"].get("need", {}).get("id") == a.get("id"), d)
    rc, d = pj("ls")
    check("ls 에 내 답 표시", any(j["id"] == j1 and j["need"] for j in d["jobs"]), d)

    rc, d = pj("stop", str(j1))
    check("stop", rc == 0 and d["stopped"] == [j1], d)
    rc, d = pj("wait", str(j1))
    check("취소된 일 wait 는 1", rc == 1 and d.get("status") == "canceled", d)
    rc, d = pj("stop", "--all")
    check("stop --all", rc == 0 and isinstance(d.get("stopped"), list), d)

    # 2) 끝까지: 맡기기 → 기다리기 → 이어 말하기 → 기록
    call("/worker", {"action": "resume"})
    rc, d = pj("capture", "%s 에서 사진 정리해 줘" % (T + "/proj"))
    j2 = (d.get("jobs") or [0])[0]
    rc, d = pj("wait", str(j2), "--timeout", "90", timeout=150)
    check("wait 끝나면 0", rc == 0 and d.get("status") == "done", (rc, d))
    rc, d = pj("followup", str(j2), "날짜를 12일로 바꿔 줘")
    check("followup 끝난 일은 같은 대화로", rc == 0 and d.get("how") == "followup", d)
    rc, d = pj("wait", str(j2), "--timeout", "90", timeout=150)
    check("이어 시킨 것도 끝남", rc == 0, (rc, d))
    rc, d = pj("logs", str(j2))
    check("logs --json", rc == 0 and isinstance(d.get("lines"), list) and d.get("live") is True, d)
    rc, out, _ = plop("logs", str(j2), "--filter", "zzz-없는-글")
    check("logs --filter 걸러짐", rc == 0 and "zzz" not in out, out)
    c, d = call("/jobs/%d/log" % j2)
    check("/log 꼴", c == 200 and {"lines", "next", "exists", "running"} <= set(d), d)
    # cli-log-1211 /jobs/N/log 은 term 의 job_out 으로 읽는다
    lv = DATA + "/run/live/99901"
    os.makedirs(lv, exist_ok=True)
    body = (json.dumps({"type": "assistant", "message": {"content": [{"type": "text", "text": "안녕"}]}}, ensure_ascii=False) + "\n"
            + json.dumps({"type": "result", "result": "다 됐어요"}, ensure_ascii=False) + "\n덜 쓴 줄")
    open(lv + "/out.jsonl", "w").write(body)
    open(lv + "/rc", "w").write("0")
    c, d = call("/jobs/99901/log?from=0")
    check("/log 줄 풀기(끝난 일은 덜 쓴 줄까지)", c == 200 and d["lines"] == ["말 · 안녕", "끝 · 다 됐어요", "덜 쓴 줄"] and d["alive"] is False
          and d["exit"] == 0 and d["next"] == len(body.encode()), d)
    c, t = call("/term/job/99901?since=0&wait=0")
    check("/term/job 과 같은 곳", c != 200 or (t["data"] == body and t["next"] == d["next"]), (c, t))
    t0 = time.time()
    c, d = call("/jobs/99901/log?from=%d&wait=5" % len(body.encode()))
    check("끝난 일은 wait 안 기다림", c == 200 and d["lines"] == [] and time.time() - t0 < 3, d)
    c, d = call("/jobs/99902/log?from=0")
    check("기록 없는 일", c == 200 and d["exists"] is False, d)
    c, d = call("/jobs/%d/log" % j2) if False else (None, None)
    req = urllib.request.Request(BASE + "/jobs/%d/log" % j2, headers={"X-Forwarded-For": "1.2.3.4"})
    try:
        urllib.request.urlopen(req, timeout=10)
        code = 200
    except urllib.error.HTTPError as e:
        code = e.code
    check("/log 는 Mac 안에서만", code == 403, code)

    # 3) 일·폴더 → 줄
    c, w = call("/cli/where?job=%d" % j2)
    check("where job", c == 200 and "found" in w, w)
    rc, d = pj("open", str(j2))
    check("open 일번호 → 웹 #open=job", rc == 0 and d["url"].endswith("#open=job:%d" % j2) and "#open=job:%d" % j2 in calls(), (d, calls()))
    rc, d = pj(T + "/proj")
    if w.get("found"):
        check("폴더 → 그 줄 열기", rc == 0 and d.get("found") and "#open=thread:%d" % w["thread"] in d.get("url", ""), d)
    else:
        check("폴더(줄 없음) → 맡기기 창", rc == 0 and d.get("url", "").startswith("hub://quick?text="), d)
    other = T + "/never"
    os.makedirs(other)
    rc, d = pj("open", other)
    check("모르는 폴더 → hub://quick 맡기기 창", rc == 0 and d.get("url", "").startswith("hub://quick?text=") and not d.get("found"), d)
    check("없는 폴더는 1", plop("open", T + "/nope")[0] == 1)

    # 4) 지우기
    if w.get("found"):
        rc, d = pj("rm", str(j2))
        check("rm → 최근 삭제", rc == 0 and d.get("ok"), d)
        c, tr = call("/trash")
        check("최근 삭제된 항목에 있음", w["thread"] in [t["id"] for t in tr.get("threads") or []], tr)
    else:
        rc, d = pj("rm", str(j2))
        check("rm: 줄 없으면 1과 까닭", rc == 1 and "줄" in d.get("error", ""), d)
    check("rm 번호 없음 1", plop("rm")[0] == 1)

    # 5) 설정
    rc, d = pj("config", "set", "cli_test.n", "3")
    check("config set → 다시 읽기·백업", rc == 0 and d.get("ok") and d.get("restart_needed") == [] and os.path.exists(d.get("backup") or ""), d)
    rc, d = pj("config", "get", "cli_test.n")
    check("config get", rc == 0 and d.get("value") == 3, d)
    rc, d = pj("config", "set", "cli_test.n", "4")
    check("백업은 600", rc == 0 and d.get("backup") and os.path.exists(d["backup"]) and oct(os.stat(d["backup"]).st_mode)[-3:] == "600", d)
    rc, d = pj("config", "set", "roles", '"틀린 값"')
    now = json.load(open(DATA + "/config.json"))
    check("틀린 값은 400·원래대로", rc == 1 and "roles" not in now and now["cli_test"]["n"] == 4, (d, now))
    rc, d = pj("config", "set", "work_dir", json.dumps(T + "/Work2"))
    check("work_dir 는 다시 켜야 함", rc == 0 and d.get("restart_needed") == ["work_dir"], d)
    rc, d = pj("config", "set", "keybox.api_token_name", "x")
    rc, d = pj("config", "get", "keybox.api_token_name")
    check("비밀 같은 키는 가림", d.get("value") == "(가려 둠)", d)
    rc, d = pj("config", "get", "없는.칸")
    check("없는 칸 1", rc == 1, d)
    with open(DATA + "/config.json", "w") as f:
        f.write("{ 깨짐")
    c, d = call("/config/reload", {})
    check("깨진 파일 reload 400", c == 400 and "적용하지 않았어요" in d.get("error", ""), (c, d))
    json.dump(now, open(DATA + "/config.json", "w"))
    check("고친 뒤 reload 200", call("/config/reload", {})[0] == 200)

    # 6) 터미널 명령 링크 (가짜 집 폴더)
    c, d = call("/cli")
    check("GET /cli 처음엔 꺼짐", c == 200 and d["installed"] is False and d["path"] == HOME + "/.local/bin/plop", d)
    c, d = call("/cli", {"on": True})
    check("POST /cli on → 링크", c == 200 and d["installed"] and os.path.islink(HOME + "/.local/bin/plop")
          and os.path.realpath(HOME + "/.local/bin/plop") == os.path.realpath(PLOP), d)
    check("on 두 번도 그대로", call("/cli", {"on": True})[1].get("installed") is True)
    c, d = call("/cli", {"on": False})
    check("POST /cli off → 지움", c == 200 and not d["installed"] and not os.path.lexists(HOME + "/.local/bin/plop"), d)
    open(HOME + "/.local/bin/plop", "w").write("남의 파일")
    c, d = call("/cli", {"on": True})
    check("남의 파일은 409·그대로", c == 409 and open(HOME + "/.local/bin/plop").read() == "남의 파일", (c, d))
    c, d = call("/cli", {"on": False})
    check("off 도 남의 파일은 안 지움", c == 200 and os.path.exists(HOME + "/.local/bin/plop"), d)
    check("on 이 bool 아니면 400", call("/cli", {"on": "yes"})[0] == 400)

    # 7) 작업 자리
    rc, d = pj("site", "ls")
    check("site ls", rc == 0 and isinstance(d.get("items"), list), d)
    rc, d = pj("site", "clean", "--dry")
    check("site clean --dry → /site/space", rc == 0 and "n" in d and "old" in d, d)
    rc, d = pj("site", "clean", "--days", "5")
    check("site clean → /site/clean", rc == 0 and d.get("ok") and "cleaned" in d, d)
    rc, out, _ = plop("site", "rm", str(j2))
    check("site rm (자리 없음)", rc == 0 and "없어요" in out, out)

    # 8) 키·짝짓기·서버
    rc, d = pj("capture", "키 시험", extra={"HUB_KEY": "wrong-key"})
    check("틀린 HUB_KEY 는 1", rc == 1 and d.get("status") == 401, d)
    rc, d = pj("capture", "키 시험", extra={"HUB_KEY": "틀린키"})
    check("영문 아닌 HUB_KEY 는 1", rc == 1 and "HUB_KEY" in d.get("error", ""), d)
    for i in range(7):
        pj("config", "set", "cli_test.n", str(i))
    left = [x for x in os.listdir(DATA) if x.startswith("config.json.bak-cli-")]
    check("백업은 5개까지", len(left) <= 5, left)
    rc, out, _ = plop("pair")
    check("pair: qrencode 없으면 연결 화면", (rc == 0 and "/internal/link/page" in calls()) or "qrencode" not in out, (rc, out))
    rc, d = pj("pair")
    check("pair --json: 연결 꺼짐이면 1", rc == 1, d)
    rc, d = pj("server", "stop")
    rc2, d2 = pj("server", "start")
    cl = calls()
    check("server stop/start → launchctl", rc == 0 and rc2 == 0 and "bootout gui/%d/test.plop" % os.getuid() in cl
          and "bootstrap gui/%d" % os.getuid() in cl, (d, d2, cl))
    check("server 모르는 말 1", plop("server", "boom")[0] == 1)
    check("help 0", plop("--help")[0] == 0)
    rc, d = pj("server", "restart")
    check("server restart → POST /worker restart", rc == 0 and d.get("restart") == "pending", d)
finally:
    srv.terminate()
    try:
        srv.wait(10)
    except Exception:
        srv.kill()

print("\n%d개 실패" % len(bad) if bad else "\n모두 통과")
sys.exit(1 if bad else 0)
