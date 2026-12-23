"""터미널·파일·작업 자리 옵션·포트·미리보기 시험 (po3-terminal-1211). 진짜 AI 를 부르지 않는다.
python3 tests/term_files_1211_test.py [묶음 이름…]   (묶음: term files site ports preview, 비우면 모두)"""
import base64, json, os, shutil, signal, socket, subprocess, sys, tempfile, time, urllib.error, urllib.request
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "tests"))
from _kit import free_port  # noqa
import wsock  # noqa

OK, BAD = 0, []
WANT = set(sys.argv[1:]) or {"term", "files", "site", "ports", "preview"}


def check(n, c, i=""):
    global OK
    if c:
        OK += 1
    else:
        BAD.append(n)
        print("실패:", n, str(i)[:600])


S = os.path.realpath(tempfile.mkdtemp(prefix="po3term-"))
os.makedirs(S + "/data/secrets")
os.makedirs(S + "/Work/drafts")
OUT = os.path.realpath(tempfile.mkdtemp(prefix="po3out-"))   # 작업 폴더 밖
CONF = {"report_gate": {"off": True}, "next_actions": {"off": True},
        "engines": {"claude": {"type": "claude_code", "bin": "/usr/bin/false"}, "gemini": {"type": "agy", "bin": "/usr/bin/false"}},
        "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude"]}}
json.dump(CONF, open(S + "/data/config.json", "w"), ensure_ascii=False)
port = free_port()
env = dict(os.environ, PLOP_DATA=S + "/data", PLOP_CONFIG=S + "/data/config.json", PLOP_WORK_DIR=S + "/Work", PLOP_SERVER_PORT=str(port),
           PLOP_ADDONS="0", PLOP_SIGNALS="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_AWAKE="0", PLOP_CARDS=HERE + "/tests/cards-test.json",
           PYTHONDONTWRITEBYTECODE="1", SHELL="/bin/zsh", PLOP_SITE_ROOT=S + "/sites", PLOP_BROWSER_DRY="1")
for _k in ("GEMINI_API_KEY", "GOOGLE_API_KEY"):
    env.pop(_k, None)
B = "http://127.0.0.1:%d" % port
SRV = {"p": None}


def start():
    log = open(S + "/server.log", "a")
    SRV["p"] = subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], cwd=HERE, env=env, stdout=log, stderr=log)
    for _ in range(120):
        try:
            if call("/health")[0] == 200:
                return
        except Exception:
            pass
        time.sleep(0.25)
    raise SystemExit("서버가 안 켜짐: " + open(S + "/server.log").read()[-2000:])


def stop():
    p = SRV["p"]
    if p and p.poll() is None:
        p.terminate()
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            p.kill()


def call(path, body=None, method=None, raw=False, timeout=40):
    req = urllib.request.Request(B + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method=method or ("POST" if body is not None else "GET"))
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            b = r.read()
            return r.status, (b if raw else json.loads(b.decode() or "{}"))
    except urllib.error.HTTPError as e:
        b = e.read()
        try:
            return e.code, json.loads(b.decode() or "{}")
        except ValueError:
            return e.code, b


def read_until(tid, mark, secs=15):
    pos, got, end = 0, "", time.time() + secs
    while time.time() < end:
        c, j = call("/term/%s?since=%d&wait=3" % (tid, pos))
        if c != 200:
            return got + " [%s %s]" % (c, j)
        got += j["data"]
        pos = j["next"]
        if mark in got:
            break
        if not j["alive"] and not j["data"]:
            break
    return got


