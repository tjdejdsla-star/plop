#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.11.5 시험: 플롭을 고쳐 달라는 말은 바로 '플롭 고치기' 일로, 모델은 일에 맞게, 모델만의 한도(Fable)가 차면 다음 모델로.
python3 tests/v1115_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ.pop("HUB_FEEDBACK_MODE", None)   # 기본값(job) 으로 돈다

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub1115-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0",   # 시험 서버가 Mac 의 진짜 플롭을 다시 켜지 않게
           HUB_FIXWS="0")   # polish-1210 12-03 부터 고치기 일은 코드 옆 사본(plop-고치기사본)·샌드박스에서 돌아 models.log 가 Work 에 안 남고 진짜 코드에 합쳐짐 → 이 시험은 예전 길로
env.pop("HUB_PARALLEL", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:   # 이 시험은 Claude 하나로 돈다 (Gemini·로컬이 이 컴퓨터에 있어도 섞이지 않게)
    json.dump({"route": {"missions": "off", "council": "off"}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
LOG = tmp + "/Work/models.log"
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


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def done(jid, sec=30):
    return wait_for(lambda: job(jid)["status"] in ("done", "failed"), sec) and job(jid)["status"] == "done"


def log_lines():
    try:
        return [l.rstrip("\n").split("\t") for l in open(LOG, encoding="utf-8")]
    except OSError:
        return []


def ask(jid, tool, inp):
    aid = call("/internal/asks", {"tool_name": tool, "tool_input": inp, "job_id": jid})[1]["id"]
    return aid, call("/internal/asks/%d" % aid)[1]["status"]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 플롭을 고쳐 달라는 말은 적어만 두지 않고 바로 일로")
    check("버전 1.11.5 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:3]) >= (1, 11, 5))  # polish-1210 버전이 올라가 정확히 1.11.5 일 수 없음 → 이상으로
    c, d = call("/capture", {"text": "플롭 피드백: 끝낸 일 목록 글씨를 키워 주세요"})
    check("일로 올라간다", c == 200 and len(d["parts"]) == 1 and d["parts"][0].get("fix") is True and not d.get("feedback"))
    j1 = d["parts"][0]["id"]
    check("'플롭 고치기' 일로 표시된다", (job(j1)["body"] or "").startswith("[플롭 고치기] "))
    fb = call("/feedback")[1]["items"]
    check("피드백 목록에는 '바로 고치는 중'으로 남는다", fb and fb[-1]["status"] == "taken" and "바로 고치는 중" in (fb[-1].get("note") or ""))  # polish-1210 split-1210 부터 메모에 일 번호(#N)를 안 적음
    check("끝까지 처리된다", done(j1))
    check("일하는 AI 가 플롭 고치기 안내를 받는다", any(l[1] == "fix" for l in log_lines()))

    c, d = call("/capture", {"text": "플롭 화면 단추를 더 크게 해 줘"})   # 낱말 규칙으로는 모르고, 나누는 AI 가 플롭 의견으로 알아봄
    j2 = d["parts"][0]["id"]
    check("나누는 AI 가 알아본 플롭 의견도 일로 남아 '플롭 고치기'가 된다",
          wait_for(lambda: (job(j2)["body"] or "").startswith("[플롭 고치기] ")) and job(j2)["status"] != "canceled")
    check("그 일도 끝까지 처리된다", done(j2))

    n_jobs = len(call("/state")[1]["jobs"])
    call("/capture", {"text": "글씨가 작아 보여"})   # 바로 답하는 AI 가 플롭 의견이라고 넘긴 것
    check("바로 답하기에서 넘어온 플롭 의견도 일로",   # polish-1210 voice-1203 앱 이름을 'plop' 으로(플롭을→plop 을)
          wait_for(lambda: any("plop 을 고치는 일로" in (t.get("text") or "") for t in call("/state")[1]["talk"])))
    st = call("/state")[1]
    check("일 목록에 보인다", len(st["jobs"]) > n_jobs or any(j["title"] for j in st.get("done", [])))

    print("2. 플롭 고치기 일에서는 한 번 허락하면 그 일의 플롭 코드 고치기는 다시 묻지 않는다")
    web = os.path.join(HUB, "web", "index.html")
    a1, s1 = ask(j1, "Edit", {"file_path": web, "old_string": "a", "new_string": "b"})
    check("처음에는 카드로 묻는다", s1 == "pending")
    call("/ask/%d" % a1, {"allow": True})
    a2, s2 = ask(j1, "Edit", {"file_path": os.path.join(HUB, "worker.py"), "old_string": "a", "new_string": "b"})
    check("같은 일의 다른 플롭 코드는 묻지 않는다", s2 == "allowed")
    a3, s3 = ask(j1, "Write", {"file_path": os.path.join(HUB, "data", "config.json"), "content": "{}"})
    check("설정·기록(data/)은 그래도 묻는다", s3 == "pending")
    call("/ask/%d" % a3, {"allow": False})
    a4, s4 = ask(j2, "Edit", {"file_path": web, "old_string": "a", "new_string": "b"})
    check("다른 일은 따로 묻는다", s4 == "pending")
    call("/ask/%d" % a4, {"allow": False})
    jn = call("/capture", {"text": "보고서 정리해 줘", "mode": "task"})[1]["parts"][0]["id"]
    done(jn)
    a5, _ = ask(jn, "Edit", {"file_path": web, "old_string": "a", "new_string": "b"})
    call("/ask/%d" % a5, {"allow": True})
    a6, s6 = ask(jn, "Edit", {"file_path": os.path.join(HUB, "worker.py"), "old_string": "a", "new_string": "b"})
    check("플롭 고치기가 아닌 일은 허락했어도 매번 묻는다", s6 == "pending")
    call("/ask/%d" % a6, {"allow": False})

    print("3. 모델은 일에 맞게, Fable 한도가 차면 Opus 로")
    open(LOG, "w").close()
    je = call("/capture", {"text": "간단히 메모 정리 level=easy", "mode": "task"})[1]["parts"][0]["id"]
    check("가벼운 일은 Sonnet", done(je) and any(l[0] == "sonnet" for l in log_lines()))
    open(LOG, "w").close()
    # polish-1210 12-03 분배표: Fable 은 어렵고 큰 '판단(think)' 일에만 → 일의 성격 need=think 를 적어 줌
    jh = call("/capture", {"text": "Fable한도 어려운 큰일 분석 level=hard need=think", "mode": "task"})[1]["parts"][0]["id"]
    check("어렵고 큰 일은 먼저 Fable 로", wait_for(lambda: any(l[0] == "fable" for l in log_lines())))
    check("Fable 한도가 차면 Claude 를 쉬게 하지 않고 Opus 로 이어서 끝낸다", done(jh) and [l[0] for l in log_lines()][-1] == "opus")
    check("까닭이 일 기록에 남는다", "Fable 한도가 다 돼서 Opus" in (job(jh).get("notes") or "") if isinstance(job(jh).get("notes"), str)
          else any("Fable 한도가 다 돼서 Opus" in str(n) for n in (job(jh).get("notes") or [])))
    eng = next(e for e in call("/engines")[1]["engines"] if e["name"] == "claude")
    check("쉬는 모델이 엔진 현황에 보인다", "fable" in (eng.get("models_cool") or {}) and not eng.get("cool"))
    open(LOG, "w").close()
    jh2 = call("/capture", {"text": "또 어려운 큰일 분석 level=hard need=think", "mode": "task"})[1]["parts"][0]["id"]
    check("다음 큰 일은 처음부터 Opus", done(jh2) and [l[0] for l in log_lines()] == ["opus"])
    check("고른 모델이 pick 에 적힌다", (job(jh2).get("pick") or {}).get("model") == "opus")
    jm = call("/capture", {"text": "보통 정리 level=normal", "mode": "task"})[1]["parts"][0]["id"]
    check("보통 일은 Opus", done(jm) and log_lines()[-1][0] == "opus")

    print("4. 서버 코드를 고친 플롭 고치기 일")
    jr = call("/capture", {"text": "플롭 피드백: 다시켜기시험 해 주세요"})[1]["parts"][0]["id"]
    check("끝나면 다시 켜기를 챙긴다(시험에서는 스스로 켜지 않고 알리기만)",
          done(jr) and wait_for(lambda: any("다시 켜야 들어가요" in (t.get("text") or "") for t in call("/state")[1]["talk"])))

    print("\n모두 %d개 통과" % ok_n)
finally:
    srv.terminate()
