#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.11 시험: 큰 일을 미션으로 나눠 미션마다 맞는 AI 가 함께 하고, 다른 큰 AI 가 계획과 결과를 한 번씩 본다.  python3 tests/v111_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub111-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
ok_n = 0


def shim(name, script):
    with open("%s/%s" % (tmp, name), "w") as f:
        f.write('#!/bin/sh\nexec "%s" "%s/%s" "$@"\n' % (sys.executable, HERE, script))
    os.chmod("%s/%s" % (tmp, name), 0o755)
    return "%s/%s" % (tmp, name)


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


CFG = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "engines": {
        "claude": {"type": "claude_code", "bin": shim("claude", "fake_claude.py")},
        "gemini": {"type": "agy", "bin": shim("agy", "fake_agy.py")},
    },
    "roles": {"plan": ["claude:sonnet"], "talk": ["gemini", "claude:sonnet"], "work": ["gemini", "claude"]},
    "permissions": {"write_shop": "allow", "write_work": "allow"},
}
CFG["brief"] = {"on": False}   # tests-1210 시작 전 브리프(brief-523)가 "프로그램 만들기" 일을 카드 답까지 세워 두던 것
json.dump(CFG, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1",
           FAKE_PLAN_DELAY="0.2", FAKE_SLOW="4")
env.pop("HUB_PARALLEL", None)
env["HUB_CARDS"] = HERE + "/cards-test.json"   # 못박아 둔 시험용 능력 카드: Claude 등급 5(코드·글·파일·따지기), Gemini 등급 4(조사·긴 자료·그림)

# ---------------------------------------------------------------- 1. 서버 없이
os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_CARDS=HERE + "/cards-test.json")
sys.path.insert(0, HUB)
import route   # noqa: E402
import worker  # noqa: E402

W = worker.Worker
print("1. 검토 판정 읽기")
check("근거 없는 판정은 미확인", W._verdict("[검토]\n판정: 통과\n요약: 좋음\n파일: 없음") == (None, ""))
check("근거 있는 판정은 통과", W._verdict("확인: 통과 | 글 저장 | 저장 뒤 다시 읽어 일치\n판정: 통과") == (True, ""))
ok, notes = W._verdict("봤습니다.\n판정: 고칠 것 있음\n고칠 것:\n1. 숫자가 틀림\n2. 표가 빠짐\n요약: 두 가지\n파일: 없음")
check("고칠 것이 있으면 그 목록을 꺼낸다", ok is False and notes == "1. 숫자가 틀림\n2. 표가 빠짐")
check("판정 줄이 없으면 알 수 없음", W._verdict("요약: 봤음\n파일: 없음") == (None, ""))
check("고칠 것이 없다고 적으면 빈 것으로", W._verdict("판정: 고칠 것 있음\n고칠 것: 없음\n요약: x")[1] == "")
check("판정이 통과가 아니면 통과로 보지 않는다", W._verdict("판정: 통과하지 못함\n고칠 것:\n1. x\n요약: y")[0] is False)

print("2. 미션 목록 다듬기")
ms = W._missions_of(None, {"missions": [{"title": "가", "need": "research", "level": "hard", "uses": ["web", "이상한것"], "after": [2]},
                                       {"title": "나", "body": "나를 한다", "need": "없는종류", "after": [1, 1, 5, True]},
                                       {"title": "다", "after": []}]})
check("미션 셋", [m["title"] for m in ms] == ["가", "나", "다"])
check("모르는 값은 버린다", ms[0]["need"] == "research" and ms[0]["lvl"] == "hard" and ms[0]["uses"] == "web" and ms[1]["need"] is None)
check("뒤의 미션을 기다리는 순서는 버린다 (돌고 돌지 않게)", ms[0]["after"] == [] and ms[1]["after"] == [1])
check("마지막 미션은 앞의 것을 모두 기다린다", ms[2]["after"] == [1, 2])
check("하나뿐이거나 여섯 이상이면 나누지 않는다", W._missions_of(None, {"missions": [{"title": "가"}]}) == []
      and W._missions_of(None, {"missions": [{"title": str(i)} for i in range(6)]}) == [] and W._missions_of(None, {"missions": "x"}) == [])
