#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""choice-1210 고르는 카드: 진짜 서버를 임시 폴더에 띄우고 가짜 AI 로 끝까지 본다.
  1) 일하는 중에 plop 도구로 카드 → 내 차례 → 도는 중에 고름 → AI 가 받아 맞춤(이어 하기 없음)
  2) 결과 끝 '고르기:' 줄 → 끝난 뒤 내 차례 → 추천대로 고름(이어 하기 없음) / 다른 것 고름(이어 하기)
  3) 남겨 둔 단계(hold) 는 추천을 골라도 이어 하기 · 예전 화면의 허용·거절 · 줄에 쓴 말이 답 · 모두 허용은 건드리지 않음 · 모양 틀림 400
  python3 tests/choice_1210_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.error, urllib.request
import _tools
from _tools import check

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import _kit
tmp = os.path.realpath(tempfile.mkdtemp(prefix="choicesrv-"))
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_SERVER_PORT=str(PORT), PLOP_CLAUDE=tmp + "/claude",
           PLOP_RAM_GATE="0", PLOP_PROBE="0", PYTHONDONTWRITEBYTECODE="1", PLOP_SUGGEST_CLOCK="0", PLOP_SIGNALS="0", PLOP_LINK_OFFLINE="1",
           FAKE_CHOICE_WAIT="8")