def git(d, *a):
    subprocess.run(["git", "-C", d] + list(a), capture_output=True, check=True,
                   env=dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t"))


try:
    start()
    c, h = call("/health")
    feats = h.get("features") or {}

    # ------------------------------------------------------------------ 1. 터미널
    if "term" in WANT:
        check("health features.term", feats.get("term") == 1, feats)
        check("health disk", isinstance(h.get("disk"), dict) and h["disk"].get("free_gb", -1) >= 0, h.get("disk"))
        c, j = call("/term", {"where": "path:" + S + "/Work", "cols": 90, "rows": 20, "title": "시험"})
        check("터미널 열기", c == 200 and j.get("id", "").startswith("t"), (c, j))
        tid = j.get("id", "")
        call("/term/%s/input" % tid, {"data": "echo plop-$((40+2)) $PLOP_TERM; pwd\n"})
        got = read_until(tid, "plop-42 " + tid)
        check("echo 왕복(긴 폴링)", "plop-42 " + tid in got, got[-400:])
        check("작업 폴더에서 열림", (S + "/Work") in got, got[-300:])
        c, j = call("/term/%s/resize" % tid, {"cols": 120, "rows": 40})
        check("크기 바꾸기", c == 200, (c, j))
        # 웹소켓
        try:
            ws = wsock.WS.connect("ws://127.0.0.1:%d/term/%s/ws?since=-1" % (port, tid))
            ws.send(json.dumps({"type": "input", "data": "echo ws-$((6*7))\n"}))
            got, end = "", time.time() + 10
            ws.sock.settimeout(10)
            while "ws-42" not in got and time.time() < end:
                m = ws.recv()
                got += json.loads(m).get("data", "") if isinstance(m, str) else ""
            check("웹소켓 왕복", "ws-42" in got, got[-300:])
            ws.close()
        except Exception as e:
            check("웹소켓 왕복", False, repr(e))
        try:
            wsock.WS.connect("ws://127.0.0.1:%d/term/%s/ws" % (port, tid), headers={"Origin": "https://evil.example"})
            check("다른 사이트 웹소켓 막기", False, "붙음")
        except wsock.WSClosed as e:
            check("다른 사이트 웹소켓 막기", e.status == 403, e.status)
        c, j = call("/term/" + tid, {"title": "새 이름"})
        check("이름 바꾸기", c == 200 and j["title"] == "새 이름", j)
        c, j = call("/term")
        check("목록", c == 200 and any(t["id"] == tid and t["alive"] for t in j["terms"]), j)
        c, j = call("/term", {"where": "path:" + OUT})
        check("작업 폴더 밖은 Super 만", c == 403, (c, j))
        c, j = call("/term", {"where": "site:999"})
        check("없는 자리", c == 404, (c, j))
        c, j = call("/procs")
        mine = [p for p in j.get("procs", []) if p["id"] == "term:" + tid]
        check("procs 에 터미널", c == 200 and mine and "mem_mb" in mine[0], j)
        check("procs disk", isinstance(j.get("disk"), dict), j)
        c, j = call("/procs/kill", {"pid": os.getpid()})
        check("plop 것 아닌 pid 끄기 막기", c == 403, (c, j))
        # 셸 안에서 띄운 것은 plop 것
        call("/term/%s/input" % tid, {"data": "sleep 300 &\n"})
        time.sleep(1.5)
        call("/term/%s/input" % tid, {"data": 'echo B""G=$!\n'})
        got = read_until(tid, "BG=", 8)
        import re as _re
        m = _re.search(r"BG=(\d+)", got)
        if m:
            time.sleep(5.5)   # ps 기억 5초
            c, j = call("/procs/kill", {"pid": int(m.group(1))})
            check("터미널 아래 프로세스 끄기", c == 200, (c, j))
        else:
            check("터미널 아래 프로세스 끄기", False, got[-200:])
        # 일 출력 (991)
        d = S + "/data/run/live/7"
        os.makedirs(d)
        open(d + "/out.jsonl", "w").write('{"type":"text","text":"안녕"}\n')
        open(d + "/rc", "w").write("0\n")
        c, j = call("/term/job/7?since=0&wait=1")
        check("일 출력 읽기", c == 200 and "안녕" in j["data"] and j["exit"] == 0 and j["alive"] is False, j)
        c, j = call("/term/job/7?since=%d&wait=1" % j["next"])
        check("일 출력 이어 읽기 빔", c == 200 and j["data"] == "", j)
        c, j = call("/term/job/8")
        check("없는 일 출력", c == 200 and j.get("gone") is True, j)
        # 닫기 → 기록 남음, 다시 켜면 끝난 터미널
        c, j = call("/term", {"where": "path:" + S + "/Work"})
        tid2 = j["id"]
        call("/term/%s/input" % tid2, {"data": "echo keep-$((1+1))\n"})
        read_until(tid2, "keep-2")
        c, j = call("/term/%s/close" % tid, {})
        check("닫기", c == 200 and j["alive"] is False, j)
        c, j = call("/term/%s/input" % tid, {"data": "x"})
        check("끝난 터미널엔 못 씀", c == 409, (c, j))
        st = os.stat(S + "/data/term/%s.log" % tid2)
        check("기록 0600", oct(st.st_mode & 0o777) == "0o600", oct(st.st_mode))
        stop()
        start()
        c, j = call("/term/%s?since=0&wait=0" % tid2)
        check("다시 켠 뒤 기록 보임·끝난 터미널", c == 200 and "keep-2" in j["data"] and j["alive"] is False and j["exit"] == "restart", j)
        # 하루 지난 끝난 기록 치움
        sys.path.insert(0, HERE)
        mp = S + "/data/term/%s.json" % tid
        m = json.load(open(mp))
        m["last"] = time.time() - 2 * 86400
        json.dump(m, open(mp, "w"))
        stop()
        start()
        check("하루 지난 기록 치움", not os.path.exists(mp) and os.path.exists(S + "/data/term/%s.json" % tid2), os.listdir(S + "/data/term"))

        # 515 ai_hook 끝남·기다림
        hk = os.path.join(HERE, "tools", "ai_hook.py")
        e2 = dict(os.environ, PLOP_URL=B, PLOP_TERM=tid2, PLOP_DATA=S + "/data")   # 기다림 표시 파일(data/waiting)도 시험 폴더에
        e2.pop("PLOP_INSIDE", None)   # 이 시험 프로세스 자신의 env 만 치운다. 터미널 셸은 term.py 가 치운다
        r = subprocess.run([sys.executable, hk, "--event", "notify", "--app", "claude"], input='{"cwd":"/x/myproj","message":"허락해 주세요"}',
                           capture_output=True, text=True, env=e2, timeout=20)
        c, j = call("/term")
        check("ai_hook 기다림 → 터미널 표시", r.returncode == 0 and r.stdout == "" and any(t["id"] == tid2 and t["ai"] == "waiting" for t in j["terms"]), (r, j))
        c, j = call("/msgs?agent=claude-code")
        check("ai_hook 기다림 → plop 알림", "myproj" in json.dumps(j, ensure_ascii=False), j)
        r = subprocess.run([sys.executable, hk, "--event", "stop"], input="{}", capture_output=True, text=True,
                           env=dict(e2, PLOP_URL="http://127.0.0.1:9"), timeout=20)
        check("plop 꺼져도 조용히 0", r.returncode == 0 and r.stdout == "", r)
        e3 = dict(e2, CLAUDE_CODE_ENTRYPOINT="claude-desktop")
        e3.pop("PLOP_TERM", None)
        subprocess.run([sys.executable, hk, "--event", "stop"], input='{"cwd":"/x/deskproj"}', capture_output=True, text=True, env=e3, timeout=20)
        c, j = call("/msgs?agent=claude-code")
        check("데스크톱 앱 세션 끝남은 안 보냄", "deskproj" not in json.dumps(j, ensure_ascii=False), j)
        HM = tempfile.mkdtemp(prefix="po3home-")
        r = subprocess.run([sys.executable, hk, "install", "claude"], capture_output=True, text=True, env=dict(os.environ, HOME=HM), timeout=20)
        st = json.load(open(HM + "/.claude/settings.json"))
        check("install 이 끝남·기다림 훅도", all(k in st["hooks"] for k in ("PermissionRequest", "Stop", "Notification")), st)
        subprocess.run([sys.executable, hk, "uninstall", "claude"], capture_output=True, text=True, env=dict(os.environ, HOME=HM), timeout=20)
        st = json.load(open(HM + "/.claude/settings.json"))
        check("uninstall 이 다 뺌", "hooks" not in st, st)
        # 권한 훅만 먼저 켜 둔 설정 + 사용자가 따로 둔 Stop 훅: install 은 끝남·기다림만 더하고 남의 것은 그대로
        subprocess.run([sys.executable, hk, "install", "claude"], capture_output=True, text=True, env=dict(os.environ, HOME=HM), timeout=20)
        st = json.load(open(HM + "/.claude/settings.json"))
        st["hooks"]["Stop"] = [{"hooks": [{"type": "command", "command": "echo mine"}]}]
        st["hooks"].pop("Notification")
        json.dump(st, open(HM + "/.claude/settings.json", "w"))
        r = subprocess.run([sys.executable, hk, "install", "claude"], capture_output=True, text=True, env=dict(os.environ, HOME=HM), timeout=20)
        st = json.load(open(HM + "/.claude/settings.json"))
        check("권한 훅만 있으면 끝남·기다림만 더함", len(st["hooks"]["PermissionRequest"]) == 1 and len(st["hooks"]["Stop"]) == 2
              and st["hooks"]["Stop"][0]["hooks"][0]["command"] == "echo mine" and len(st["hooks"]["Notification"]) == 1, (r.stdout, st))
        r = subprocess.run([sys.executable, hk, "install", "claude"], capture_output=True, text=True, env=dict(os.environ, HOME=HM), timeout=20)
        check("다시 install 은 그대로", "이미" in r.stdout and json.load(open(HM + "/.claude/settings.json")) == st, r.stdout)
        subprocess.run([sys.executable, hk, "uninstall", "claude"], capture_output=True, text=True, env=dict(os.environ, HOME=HM), timeout=20)
        st = json.load(open(HM + "/.claude/settings.json"))
        check("uninstall 은 남의 훅을 남김", st.get("hooks") == {"Stop": [{"hooks": [{"type": "command", "command": "echo mine"}]}]}, st)
        shutil.rmtree(HM, ignore_errors=True)

    # ------------------------------------------------------------------ 2. 파일
    if "files" in WANT:
        W = S + "/Work"
        os.makedirs(W + "/proj/sub")
        os.makedirs(W + "/proj/node_modules/x")
        os.makedirs(W + "/proj/.git")
        open(W + "/proj/a.txt", "w").write("hello\nworld TODO here\n")
        open(W + "/proj/sub/b.md", "w").write("# 제목\ntodo 소문자\n")
        open(W + "/proj/.env", "w").write("KEY=비밀\n")
        open(W + "/proj/secrets.json", "w").write("{}")
        open(W + "/proj/pic.png", "wb").write(b"\x89PNG\r\n\x1a\n" + b"\0" * 100)
        P = "path:" + W + "/proj"
        check("health features.files", feats.get("files") == 1, feats)
        c, j = call("/files?where=%s" % urllib.request.quote(P))
        names = {x["name"]: x for x in j.get("items", [])}
        check("목록", c == 200 and "a.txt" in names and "sub" in names and names["sub"]["dir"], j)
        check(".git 숨김", ".git" not in names, list(names))
        check("node_modules 접힘", names.get("node_modules", {}).get("folded") is True, names.get("node_modules"))
        check("비밀은 자물쇠", names.get(".env", {}).get("locked") is True and names.get("secrets.json", {}).get("locked") is True, names)
        c, j = call("/files/read?where=%s&path=a.txt" % urllib.request.quote(P))
        check("읽기", c == 200 and j["text"].startswith("hello") and j.get("etag"), j)
        et = j.get("etag")
        c, j = call("/files/read?where=%s&path=.env" % urllib.request.quote(P))
        check("비밀 읽기 거절", c == 403, (c, j))
        c, j = call("/files/read?where=%s&path=pic.png" % urllib.request.quote(P))
        check("그림은 종류·크기만", c == 200 and j.get("text") is None and j.get("kind") == "image" and j.get("size") == 108, j)
        c, j = call("/files/read?where=%s&path=../../../etc/hosts" % urllib.request.quote(P))
        check("밖으로 나가기 막기", c == 403, (c, j))
        # 고쳐 저장 (528·530·532)
        c, j = call("/files/write", {"where": P, "path": "a.txt", "text": "hello2\n", "etag": et})
        check("etag 맞으면 저장", c == 200 and j.get("etag") and j["etag"] != et, (c, j))
        et2 = j.get("etag")
        c, j = call("/files/write", {"where": P, "path": "a.txt", "text": "옛 판에서\n", "etag": et})
        check("etag 다르면 409", c == 409 and j.get("text") == "hello2\n" and j.get("etag") == et2 and "먼저" in j.get("say", ""), (c, j))
        prev = os.listdir(S + "/data/files/prev") if os.path.isdir(S + "/data/files/prev") else []
        check("앞 판 data/files/prev", len(prev) == 1, prev)
        for k in range(4):
            c, j = call("/files/write", {"where": P, "path": "a.txt", "text": "v%d\n" % k, "etag": et2})
            et2 = j.get("etag")
        check("앞 판 3개까지", len([x for x in os.listdir(S + "/data/files/prev")]) == 3, os.listdir(S + "/data/files/prev"))
        c, j = call("/files/write", {"where": P, "path": ".env", "text": "x", "etag": ""})
        check("비밀 쓰기 거절", c == 403, (c, j))
        c, j = call("/files/write", {"where": P, "path": "new.txt", "text": "새 파일\n"})
        check("새 파일 쓰기(etag 없음)", c == 200 and open(W + "/proj/new.txt").read() == "새 파일\n", (c, j))
        # 바깥 변경 알림
        c, j = call("/files/read?where=%s&path=new.txt" % urllib.request.quote(P))
        etn = j["etag"]
        import threading
        threading.Timer(1.0, lambda: open(W + "/proj/new.txt", "a").write("밖에서\n")).start()
        t0 = time.time()
        c, j = call("/files/watch?where=%s&path=new.txt&etag=%s&wait=8" % (urllib.request.quote(P), urllib.request.quote(etn)))
        check("바깥 변경 알림", c == 200 and j.get("changed") is True and j.get("etag") != etn and time.time() - t0 < 6, (c, j))
        # 찾기 (676)
        c, j = call("/files/search?where=%s&q=todo" % urllib.request.quote(P))
        hits = {(x["path"], x["line"]) for x in j.get("hits", [])}
        check("찾기(대소문자 무시)", c == 200 and ("sub/b.md", 2) in hits and not any(p == ".env" for p, _ in hits), j)
        c, j = call("/files/search?where=%s&q=todo&case=1" % urllib.request.quote(P))
        check("찾기 case=1", c == 200 and {x["path"] for x in j["hits"]} == {"sub/b.md"}, j)
        c, j = call("/files/search?where=%s&q=TODO&glob=*.txt" % urllib.request.quote(P))
        check("찾기 glob", c == 200 and {x["path"] for x in j["hits"]} <= {"a.txt"}, j)
        # 이름 바꾸기·휴지통
        c, j = call("/files/rename", {"where": P, "path": "new.txt", "to": "renamed.txt"})
        check("이름 바꾸기", c == 200 and os.path.exists(W + "/proj/renamed.txt"), (c, j))
        c, j = call("/files/rename", {"where": P, "path": "renamed.txt", "to": "../밖.txt"})
        check("이름에 경로 못 씀", c == 400, (c, j))
        c, j = call("/files/trash", {"where": P, "path": "renamed.txt"})
        tr = j.get("to", "")
        check("휴지통(_정리대기)", c == 200 and "_정리대기" in tr and os.path.exists(tr) and not os.path.exists(W + "/proj/renamed.txt"), (c, j))
        log = open(W + "/_정리대기/이동기록.txt", encoding="utf-8").read() if os.path.exists(W + "/_정리대기/이동기록.txt") else ""
        check("이동기록", "renamed.txt" in log, log)
        c, j = call("/files/trash", {"where": P, "path": ".env"})
        check("비밀 휴지통 거절", c == 403, (c, j))
        # 넣기 (525)
        c, j = call("/files/put", {"where": P, "path": "sub", "files": [{"name": "c.txt", "data": base64.b64encode(b"put!").decode()}]})
        check("파일 넣기", c == 200 and open(W + "/proj/sub/c.txt").read() == "put!", (c, j))
        c, j = call("/files/put", {"where": P, "path": "sub", "files": [{"name": "c.txt", "data": base64.b64encode(b"two").decode()}]})
        check("같은 이름은 새 이름", c == 200 and j["saved"][0] != "sub/c.txt" and open(W + "/proj/sub/c.txt").read() == "put!", (c, j))
        # zip
        c, b = call("/files/zip?where=%s" % urllib.request.quote(P), raw=True)
        import io, zipfile
        try:
            z = zipfile.ZipFile(io.BytesIO(b))
            nl = z.namelist()
            check("zip", "proj/a.txt" in nl and "proj/sub/b.md" in nl, nl)
            check("zip 에 비밀·.git·node_modules 없음", not any(".env" in n or "secrets" in n or ".git/" in n or "node_modules" in n for n in nl), nl)
        except Exception as e:
            check("zip", False, (c, repr(e), b[:200]))
        c, j = call("/files?where=%s" % urllib.request.quote("path:" + OUT))
        check("밖 폴더 목록은 Super 만", c == 403, (c, j))

    # ------------------------------------------------------------------ 3. 작업 자리 옵션·프로젝트 규칙
    if "site" in WANT:
        from urllib.parse import quote as _q
        check("health features.siteopts", feats.get("siteopts") == 1, feats)
        R = S + "/Work/repo"
        os.makedirs(R + "/node_modules/left")
        open(R + "/package.json", "w").write('{"scripts": {"dev": "vite", "test": "vitest"}}')
        open(R + "/package-lock.json", "w").write("{}")
        open(R + "/.nvmrc", "w").write("20\n")
        open(R + "/local.cfg", "w").write("x=1\n")
        open(R + "/.gitignore", "w").write("node_modules\nlocal.cfg\n")
        git(R, "init", "-q", "-b", "main")
        git(R, "add", "-A")
        git(R, "commit", "-qm", "init")
        PJ = "/project/" + _q("앱")
        c, j = call(PJ + "/rules", {"dir": R, "setup": ["echo hi"], "shared": ["node_modules", "local.cfg"], "pr": "never", "branch_prefix": "feat/x-"})
        check("규칙 저장", c == 200 and j["rules"]["pr"] == "never" and j["dir"] == R and j["rules"]["setup"] == ["echo hi"], (c, j))
        c, j = call(PJ + "/rules")
        check("규칙 읽기", c == 200 and j["rules"]["branch_prefix"] == "feat/x-" and j["repo"] is None, (c, j))
        c, j = call(PJ + "/rules", {"pr": "maybe"})
        check("틀린 pr 400", c == 400, (c, j))
        c, j = call(PJ + "/rules", {"shared": ["../밖"]})
        check("shared 밖 경로 400", c == 400, (c, j))
        c, j = call(PJ + "/rules/guess")
        check("짐작", c == 200 and j["setup"] == ["npm ci"] and j["term"] == "nvm use" and "node_modules" in j["shared"], j)
        open(R + "/plop.json", "w").write('{"setup": "make x", "pr": "ask"}')
        c, j = call(PJ + "/rules")
        check("plop.json 이 먼저", c == 200 and j["rules"]["setup"] == ["make x"] and j["rules"]["pr"] == "ask" and j["plop"]["pr"] == "never", j)
        open(R + "/plop.json", "w").write('{"setup": ')
        c, j = call(PJ + "/rules")
        check("깨진 plop.json 한 줄", c == 200 and "plop.json" in j.get("repo_error", ""), j)
        os.remove(R + "/plop.json")
        # pr:"never" 면 expert 결과 단추에 PR 만들기가 없음(plop.json 이 ask 면 다시 있음)
        _ex = ("import json, expert\n"
               "expert._off = lambda: False\nexpert._conf = lambda: {'buttons': True}\n"
               "expert._sites = lambda n: [{'origin': %r}]\nexpert._gh_repo = lambda o: 'a/b'\n"
               "print(json.dumps([x['id'] for x in expert._more([], {'id': 1}, None, None)]))" % R)
        def _btns():
            r = subprocess.run([sys.executable, "-c", _ex], cwd=HERE, env=env, capture_output=True, text=True, timeout=60)
            try:
                return json.loads(r.stdout.strip().splitlines()[-1])
            except (ValueError, IndexError):
                return r.stderr[-300:]
        b1 = _btns()
        open(R + "/plop.json", "w").write('{"pr": "ask"}')
        b2 = _btns()
        os.remove(R + "/plop.json")
        check("pr never 면 PR 단추 없음", isinstance(b1, list) and "x_diff" in b1 and "x_pr" not in b1, b1)
        check("pr ask 면 PR 단추 있음", isinstance(b2, list) and "x_pr" in b2, b2)
        c, j = call("/project/" + _q("없는것") + "/rules/guess")
        check("폴더 모르는 프로젝트 404", c == 404, (c, j))
        # 맡길 때 자리 옵션: 시험은 기록 파일에 바로 적는다(맡기기는 진짜 AI 를 부름)
        json.dump({"jobs": {"101": "direct", "103": "reuse:102"}}, open(S + "/data/siteopts.json", "w"))
        wenv = dict(env)

        def ws_open(jid):
            r = subprocess.run([sys.executable, os.path.join(HERE, "worksite.py"), "open", R, str(jid)], capture_output=True, text=True, env=wenv, timeout=120)
            return r.returncode, r.stdout + r.stderr
        rc, o = ws_open(102)
        check("새 자리 + 가지 접두", rc == 0 and "가지 feat/x-102" in o, o)
        site102 = [l for l in o.splitlines() if l.startswith("자리: ")][0][4:].strip() if rc == 0 else ""
        check("shared 폴더·파일 링크", os.path.islink(site102 + "/node_modules") and os.path.islink(site102 + "/local.cfg"), os.listdir(site102) if site102 else o)
        check("준비 명령 안내(plop 쪽 규칙)", "echo hi" in o, o)
        rc, o = ws_open(101)
        check("direct 는 자리 없이", rc == 1 and "원본에서" in o, o)
        rc, o = ws_open(103)
        check("reuse:102 는 그 자리·가지", rc == 0 and site102 in o and "feat/x-102" in o, o)
        c, j = call("/site/options")
        ids = [x["id"] for x in j.get("options", [])]
        check("이어 쓸 가지 목록", c == 200 and ids[:2] == ["new", "direct"] and "reuse:103" in ids, j)
        c, j = call("/site/103/branch", {"name": "feat/새-이름"})
        br = subprocess.run(["git", "-C", R, "branch", "--list"], capture_output=True, text=True).stdout
        check("가지 이름 바꾸기", c == 200 and "feat/새-이름" in br and "feat/x-102" not in br, (c, j, br))
        rec = json.load(open(S + "/data/site/103.json"))
        check("기록도 새 이름", rec["sites"][0]["branch"] == "feat/새-이름", rec)
        c, j = call("/site/103/branch", {"name": "bad..name"})
        check("틀린 가지 이름 400", c == 400, (c, j))
        c, j = call("/site/9999/branch", {"name": "ok-name"})
        check("가지 없는 일 404", c == 404, (c, j))
        c, j = call("/jobs/9999/followup", {"text": "x", "site": "weird"})
        check("이어 말하기 site 칸(없는 일 404)", c == 404, (c, j))
        c, j = call("/term", {"where": "project:앱", "profile": True})
        got = read_until(j.get("id", ""), "nvm", 8) if c == 200 else str(j)
        check("터미널 프로필(짐작 명령)", c == 200 and "nvm use" in got, got[-300:])
        if c == 200:
            call("/term/%s/close" % j["id"], {})


    # ------------------------------------------------------------------ 4. 포트·스크립트·빠른 말
    if "ports" in WANT:
        from urllib.parse import quote as _q
        check("health features.ports·quick", feats.get("ports") == 1 and feats.get("quick") == 1, feats)
        W2 = S + "/Work/web"
        os.makedirs(W2)
        open(W2 + "/index.html", "w").write('<html><body><a href="/x.html">x</a> plop-proxy-ok</body></html>')
        open(W2 + "/package.json", "w").write('{"scripts": {"dev": "vite", "test": "vitest"}}')
        open(W2 + "/Makefile", "w").write("build:\n\techo b\n.PHONY: build\n")
        open(W2 + "/plop.json", "w").write('{"scripts": {"hello": "echo hi-$((2+3))"}}')
        PW = "/project/" + _q("웹")
        call(PW + "/rules", {"dir": W2})
        c, j = call(PW + "/scripts")
        names = [x["name"] for x in j.get("scripts", [])]
        check("스크립트 찾기", c == 200 and {"dev", "test", "build", "hello"} <= set(names), j)
        c, j = call(PW + "/scripts/run", {"name": "hello"})
        got = read_until(j.get("term", ""), "hi-5", 10) if c == 200 else str(j)
        check("스크립트 실행 → 터미널", c == 200 and "hi-5" in got, got[-300:])
        c, j = call(PW + "/scripts/run", {"name": "없음"})
        check("없는 스크립트 404", c == 404, (c, j))
        # 터미널에서 띄운 개발 서버: PORT 를 받고, 목록에 plop 것으로
        c, j = call("/term", {"where": "path:" + W2, "title": "서버"})
        tsv = j["id"]
        call("/term/%s/input" % tsv, {"data": "echo P=$PORT; exec python3 -m http.server $PORT --bind 127.0.0.1\n"})
        got = read_until(tsv, "Serving", 15)
        import re as _re
        m = _re.search(r"P=(\d+)", got)
        sp = int(m.group(1)) if m else 0
        check("터미널에 PORT", sp > 0, got[-300:])
        time.sleep(5.5)
        c, j = call("/ports")
        row = [r for r in j.get("ports", []) if r["port"] == sp]
        check("듣는 포트에 plop 것", c == 200 and row and row[0]["mine"] and row[0].get("term") == tsv and j["ports"][0]["mine"], j)
        # 남의 포트
        ls = socket.socket()
        ls.bind(("127.0.0.1", 0))
        ls.listen(1)
        op = ls.getsockname()[1]
        time.sleep(3.2)
        c, j = call("/ports/kill", {"port": op})
        check("남의 포트 끄기 막기", c == 403, (c, j))
        ls.close()
        # 거쳐 보기
        c, j = call("/ports/share", {"port": sp, "minutes": 5})
        path = j.get("path", "")
        check("거쳐 보기 열기", c == 200 and path.startswith("/p/"), (c, j))
        c, b = call(path, raw=True)
        txt = b.decode("utf-8", "replace") if isinstance(b, bytes) else str(b)
        check("거쳐 보기로 보임", c == 200 and "Directory listing" in txt or "plop-proxy-ok" in txt, (c, txt[:300]))
        c, b = call(path + "index.html", raw=True)
        txt = b.decode("utf-8", "replace") if isinstance(b, bytes) else str(b)
        check("맨 앞 / 주소를 거쳐 보기 아래로", c == 200 and ('href="%sx.html"' % path) in txt, txt[:300])
        c, j = call("/ports")
        row = [r for r in j.get("ports", []) if r["port"] == sp]
        check("목록에 shared", row and row[0].get("shared", {}).get("path") == path, row)
        c, j = call("/ports/share", {"port": sp, "off": True})
        c2, _ = call(path, raw=True)
        check("거쳐 보기 닫기", c == 200 and c2 == 404, (c, c2))
        c, j = call("/ports/share", {"port": op})
        check("듣지 않는 포트 거쳐 보기 404", c == 404, (c, j))
        c, j = call("/ports/kill", {"port": sp})
        check("plop 포트 끄기", c == 200, (c, j))
        # 빠른 말
        c, a1 = call("/quick", {"text": "오늘 할 일 정리해 줘"})
        c2, a2 = call("/quick", {"text": "  메일  보기 ", "project": "회사 업무"})
        check("빠른 말 더하기", c == 200 and c2 == 200 and a2["text"] == "메일 보기" and a2["project"] == "회사 업무", (a1, a2))
        c, j = call("/quick/%s" % a1["id"], {"text": "할 일 정리"})
        check("빠른 말 고치기", c == 200 and j["text"] == "할 일 정리", j)
        c, j = call("/quick/order", {"ids": [a2["id"], a1["id"]]})
        check("차례 바꾸기", c == 200 and [x["id"] for x in j["items"]] == [a2["id"], a1["id"]], j)
        c, j = call("/quick")
        check("빠른 말 목록·제안 칸", c == 200 and len(j["items"]) == 2 and isinstance(j["suggest"], list), j)
        c, j = call("/snippets")
        check("빠른 말 = 자주 쓰는 부탁 한 저장소", c == 200 and [x["id"] for x in j["items"]] == [a2["id"], a1["id"]], j)
        c, j = call("/quick", {"text": "   "})
        check("빈 말 400", c == 400, (c, j))
        c, j = call("/quick/%s/run" % a1["id"], {})
        check("빠른 말 맡기기(=capture)", c == 200 and isinstance(j, dict) and j.get("ok", True) is not False, (c, j))
        c, j = call("/quick/%s/delete" % a2["id"], {})
        c2, j2 = call("/quick")
        check("빠른 말 지우기", c == 200 and len(j2["items"]) == 1, j2)


    # ------------------------------------------------------------------ 5. 미리보기·브라우저·확장
    if "preview" in WANT:
        check("health features.preview", feats.get("preview") == 1, feats)
        D = S + "/Work/drafts"
        open(D + "/page.html", "w").write("<html><body><h1>안녕</h1><script>console.error('일부러 낸 오류'); setTimeout(()=>{throw new Error('던진 오류')},10)</script></body></html>")
        r = subprocess.run(["node", os.path.join(HERE, "tools", "appshot.mjs"), D + "/플롭-77", "후", "시험", "web", D + "/page.html", "--wait", "800"],
                           capture_output=True, text=True, env=dict(env, APPSHOT_FRESH="1"), timeout=170)
        shots = sorted(x for x in os.listdir(D) if x.startswith("플롭-77"))
        import unicodedata as _ud
        shots = [_ud.normalize("NFC", x) for x in shots]
        check("웹 사진 두 장(폰·넓은 화면)", shots == ["플롭-77-후-시험 넓은 화면.jpg", "플롭-77-후-시험.jpg"], (shots, r.stdout[-400:], r.stderr[-400:]))
        cf = S + "/data/shots/console/77.txt"
        check("콘솔 오류 모음", os.path.exists(cf) and "일부러 낸 오류" in open(cf).read() and "콘솔 오류" in r.stdout, (r.stdout[-300:], os.path.exists(cf)))
        r2 = subprocess.run([sys.executable, "-c", "import preview;print(preview.console_line(77))"], cwd=HERE, capture_output=True, text=True, env=env, timeout=30)
        check("결과 한 줄", r2.stdout.startswith("화면 콘솔 오류 "), r2)
        r2 = subprocess.run([sys.executable, "-c", "import preview;print(preview.console_line(78) == '')"], cwd=HERE, capture_output=True, text=True, env=env, timeout=30)
        check("오류 없으면 안 적음", r2.stdout.strip() == "True", r2)
        c, b = call("/jobs/77/live.jpg", raw=True)
        check("마지막 화면", c == 200 and isinstance(b, bytes) and b[:2] == b"\xff\xd8", (c, b[:20]))
        c, j = call("/jobs/78/live.jpg")
        check("찍는 중 아님 404", c == 404, c)
        c, j = call("/browser")
        check("브라우저 자리 보기", c == 200 and j["profile"].endswith("data/browser/profile") and j["ready"] is False, j)
        c, j = call("/browser/login", {"url": "https://example.com/login"})
        check("로그인 창(시험은 띄우지 않음)", c == 200 and j.get("dry") and any(x.startswith("--user-data-dir=") for x in j["cmd"]), (c, j))
        c, j = call("/browser/login", {"url": "file:///etc/hosts"})
        check("http 아닌 주소 400", c == 400, (c, j))
        c, j = call("/addons/panel-example/panel")
        check("확장 보기 창", c == 200 and "보기 창 예제" in j.get("html", "") and j.get("sandbox") == "allow-scripts", (c, str(j)[:200]))
        c, j = call("/addons/newapp/panel")
        check("보기 창 없는 확장 404", c == 404, (c, j))
        code = ("import preview,json;print(json.dumps([sorted(preview.gate_mcp({'computer-use':{}, 'github':{}}, {'id': 1})),"
                "[x['name'] for x in preview.gate_items([{'name':'agent-desktop'},{'name':'pdf'}], {'id': 1})]]))")
        r2 = subprocess.run([sys.executable, "-c", code], cwd=HERE, capture_output=True, text=True, env=env, timeout=30)
        check("Mac 앱 조작 도구는 Super 만", r2.stdout.strip() == '[["github"], ["pdf"]]', r2)
        cs = json.load(open(S + "/data/config.json"))
        cs2 = dict(cs, perm_level="super")
        json.dump(cs2, open(S + "/data/config.json", "w"))
        r2 = subprocess.run([sys.executable, "-c", code], cwd=HERE, capture_output=True, text=True, env=env, timeout=30)
        json.dump(cs, open(S + "/data/config.json", "w"))
        check("Super 면 붙음", r2.stdout.strip() == '[["computer-use", "github"], ["agent-desktop", "pdf"]]', r2)

finally:
    stop()
    shutil.rmtree(OUT, ignore_errors=True)
    if not BAD:
        shutil.rmtree(S, ignore_errors=True)
    else:
        print("서버 기록:", S + "/server.log")

print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