check("제목 없는 미션이 섞이면 나누지 않는다", W._missions_of(None, {"missions": [{"title": "가"}, {"body": "x"}]}) == [])
check("설정의 처음 값은 큰 일에만", route.settings()["missions"] == "big" and route.settings()["council"] == "big")
check("글에 적힌 말로 함께 논의를 시킨다", W.ASK_COUNCIL.search("이건 같이 논의해서 해줘") and W.ASK_COUNCIL.search("다른 AI 한테 한 번 더 검토받아")
      and W.ASK_COUNCIL.search("교차 검토 부탁") and not W.ASK_COUNCIL.search("검토 보고서 써줘"))
check("글에 적힌 말로 나누기를 시킨다", W.ASK_SPLIT.search("미션으로 나눠줘") and W.ASK_SPLIT.search("여러 AI 가 맡아줘") and W.ASK_SPLIT.search("나눠서 진행해줘")
      and not W.ASK_SPLIT.search("조를 나눠서 앉히는 표 만들어줘"))


# ---------------------------------------------------------------- 서버에서
def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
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


def done(jid, sec=60, states=("done", "failed", "canceled")):
    return wait_for(lambda: (lambda j: j if j["status"] in states else None)(job(jid)), sec)


def cap(text, **kw):
    c, d = call("/capture", dict({"text": text}, **kw))
    assert c == 200, d
    return d


def planned(jid, sec=20):
    """나누기가 끝나 줄에 서거나 돌기 시작할 때까지 기다린다."""
    return wait_for(lambda: (lambda j: j if j["status"] != "planning" else None)(job(jid)), sec)


