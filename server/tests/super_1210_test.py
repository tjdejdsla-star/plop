#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""슈퍼권한 모드 시험 (플롭-540, 2026-12-10): 기본은 꺼짐, 켜면 막혔을 파일 고치기·실행이 통과하고 쓴 곳이 일마다 남고,
원본 삭제·외부 전송·배포·인증 정보와 시스템은 개별 확인하고 자체 보호 영역은 차단한다.  python3 tests/super_1210_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub-super-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1", HUB_PROBE="0")
for k in ("HUB_PARALLEL", "PLOP_INSIDE", "HUB_SUPER"):
    env.pop(k, None)
os.makedirs(WORK + "/_AI작업실")
os.makedirs(tmp + "/data")
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
n = 0


def check(name, cond):
    global n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def ask(jid, tool, inp, **extra):
    d = {"tool_name": tool, "tool_input": inp, "job_id": jid}
    d.update(extra)
    return call("/internal/asks", d)[1]


os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK)
import store as store_mod  # noqa: E402
jid = store_mod.Store(tmp + "/data/hub.db").add_job(None, "시험 일", "시험 일", "작업실", [], status="done")

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    check("시험 일 만들기", isinstance(jid, int))

    print("1. 기본은 꺼짐")
    p = call("/permissions")[1]
    check("설정에 슈퍼권한 칸이 있고 꺼져 있다", (p.get("super") or {}).get("on") is False)
    check("/internal/super 도 꺼짐", call("/internal/super")[1].get("on") is False)
    call("/permissions", {"modes": {"write_out": "block"}})
    r = ask(jid, "Write", {"file_path": tmp + "/elsewhere/a.txt", "content": "x"})
    check("꺼져 있으면 금지로 둔 밖 고치기는 거절", r.get("status") == "denied" and not r.get("super"))
    r = ask(jid, "Bash", {"command": "echo hi > " + tmp + "/elsewhere/b.txt"}, sbx_escape="샌드박스 밖", sbx_refuse="거절했어요")
    check("꺼져 있으면 샌드박스 밖 다시 돌리기도 거절", r.get("status") == "denied")

    print("2. 켜면 통과하고 남긴다")
    st, r = call("/permissions", {"super_mode": "yes"})
    check("true/false 가 아니면 막는다", st == 400)
    call("/permissions", {"super_mode": True})
    check("켜짐", call("/internal/super")[1].get("on") is True)
    with open(tmp + "/data/newapp.env", "w") as f:
        f.write("WEB_DIR=%s/web-apps\n" % tmp)
    r = ask(jid, "Bash", {"command": "bash tools/newapp/newapp.sh publish /tmp/a"})
    check("켜져 있어도 누구나 여는 주소로 올리기는 카드로 묻는다", r.get("status") == "pending" and "누구나" in json.dumps(call("/state")[1].get("asks"), ensure_ascii=False))
    r = ask(jid, "Bash", {"command": "osascript -l JavaScript -e 'Application(\"Mail\").outgoingMessages[0].send()'"})
    check("켜져 있어도 메일 앱으로 보내기는 카드로 묻는다", r.get("status") == "pending")
    r = ask(jid, "Write", {"file_path": tmp + "/elsewhere/a.txt", "content": "x"})
    check("금지로 둔 밖 고치기가 통과", r.get("status") == "allowed" and r.get("super") is True)
    r = ask(jid, "Bash", {"command": "echo hi > " + tmp + "/elsewhere/b.txt"}, sbx_escape="샌드박스 밖", sbx_refuse="거절했어요")
    check("샌드박스 밖 다시 돌리기가 통과", r.get("status") == "allowed" and r.get("super") is True)
    j = call("/jobs/%d" % jid)[1]
    su = (j.get("job") or j).get("super") or {}
    check("일 화면에 쓴 횟수와 곳이 보인다", su.get("count") == 2 and any("elsewhere" in x.get("where", "") for x in su.get("places", [])))

    print("3. Super는 일상 작업을 통과시키고 중요한 작업은 이번만 확인한다")
    # Git hook inspection needs a real, empty repository for the -C case.
    subprocess.run(["git", "init", "-q", "--template=", WORK + "/app"], check=True)
    # The approval API classifies these strings. It never runs the commands.
    for cmd in ("git status", "git diff --stat", "git add file.txt", "git commit -m changes",
                "python3 -m pytest", "swift build", "npm install", "npm run build", "npm test",
                "mkdir -p output", "rm -rf .build", "rm -rf node_modules", "xcrun simctl boot device",
                "xcodebuild -scheme Demo build", "xcrun simctl io booted screenshot /tmp/out.png",
                "curl -X POST http://localhost:3000/api/test -d '{}'", "npx tsc --noEmit", "uv run pytest",
                "git fetch origin", "git switch feature", "docker compose up -d", "open preview.html",
                "clasp status", "npx clasp deployments", "clasp -P ./site status", "npm run build:prod", "pnpm run dev", "make build",
                "npx wrangler dev", "xcrun altool --help", "gh release list", "npm run deploy:local",
                "git commit -m 'document clasp push and npm run deploy steps'",
                "git commit -m 'fix firebase deploy documentation'", "git -C app commit -m 'document git push examples'",
                "rg 'example of npm publish here' docs", "npx vercel dev", "vercel build --prod", "netlify build",
                "pnpm dlx vercel@latest inspect preview", "npm install -D vercel", "vercel --help", "npx vercel --help", "vercel env ls",
                "docker build -t app .", "docker buildx build --load .", "xcodebuild -scheme Demo archive"):
        check("일반 작업 허용 " + cmd, ask(jid, "Bash", {"command": cmd}, cwd=WORK).get("status") == "allowed")
    for cmd in ("git push origin main", "sudo pmset -a sleep 0", "rm -rf src", "rm -rf .build ../src",
                "rm -rf .build; rm -rf src", "rm -rf *", "rm -f .env", "git reset --hard HEAD", "git restore .",
                "xcrun simctl erase all", "gh repo delete owner/example --yes", "vercel --prod", "firebase deploy",
                "aws s3 rm s3://example --recursive", "docker system prune -a", "docker compose down -v",
                "terraform apply", "kubectl apply -f project.yml", "npx prisma migrate reset", "pnpm publish",
                "clasp push", "npx clasp deploy", "npx --yes @google/clasp push --force", "clasp update-deployment abc", "clasp -P ./site push",
                "npm run deploy:prod", "pnpm run deploy", "make deploy", "npx wrangler pages deploy dist",
                "fastlane pilot upload", "xcrun altool --upload-app", "bundle exec fastlane deliver",
                "vercel", "npx --yes vercel@latest", "pnpm dlx vercel deploy", "vercel --prebuilt", "vercel env rm API_URL production",
                "netlify deploy --dir build", "npx netlify-cli deploy --alias example", "firebase hosting:channel:deploy demo",
                "docker build --push -t demo .", "docker buildx build --push .", "docker compose push",
                "xcrun xcodebuild -exportArchive -exportOptionsPlist settings.plist",
                "git commit -m 'document deploy' && npx vercel deploy", "echo 'see docs' && firebase deploy"):
        check("중요한 작업은 자동 승인 안 함 " + cmd, ask(jid, "Bash", {"command": cmd}, cwd=WORK).get("status") in ("pending","denied"))
    for tool in ("mcp__files__delete_file","mcp__drive__grant_access","mcp__release__deploy_production"):
        check("중요한 도구는 확인 " + tool, ask(jid,tool,{}).get("status") == "pending")
    check("연결 도구의 일반 빌드는 허용", ask(jid, "mcp__desktop__start_process", {"command": "vercel build"}, cwd=WORK).get("status") == "allowed")
    check("연결 도구의 외부 미리보기는 확인", ask(jid, "mcp__desktop__start_process", {"command": "npx vercel deploy"}, cwd=WORK).get("status") == "pending")
    check("결제 도구는 확인", ask(jid, "mcp__store__confirm_payment", {}).get("status") == "pending")
    check("글로 물은 결제도 확인", call("/internal/asks",{"kind":"명령","job_id":jid,"title":"주문","what":"결제해도 될까요"})[1].get("status") != "allowed")
    os.makedirs(WORK + "/_AI작업실/tmp", exist_ok=True)
    open(WORK + "/_AI작업실/tmp/keep.txt", "w").write("keep")
    r = ask(jid, "Read", {"file_path": WORK + "/.env"})
    check("비밀 파일은 확인", r.get("status") == "pending")
    secret = r["id"]
    check("중요한 일은 일괄 허용하지 않음", secret not in call("/asks/allow", {})[1]["allowed"])
    call("/ask/%d" % secret, {"allow": True, "scope": "job"})
    check("허용은 이번만", ask(jid, "Read", {"file_path": WORK + "/.env"}).get("status") == "pending")
    check("원본 삭제는 확인", ask(jid, "Bash", {"command": "rm -rf " + WORK + "/src"}).get("status") == "pending")
    r = ask(jid, "Bash", {"command": "rm -rf " + WORK + "/_AI작업실/tmp"})
    check("여러 작업이 섞인 폴더 전체는 확인", r.get("status") == "pending")
    os.makedirs(WORK + "/.build")
    with open(WORK + "/.build/keep.txt", "w") as f:
        f.write("build")
    r = ask(jid, "Bash", {"command": "rm -rf .build"}, cwd=WORK)
    check("현재 작업의 빌드 캐시 청소는 통과", r.get("status") == "allowed")
    os.mkdir(WORK + "/.build/.git")
    check("이름이 빌드 캐시와 같아도 저장소는 확인",
          ask(jid, "Bash", {"command": "rm -rf .build"}, cwd=WORK).get("status") == "pending")
    bk = os.path.join(tmp, "data", "super", "backup")
    check("지우기 전 사본이 남는다", any("keep.txt" in fs and os.path.basename(d) == ".build" for d, _, fs in os.walk(bk)))
    r = ask(jid, "Bash", {"command": "sudo pmset -a sleep 0"})
    check("관리자 권한은 확인", r.get("status") == "pending")
    r = ask(None, "Write", {"file_path": tmp + "/elsewhere/c.txt", "content": "x"})
    check("plop 일이 아닌 요청에는 쓰지 않는다", not r.get("super"))
    j = call("/jobs/%d" % jid)[1]
    check("슈퍼로 지나간 것이 쓴 곳에 남는다", ((j.get("job") or j).get("super") or {}).get("count", 0) >= 3)

    print("Super: screen previews, simulator testing and read-only local checks")
    import shlex
    shot = "node " + shlex.quote(HUB + "/tools/appshot.mjs") + " 보기 " + BASE + "/ "
    scratch = "~/.gemini/antigravity-cli/brain/abc-123/scratch/"
    kit = HUB + "/tools/newapp/newapp.sh"
    project = WORK + "/publish/demo"
    os.makedirs(project)
    for action, expected in (("shot", "allowed"), ("publish", "pending")):
        cmd = shlex.join(["bash", kit, action, project])
        result = ask(jid, "Bash", {"command": cmd}, cwd=WORK)
        check("publish 폴더의 실제 동작 " + action, result.get("status") == expected)
    check("조회 전용 폴더 API", call("/workfolders", {"text": "예시 폴더 수정"})[0] == 200)
    folder = """curl -fsS --json '{"text":"예시 폴더 수정"}' """ + BASE + "/workfolders"
    fmt = """ | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d.get("ok"))'"""
    child = "python3 mock_hub.py 18986 &\nPID=$!\nsleep 1\nxcodebuild test -scheme Demo > test.log 2>&1\nkill $PID 2>/dev/null || true"
    sim = "xcrun simctl shutdown 00000000-0000-0000-0000-000000000001"
    safe = [
        folder, folder + fmt, "curl -sS " + BASE + "/health" + fmt, "curl -s " + BASE + "/state" + fmt,
        "curl -sI " + BASE + "/jobs/12/file; curl -sS " + BASE + "/jobs/12?desktop=1" + fmt,
        shot + "--w 1390 --h 820 --png " + scratch + "page.png",
        shot + """--steps "wait 500; js (() => { const el = document.querySelector('#wd'); return !!el; })()" """,
        shot + """--steps "wait 500; click [data-act='page'][data-v='workbench']; wait 100" --text 200""",
        shot + """--js "JSON.stringify({w:document.querySelector('main')?.getBoundingClientRect().width})" """,
        "sips -g pixelWidth " + scratch + "icon.png",
        "git -C clean-copy log -n 20 --oneline", 'git -C first log --oneline; echo "---"; git -C second log -1 --oneline',
        child, child + "\n" + sim, sim,
    ]
    for cmd in safe:
        decision = ask(jid, "Bash", {"command": cmd}, cwd=WORK)
        check("일반 작업은 즉시 허용 " + cmd, decision.get("status") == "allowed")
    check("임시 스크린샷 열기", ask(jid, "Read", {"file_path": scratch + "screen.png"}).get("status") == "allowed")
    for filename in ("theme/tokens.css", "design-tokens.scss", "Colors.tokens.swift"):
        check("디자인 토큰 " + filename, ask(jid, "Edit", {"file_path": WORK + "/" + filename}, cwd=WORK).get("status") == "allowed")
    check("실제 인증 파일은 확인", ask(jid, "Read", {"file_path": "~/.gemini/oauth_creds.json"}).get("status") == "pending")
    check("임시 위치여도 실제 인증 파일은 확인", ask(jid, "Read", {"file_path": scratch + "token.txt"}).get("status") == "pending")
    for cmd in (
        folder + "/remember", folder + "; sudo pmset -a sleep 0",
        "git -C clean-copy log --oneline --output=x", "git -C clean-copy log --oneline; git push origin main",
        "curl -X POST " + BASE + "/worker -d '{}'", "curl -fsS " + BASE + "/internal/link" + fmt,
        "curl -sS " + BASE + "/state | python3 -c 'import os; os.remove(\"x\")'",
        "curl -sS " + BASE + "/state" + fmt + " && git push origin main",
        child + "\nkill 99999", child + "\nrm -rf src", child.replace("PID=$!", "PID=99999"),
        sim + " && sudo shutdown -h now",
        shot + """--js "fetch('/worker', {method:'POST'})" """,
        shot + """--steps "click [data-do=allow]" """,
        shot + """--steps "js document.querySelector('button').click()" """,
        shot + "--png " + scratch + "screen.png && cat ~/.gemini/oauth_creds.json",
        "sips -g pixelWidth " + scratch + "../secrets.png",
    ):
        check("확인이 필요한 작업 " + cmd, ask(jid, "Bash", {"command": cmd}, cwd=WORK).get("status") in ("pending", "denied"))


    stop_path = tmp + "/data/auto-allow.txt"
    with open(stop_path, "w") as f:
        f.write("off")
    check("자동 허용 중단 우선", ask(jid, "Bash", {"command": folder}, cwd=WORK).get("status") == "pending")
    os.remove(stop_path)
    for mode in ("basic", "manual", "read"):
        code, _ = call("/permissions", {"job_level": {"job": jid, "level": mode}})
        check("작업별 권한 우선 " + mode, code == 200 and
              call("/permissions/of?job=%d" % jid)[1]["level"] == mode and
              ask(jid, "Bash", {"command": folder}, cwd=WORK).get("status") in ("pending", "denied"))
    call("/permissions", {"job_level": {"job": jid, "level": "base"}})
    check("기본 단계로 복귀", ask(jid, "Bash", {"command": folder}, cwd=WORK).get("status") == "allowed")
    call("/permissions", {"super_mode": False})
    check("끄면 다시 꺼짐", call("/internal/super")[1].get("on") is False)
    call("/permissions", {"level": "basic", "job_level": {"job": jid, "level": "super"}})
    check("작업에서만 Super", call("/permissions/of?job=%d" % jid)[1]["level"] == "super"
          and ask(jid, "Bash", {"command": folder}, cwd=WORK).get("status") == "allowed")
    check("다른 작업에 전파하지 않음", ask(None, "Bash", {"command": folder}, cwd=WORK).get("status") != "allowed")
    print("모두 통과 (%d)" % n)
finally:
    srv.terminate()