env.pop("PLOP_PARALLEL", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    f.write('{"notify": {"quiet": ""}, "engines": {"claude": {"roles": ["plan", "work", "talk", "review"]}}}')
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nprintf "%%s\\n" "$*" >> "%s/prompts"\ntee -a "%s/prompts" | "%s" "%s/fake_claude.py" "$@"\n' % (tmp, tmp, sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)


call = _tools.caller(BASE)


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        try:
            v = fn()
        except Exception:
            v = None
        if v:
            return v
        time.sleep(0.3)
    return None


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def thread_of(jid):
    for t in call("/threads?limit=60")[1].get("threads") or []:
        if jid in (t.get("jobs") or []) or any((x.get("id") if isinstance(x, dict) else x) == jid for x in (t.get("jobs") or [])):
            return t
    st = call("/inbox")[1]
    for t in (st.get("me") or []) + (st.get("new") or []):
        if (t.get("need") or {}).get("job") == jid:
            return t
    return None


def need_for(jid):
    st = call("/inbox")[1]
    for t in st.get("me") or []:
        n = t.get("need") or {}
        if n.get("form") == "choose" and n.get("job") == jid:
            return t
    return None


def task(text):
    c, r = call("/capture", {"text": text, "mode": "task"})
    parts = r.get("parts") or []
    return parts[0]["id"] if parts else None


srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
srv.stdout.readline()
try:
    hk = call("/internal/hooks")[1].get("plugins") or {}
    check("조각이 붙음", "choice" in (hk.get("loaded") or []) and "choice" not in (hk.get("failed") or {}), hk)

    print("1. 일하는 중에 낸 카드")
    j1 = task("고르기시험 설정 화면 정리하기")
    check("일이 생김", j1)
    t1 = wait_for(lambda: need_for(j1), 40)
    check("내 차례 카드로 뜸", t1, call("/inbox")[1])
    n = t1["need"]
    check("물음 한 줄(해요체 ?)", n["text"].endswith("?") and "나를 기억하기" in n["text"], n)
    check("보기 셋, 첫째가 추천, 보기마다 한 줄", len(n["acts"]) == 3 and n["acts"][0].get("rec") and not n["acts"][1].get("rec")
          and all(a.get("sub") for a in n["acts"]), n["acts"])
    check("누르면 /ask/<id> {pick}", n["acts"][1]["call"]["body"] == {"pick": 1} and n["acts"][1]["call"]["path"].startswith("/ask/"), n["acts"][1])
    check("일은 멈추지 않음(돌고 있음)", job(j1)["status"] == "running", job(j1)["status"])
    check("숫자(내 차례)에 듦", call("/inbox")[1]["count"] >= 1)
    c, r = call(n["acts"][1]["call"]["path"], n["acts"][1]["call"]["body"])
    check("고름 받음, 아직 도는 중이라 이어 하기는 붙이지 않음", c == 200 and r.get("label") == "메모 화면 맨 위" and r.get("running") and not r.get("continued"), r)
    c, r = call(n["acts"][0]["call"]["path"], {"pick": 0})
    check("두 번 답하면 409", c == 409, r)
    check("일 AI 가 답을 받아 끝냄", wait_for(lambda: job(j1)["status"] == "done", 30), job(j1))
    time.sleep(4.5)
    jj = job(j1)
    check("AI 가 받은 답이 결과에", "메모 화면 맨 위" in (jj.get("result_text") or "") + json.dumps(jj.get("summary") or "", ensure_ascii=False), jj.get("result_text"))
    check("받았으니 이어 하기 없음", job(j1)["status"] == "done" and not job(j1).get("followup"), job(j1).get("followup"))
    check("카드가 내려감", not need_for(j1))
    tt = thread_of(j1)
    if tt:
        items = call("/threads/%d" % tt["id"])[1].get("items") or []
        check("줄 기록에 '물음 · 고른 것'", any(i.get("kind") == "answer" and "메모 화면 맨 위" in i.get("t", "") for i in items), items[-6:])

    print("2. 결과 끝 '고르기:' 줄")
    j2 = task("고르기줄시험 새 판 넣기 계획")
    check("끝난 뒤 내 차례로 뜸", wait_for(lambda: job(j2)["status"] == "done" and need_for(j2), 40), call("/inbox")[1])
    time.sleep(1)
    check("일이 끝나도 카드는 남음", need_for(j2))
    t2 = need_for(j2)
    c, r = call(t2["need"]["acts"][0]["call"]["path"], {"pick": 0})
    check("추천대로 고르면 이어 하기 없음", c == 200 and not r.get("continued"), r)
    time.sleep(1)
    check("일은 끝난 그대로", job(j2)["status"] == "done")

    j3 = task("고르기줄시험 다른 판 넣기 계획")
    t3 = wait_for(lambda: job(j3)["status"] == "done" and need_for(j3), 40)
    c, r = call(t3["need"]["acts"][1]["call"]["path"], {"pick": 1})
    check("다른 것을 고르면 그 일에 이어 하기", c == 200 and r.get("continued"), r)
    check("이어 한 일이 고른 대로 마무리", wait_for(lambda: job(j3)["status"] == "done" and "고른 대로" in (job(j3).get("result_text") or ""), 40), job(j3))

    print("3. 남겨 둔 단계 · 예전 화면 · 줄에 쓴 말 · 모두 허용 · 모양")
    j4 = task("고르기줄시험 보류 운영 서버 반영")
    t4 = wait_for(lambda: job(j4)["status"] == "done" and need_for(j4), 40)
    c, r = call(t4["need"]["acts"][0]["call"]["path"], {"pick": 0})
    check("hold 면 추천을 골라도 이어 하기", c == 200 and r.get("continued"), r)
    wait_for(lambda: job(j4)["status"] == "done", 40)

    j5 = task("고르기줄시험 다섯째")
    t5 = wait_for(lambda: job(j5)["status"] == "done" and need_for(j5), 40)
    c, r = call("/asks/allow", {})
    check("모두 허용은 고르는 카드를 건드리지 않음", need_for(j5), r)
    c, r = call(t5["need"]["acts"][0]["call"]["path"], {"allow": False})
    check("예전 화면의 거절 = 고르지 않기(내려감)", c == 200 and not need_for(j5), r)

    j6 = task("고르기줄시험 여섯째")
    t6 = wait_for(lambda: job(j6)["status"] == "done" and need_for(j6), 40)
    c, r = call(t6["need"]["acts"][0]["call"]["path"], {"allow": True})
    check("예전 화면의 허용 = 추천", c == 200 and r.get("picked") == 0, r)

    j7 = task("고르기줄시험 일곱째")
    t7 = wait_for(lambda: job(j7)["status"] == "done" and need_for(j7), 40)
    tid = t7["id"]
    c, r = call("/capture", {"text": "고르기줄시험 하위 일 하나", "mode": "task", "thread": tid, "ai": True})
    check("일이 맡긴 하위 일은 사용자의 답이 아님(카드 그대로)", c == 200 and need_for(j7), r)
    c, r = call("/capture", {"text": "둘 다 말고 이번 주말에 한꺼번에 넣어 줘", "mode": "task", "thread": tid})
    check("줄에 말을 쓰면 그 말이 답(카드 내려감)", c == 200 and wait_for(lambda: not need_for(j7), 10), r)
    lst = call("/choices?all=1")[1]["items"]
    w = [x for x in lst if x.get("job") == j7]
    check("말로 한 답이 남음", w and w[0].get("words", "").startswith("둘 다 말고"), w)

    wait_for(lambda: all(p.get("id") and job(p["id"])["status"] == "done" for p in r["parts"]), 20)   # 앞 일과 한데 묶여 돌지 않게
    j8 = task("고르기줄시험 여덟째")
    card = lambda: next((x for x in call("/choices")[1]["items"] if x["job"] == j8), None)   # 앞 일의 스레드로 묶일 수 있어 카드로 찾는다
    n8 = wait_for(lambda: job(j8)["status"] == "done" and card(), 20)
    check("여덟째 카드", n8)
    c, r = call("/capture", {"text": "둘 다 말고 다음 주에 넣어 줘", "mode": "task", "about": j8, "inline": True})
    check("끝난 일에 이어 하는 말도 답", c == 200 and r["parts"][0].get("followup") and wait_for(lambda: not card(), 10), r)
    check("단계 이름에는 붙인 말이 없음", "앞서 물었던" not in json.dumps(job(j8).get("plan"), ensure_ascii=False), job(j8).get("plan"))
    def told():   # AI 가 실제로 받은 글: 무엇에 대한 답인지가 처음부터 함께 있어야 한다
        with open(tmp + "/prompts", encoding="utf-8", errors="replace") as f:
            return "앞서 물었던 '%s' 에 대한 답이에요) 둘 다 말고 다음 주에" % n8["need"]["text"] in f.read()
    check("이어 하는 AI 가 물음과 답을 함께 받음", wait_for(told, 20))

    c, r = call("/internal/choice", {"job_id": j7, "q": "하나만?", "options": [{"label": "이것"}]})
    check("보기 하나면 400", c == 400, r)
    c, r = call("/internal/choice", {"job_id": j7, "q": "같은 물음", "options": ["가", "나"], "rec": 9})
    c2, r2 = call("/internal/choice", {"job_id": j7, "q": "같은 물음", "options": ["가", "나"]})
    check("같은 물음은 한 장 · 추천 번호가 틀리면 0", c == 200 and r["id"] == r2["id"] and r["rec"] == 0, (r, r2))
    print("\n통과 %d개" % check.n)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
