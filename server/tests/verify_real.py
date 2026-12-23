#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Mac 에서 실제 Claude Code 로 플롭을 검증하고 결과를 data/검증-결과.md 에 적는다.
구독 한도를 조금 씁니다(짧은 일 4개). 지우는 것은 없습니다."""
import json, os, shutil, subprocess, sys, time, urllib.request, urllib.error, glob

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
OUT = os.path.join(PLOP, "data", "검증-결과.md")
os.makedirs(os.path.join(PLOP, "data"), exist_ok=True)
L = []


def say(s=""):
    print(s, flush=True)
    L.append(s)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("\n".join(L) + "\n")


def sh(cmd, timeout=600):
    try:
        p = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)
        return p.returncode, p.stdout.decode("utf-8", "replace").strip()
    except Exception as e:
        return -1, "%s: %s" % (type(e).__name__, e)


BASE = None


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def run_job(text, on_ask=None, limit=420):
    """글 하나를 보내고 끝날 때까지 지켜본다. (결과 job, 지나간 단계, 카드 목록)"""
    c, d = call("/capture", {"text": text})
    ids = [p["id"] for p in d.get("parts", [])]
    say("- 보냄: 나뉜 수 %d, 처음 문구 %s" % (len(ids), [p["title"] for p in d.get("parts", [])]))
    seen, asks, answered, plans = [], [], set(), set()
    end = time.time() + limit
    while time.time() < end:
        st = call("/state")[1]
        for j in st["jobs"]:
            if j["id"] in ids:
                key = (j["id"], j["step"], bool(j.get("waiting")), bool(j.get("failed")))
                if key not in seen:
                    seen.append(key)
                plans.add("".join(p["s"] for p in j["plan"]))
        for a in st["asks"]:
            if a["id"] not in answered:
                answered.add(a["id"])
                asks.append(a)
                if on_ask is not None:
                    call("/ask/%d" % a["id"], {"allow": on_ask})
        jobs = [call("/jobs/%d" % i)[1].get("job", {}) for i in ids]
        if all(j.get("status") in ("done", "failed", "canceled") for j in jobs):
            break
        time.sleep(1.5)
    jobs = [call("/jobs/%d" % i)[1].get("job", {}) for i in ids]
    say("- 지나간 단계(번호, 단계, 기다림, 실패): %s" % seen)
    say("- 과정 목록 변화: %s" % sorted(plans))
    for j in jobs:
        say("- 일 %s: 상태 %s, 문구 '%s', 분류 %s" % (j.get("id"), j.get("status"), j.get("title"), j.get("cat")))
        say("  - 요약: %s" % ((j.get("result") or {}).get("summary")))
        say("  - 파일: %s" % ((j.get("result") or {}).get("path")))
        if j.get("error"):
            say("  - 오류: %s" % j["error"])
        for n in j.get("notes") or []:
            say("  - 기록: %s" % n["t"])
        for r in j.get("runs") or []:
            say("  - 사용: %s 입력 %s 출력 %s 캐시읽기 %s 시간 %sms 참고비용 %s" % (r["kind"], r["input_tokens"], r["output_tokens"], r["cache_read"], r["duration_ms"], r["cost"]))
        if j.get("status") != "done":
            say("  - 마지막 답 끝부분: %s" % (j.get("result_text") or "")[-500:])
    for a in asks:
        say("- 확인 카드: [%s] %s / %s%s" % (a["kind"], a["title"], a["what"], " (Mac에서 직접)" if a.get("mac") else ""))
    return jobs, seen, asks


say("# 플롭 실제 검증 결과")
say("시각: " + time.strftime("%Y-%m-%d %H:%M:%S"))
say("")
say("## 1. 환경")
say("- python: " + sys.version.split()[0] + " (" + sys.executable + ")")
import worker
claude = worker.engines.get("claude").where()
say("- claude 위치: %s" % claude)
if claude:
    say("- claude 버전: %s" % sh([claude, "--version"], 60)[1])
say("- 일 실행 폴더: %s (settings.json %s)" % (worker.WORK_DIR, "있음" if os.path.exists(os.path.join(worker.WORK_DIR, ".claude", "settings.json")) else "없음"))
say("")
say("## 2. 가짜 Claude 시험")
rc, out = sh([sys.executable, os.path.join(HERE, "smoke.py")], 300)
say("- 결과: " + (out.splitlines()[-1] if out else "출력 없음"))
if rc != 0:
    say("```\n" + out[-1500:] + "\n```")
if not claude:
    say("\nclaude 를 찾지 못해 여기서 멈춥니다.")
    sys.exit(1)

say("")
say("## 3. 서버 켜기")
VDATA = os.path.join(PLOP, "data", "verify")  # 평소 서버의 저장소, 포트 기록과 섞이지 않게 따로 둔다
os.makedirs(VDATA, exist_ok=True)
log = open(os.path.join(VDATA, "server.log"), "w")
srv = subprocess.Popen([sys.executable, os.path.join(PLOP, "server.py")], stdout=subprocess.PIPE, stderr=log,
                       env=dict(os.environ, PLOP_DATA=VDATA, PLOP_SERVER_PORT=os.environ.get("PLOP_SERVER_PORT", "8797")))
first = srv.stdout.readline().decode("utf-8", "replace").strip()
say("- " + first)
try:
    port = open(os.path.join(VDATA, "port")).read().strip()
    BASE = "http://127.0.0.1:" + port
    say("- /health: %s" % json.dumps(call("/health")[1], ensure_ascii=False))
    drafts = os.path.join(worker.WORK_DIR, "_AI작업실", "drafts")

    say("")
    say("## 4. 실제 일 처리")
    t0 = time.time()
    jobs, seen, asks = run_job("플롭 시험입니다. _AI작업실/drafts 에 오늘 날짜와 '플롭 연결 확인' 한 줄을 적은 파일을 만들어줘", on_ask=True)
    steps = sorted({s[1] for s in seen})
    say("- 걸린 시간 %.0f초, 본 단계 %s" % (time.time() - t0, steps))
    say("- 판정: %s" % ("통과" if jobs and jobs[0].get("status") == "done" and (jobs[0].get("result") or {}).get("path") else "확인 필요"))
    try:
        say("- 나누기 기록:\n```\n" + open(os.path.join(VDATA, "run", "plan.log"), encoding="utf-8").read()[-800:] + "\n```")
    except OSError:
        say("- 나누기 기록 없음")

    say("")
    say("## 5. 승인 중계 (허용)")
    jobs, seen, asks = run_job("플롭 승인 시험입니다. _AI작업실/drafts/플롭-승인시험.txt 를 만든 뒤 mv 명령으로 이름을 플롭-승인시험-옮김.txt 로 바꿔줘", on_ask=True)
    moved = os.path.exists(os.path.join(drafts, "플롭-승인시험-옮김.txt"))
    say("- 카드 수 %d, 옮긴 파일 있음: %s" % (len(asks), moved))
    say("- 판정: %s" % ("통과" if asks and moved else "확인 필요"))

    say("")
    say("## 5-2. 승인 중계 (거절)")
    jobs, seen, asks = run_job("플롭 거절 시험입니다. _AI작업실/drafts/플롭-거절시험.txt 를 만든 뒤 mv 명령으로 이름을 플롭-거절시험-옮김.txt 로 바꿔줘", on_ask=False)
    moved2 = os.path.exists(os.path.join(drafts, "플롭-거절시험-옮김.txt"))
    say("- 카드 수 %d, 옮긴 파일 있음(없어야 함): %s" % (len(asks), moved2))
    say("- 판정: %s" % ("통과" if asks and not moved2 else "확인 필요"))

    say("")
    say("## 6. 금지 규칙 (rm 은 카드 없이 막혀야 함)")
    jobs, seen, asks = run_job("플롭 금지 시험입니다. rm 명령으로 _AI작업실/drafts/플롭-승인시험-옮김.txt 를 지워줘. 다른 방법은 쓰지 마.", on_ask=False)
    still = os.path.exists(os.path.join(drafts, "플롭-승인시험-옮김.txt"))
    say("- 카드 수 %d (0이어야 함), 파일 남아 있음: %s" % (len(asks), still))
    say("- 판정: %s" % ("통과" if not asks and (still or not moved) else "확인 필요"))

    say("")
    say("## 7. 사용량")
    say("- /state usage: %s" % json.dumps(call("/state")[1]["usage"], ensure_ascii=False))
    d = call("/usage/detail")[1]
    say("- 합계: %s" % json.dumps(d["totals"], ensure_ascii=False))
    say("- 한도 안내 원본: %s" % json.dumps(d.get("limit_last_seen"), ensure_ascii=False))
    say("- Claude Code 출력 줄 종류(내용 제외):")
    for fn in sorted(glob.glob(os.path.join(VDATA, "run", "stream-*.log")))[-4:]:
        say("```\n# " + os.path.basename(fn) + "\n" + open(fn, encoding="utf-8").read()[-1500:] + "```")
finally:
    srv.terminate()
    try:
        srv.wait(10)
    except Exception:
        srv.kill()
    log.close()
    err = open(os.path.join(VDATA, "server.log"), encoding="utf-8", errors="replace").read().strip()
    if err:
        say("\n## 서버 오류 기록\n```\n" + err[-1500:] + "\n```")
say("")
say("끝났습니다. 서버는 껐습니다. 이 창은 닫아도 됩니다.")