def in_state(jid):
    return next((x for x in call("/state")[1]["jobs"] if x["id"] == jid), None)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("3. 큰 일을 미션으로 나눠 함께 하기")
    check("버전 1.11 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:2]) >= (1, 11))
    rt = call("/engines")[1]["route"]
    check("설정에 미션과 함께 논의가 보인다", rt["missions"] == "big" and rt["council"] == "big")
    d = cap("큰일 미션나눔 학급 보고서 만들기")
    pid = d["parts"][0]["id"]
    j = planned(pid)
    check("프로젝트가 된다", j.get("kind") == "project" and j["status"] == "running")
    ms = j["missions"]
    check("미션 셋과 검토 하나가 딸린다", [m["kind"] for m in ms] == ["mission", "mission", "mission", "review"]
          and [m["title"] for m in ms][:3] == ["자료 조사하기", "계산 스크립트 만들기", "모아서 보고서 쓰기"])
    check("단계 목록이 미션 목록이다 (예전 화면에서도 보인다)", [p["t"] for p in j["plan"]] == [m["title"] for m in ms])
    check("미션마다 맡을 AI 와 까닭이 적힌다", ms[0].get("who") == "Gemini" and ms[1].get("who") == "Claude" and ms[0].get("why") and ms[1].get("why"))
    check("프로젝트의 까닭 한 줄", "미션 3개로 나눠" in j["pick"]["why"] and j["pick"]["by"] == "project")
    st = call("/state")[1]
    check("화면의 일 목록에는 프로젝트 하나만 보인다", [x["id"] for x in st["jobs"]] == [pid] and st["jobs"][0].get("missions"))
    check("계획을 다른 큰 AI 가 함께 봤다", j["council"]["plan"]["by"] == "Gemini" and j["council"]["plan"]["changes"])
    j = done(pid)
    check("프로젝트가 끝난다", j["status"] == "done")
    ms = j["missions"]
    kids = [job(m["id"]) for m in ms]
    check("미션마다 맞는 AI 가 했다 (조사는 Gemini, 코드는 Claude)", kids[0]["engine"] == "gemini" and kids[1]["engine"] == "claude")
    check("모든 미션이 끝났다", all(m["s"] == "d" for m in ms) and all(m.get("result") for m in ms[:3]))
    runs = {}
    for r in j["runs"]:
        runs.setdefault(r["job_id"], []).append(r)
    r1, r2, r3, r4 = (runs[m["id"]] for m in ms)
    check("앞의 두 미션은 함께 돌았다", r1[0]["started"] < r2[0]["finished"] and r2[0]["started"] < r1[0]["finished"])
    check("마지막 미션은 앞의 둘이 끝난 뒤에", r3[0]["started"] >= max(r1[-1]["finished"], r2[-1]["finished"]) - 0.05)
    check("마지막 미션이 앞의 결과를 받았다", "앞 결과 2개 받음" in kids[2]["result"]["summary"])
    check("검토는 결과를 만든 AI 와 다른 AI 가 했다", kids[3]["engine"] != kids[2]["engine"] and kids[3]["engine"] in ("claude", "gemini")
          and "다른 AI 가 보도록" in ms[3]["why"])
    check("검토는 마지막 미션 뒤에", r4[0]["started"] >= r3[-1]["finished"] - 0.05)
    rv = j["council"]["review"]
    check("근거 없는 가짜 검토는 미확인으로 남는다", rv["ok"] is None and rv["by"] in ("Claude", "Gemini") and "fix" not in rv)
    check("프로젝트의 결과는 마지막 미션의 결과", j["result"]["path"] == kids[2]["result"]["path"] and "검토 통과" not in j["result"]["summary"]
          and os.path.exists(tmp + "/Work/" + j["result"]["path"]))
    st = call("/state")[1]
    dn = [x for x in st["done"] if x.get("id") in [pid] + [m["id"] for m in ms]]
    check("끝난 일에는 프로젝트 한 줄만 오른다", len(dn) == 1 and dn[0]["id"] == pid and dn[0]["title"] == j["title"])
    check("일 기록에 함께 본 내용이 남는다", any("계획을 함께 봤어요" in n["t"] for n in j["notes"]) and any("판정을 알 수 없어" in n["t"] for n in j["notes"]))
    c, _ = call("/jobs/%d/rate" % pid, {"rate": 1})
    check("프로젝트에 좋아요를 남길 수 있다", c == 200 and job(pid)["rate"] == 1)

    print("4. 끝난 프로젝트에 이어서 시키기")
    check("이어서 시킨다", call("/jobs/%d/followup" % pid, {"text": "표를 하나 더 넣어 줘"})[0] == 200)
    time.sleep(0.5)
    j = done(pid)
    check("마지막 미션을 한 AI 가 하던 대화에서 잇는다", j["status"] == "done" and j["engine"] == kids[2]["engine"]
          and [r["kind"] for r in j["runs"] if r["job_id"] == pid and r["kind"] != "gate"] == ["followup"])   # gate: 1.15 보고 고쳐 쓰기

    print("5. 검토에서 고칠 것이 나오면 한 번만 고친다")
    d = cap("큰일 검토지적 need=code 로그인 화면 고치기")
    pid = d["parts"][0]["id"]
    j = planned(pid)
    check("나누지 않은 큰 일도 검토가 붙는다", j.get("kind") == "project" and [m["kind"] for m in j["missions"]] == ["mission", "review"])
    check("단계 목록은 그 일의 단계에 검토 한 줄", [p["t"] for p in j["plan"]] == ["자료 읽기", "결과 만들기", "확인하고 저장", "다른 AI 의 검토"])
    check("맡은 AI 는 그 일의 것 그대로", j["pick"]["engine"] == "claude")
    j = done(pid)
    kid, rev = job(j["missions"][0]["id"]), job(j["missions"][1]["id"])
    check("끝난다", j["status"] == "done" and kid["engine"] == "claude" and rev["engine"] == "gemini")
    rv = j["council"]["review"]
    check("고칠 것이 기록된다", rv["by"] == "Gemini" and rv["ok"] is False and "숫자가 원문과 다름" in rv["notes"] and rv["fix"] == "d")
    check("결과를 만든 AI 가 지적을 반영했다", "지적 1개를 반영" in j["result"]["summary"] and "Gemini 검토를 반영" in j["result"]["summary"])  # polish-1210 요약은 해요체로 바뀜(voice-1203)
    kinds = [r["kind"] for r in j["runs"] if r["job_id"] == kid["id"]]
    check("고치기는 하던 대화에서 한 번만", kinds == ["work", "followup"] and len([r for r in j["runs"] if r["job_id"] == rev["id"]]) == 1)
    check("결과 파일은 그대로 남는다", j["result"]["path"] and os.path.exists(tmp + "/Work/" + j["result"]["path"]))

    print("6. 작은 일은 예전 그대로, 말로 시키면 작은 일도")
    d = cap("need=write 짧은 안내문 쓰기")
    a = d["parts"][0]["id"]
    j = done(a)
    check("작은 일은 프로젝트가 되지 않는다", j["status"] == "done" and "kind" not in j and "missions" not in j and "council" not in j)
    d = cap("need=write 짧은 인사말을 같이 논의해서 써 줘")
    b = d["parts"][0]["id"]
    j = done(b)
    check("같이 논의하라고 하면 작은 일도 검토가 붙는다", j["status"] == "done" and j.get("kind") == "project" and j["council"]["review"]["ok"] is None
          and j["council"]["plan"]["by"] == "Gemini")
    d = cap("need=write 짧은 소개글 쓰기", engine="claude")
    j = done(d["parts"][0]["id"])
    d2 = cap("큰일 미션나눔 직접 고른 보고서 만들기", engine="claude")
    j2 = done(d2["parts"][0]["id"])
    check("맡을 AI 를 직접 고른 일은 나누지 않는다", "kind" not in j and "kind" not in j2 and j2["engine"] == "claude")

    print("7. 설정으로 끄고 켜기")
    c, e = call("/engines", {"route": {"council": "off"}})
    check("함께 논의를 끈다", c == 200 and e["route"]["council"] == "off" and e["route"]["missions"] == "big")
    d = cap("큰일 미션나눔 둘째 보고서 만들기")
    pid = d["parts"][0]["id"]
    j = done(pid)
    check("미션으로는 나누되 검토는 없다", j["status"] == "done" and [m["kind"] for m in j["missions"]] == ["mission"] * 3 and "council" not in j
          and "검토" not in j["result"]["summary"])
    d = cap("큰일 need=code 혼자 하는 프로그램 만들기")
    j = done(d["parts"][0]["id"])
    check("나눌 것이 없는 큰 일은 예전 그대로", j["status"] == "done" and "kind" not in j)
    call("/engines", {"route": {"missions": "off"}})
    d = cap("큰일 미션나눔 셋째 보고서 만들기")
    j = done(d["parts"][0]["id"])
    check("둘 다 끄면 큰 일도 한 AI 가 한다", j["status"] == "done" and "kind" not in j and "missions" not in j)
    check("틀린 값은 거절", call("/engines", {"route": {"missions": "yes"}})[0] == 400 and call("/engines", {"route": {"council": True}})[0] == 400)
    c, e = call("/engines", {"route": {"missions": "big", "council": "always"}})
    check("언제나 함께 논의", e["route"]["council"] == "always")
    d = cap("need=write 짧은 메모 쓰기")
    j = done(d["parts"][0]["id"])
    check("작은 일에도 검토가 붙는다", j.get("kind") == "project" and j["council"]["review"]["ok"] is None)
    call("/engines", {"route": {"council": "big"}})

    print("8. 미션 하나가 멈추면")
    d = cap("큰일 미션나눔 한번멈춤 넷째 보고서 만들기")
    pid = d["parts"][0]["id"]
    j = done(pid, states=("failed",))
    check("프로젝트가 멈춤으로 보인다", j is not None and j["status"] == "failed" and "미션 「" in j["error"])
    bad = [m for m in j["missions"] if m["s"] == "f"]
    check("어느 미션이 멈췄는지 보인다", len(bad) == 1 and bad[0].get("error"))
    st = in_state(pid)
    check("화면에는 멈춘 프로젝트 하나로 보인다", st and st.get("failed") and len([x for x in call("/state")[1]["jobs"] if x.get("failed")]) == 1)
    check("다시 하기", call("/jobs/%d/retry" % pid, {})[0] == 200)
    j = done(pid, states=("done",))
    check("멈춘 미션만 다시 해서 끝난다", j is not None and j["status"] == "done" and all(m["s"] == "d" for m in j["missions"]))
    again = [len([r for r in j["runs"] if r["job_id"] == m["id"] and r["kind"] != "gate"]) for m in j["missions"]]   # tests-1210 끝맺음 문지기(gate) 차례는 일을 다시 한 것이 아니다
    check("끝난 미션은 다시 하지 않는다", sorted(again) == [1, 1, 1, 2])

    print("9. 프로젝트 그만두기")
    d = cap("큰일 미션나눔 천천히 다섯째 보고서 만들기")
    pid = d["parts"][0]["id"]
    j = planned(pid)
    wait_for(lambda: any(m["s"] == "c" for m in job(pid)["missions"]))
    check("그만둔다", call("/jobs/%d/cancel" % pid, {})[0] == 200)
    j = done(pid, states=("canceled",))
    check("프로젝트가 그만둔 것으로", j is not None and j["status"] == "canceled")
    ids = [r[0] for r in __import__("sqlite3").connect(tmp + "/data/hub.db").execute("SELECT id FROM jobs WHERE parent=?", (pid,)).fetchall()]
    ok = wait_for(lambda: all(job(i)["status"] in ("canceled", "done") for i in ids), 15)
    check("딸린 미션도 모두 멈춘다", ok and len(ids) == 4 and any(job(i)["status"] == "canceled" for i in ids))
    check("화면의 일 목록에서 빠진다", in_state(pid) is None)

    print("10. 검토를 맡길 AI 의 한도가 거의 찼으면 건너뛴다")
    open(tmp + "/Work/week96", "w").write("1")
    d = cap("need=code 한도 알리기용 작은 스크립트 만들기", engine="claude")
    done(d["parts"][0]["id"])
    wk = call("/state")[1]["usage"]["week"]
    check("Claude 이번 주 사용량이 96%로 보인다", (wk["pct"] if isinstance(wk, dict) else wk) >= 95)
    d = cap("큰일 need=research 한도 때의 큰 조사 하기")
    pid = d["parts"][0]["id"]
    j = done(pid)
    check("일은 Gemini 가 끝낸다", j["status"] == "done" and j["engine"] == "gemini")
    check("검토는 건너뛰고 그 까닭을 남긴다", "Claude 사용량이 거의 차서" in j["council"]["review"]["skipped"]
          and any("건너뛰었어요" in n["t"] for n in j["notes"]) and [m["kind"] for m in j["missions"]] == ["mission"])
    os.remove(tmp + "/Work/week96")

    print("11. 하는 도중에 서버가 꺼졌다 켜져도 이어서 끝낸다")
    call("/engines", {"route": {"council": "off"}})
    d = cap("큰일 미션나눔 천천히 여섯째 보고서 만들기")
    pid = d["parts"][0]["id"]
    planned(pid)
    wait_for(lambda: any(m["s"] == "c" for m in job(pid)["missions"]))
    srv.terminate()
    srv.wait(10)
    srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
    srv.stdout.readline()
    j = job(pid)
    check("다시 켜진 뒤에도 프로젝트는 하는 중으로 남는다", j["status"] == "running" and j.get("kind") == "project" and in_state(pid) is not None)
    j = done(pid, states=("done", "failed"))
    check("남은 미션을 마저 하고 끝난다", j is not None and j["status"] == "done" and all(m["s"] == "d" for m in j["missions"])
          and "앞 결과 2개 받음" in j["result"]["summary"])
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
