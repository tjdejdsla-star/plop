#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-502 시험: 요청을 처리하기 전에 이미 반영됐는지·굳이 할 필요가 없는지 먼저 검증하고 응한다.
1) 지시문(work.md, talk.md, plan.md, quick.md)과 줄·결과 맥락(dispatch.py, talkabout.py)에 검증 규칙이 들어 있는지 확인
2) 이미 끝난 앞 일과 같은 요청(same=True, redo=False)을 다시 맡기면 새로 돌리지 않고 이미 처리됐다고 알린다
3) 결과가 틀려 다시 해 달라는 말(same=True, redo=True)이나 수정 요청(same=False)은 정상적으로 이어서 처리한다
4) carryon 래퍼(결과가 있는 canceled 일)와 보고 문지기(outgate)·직접 검토(verify)도 '바뀐 것: 없음'과 함께 자연스럽게 동작한다
5) 실제 server.py + fake_claude.py 통합 흐름에서 끝난 일에 같은 요청을 다시 보내도 재실행되지 않고 안내 말풍선이 남는다

실행: HUB_RAM_GATE=0 python3 tests/verify_before_act_502_test.py"""
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)

ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False, default=str)[:2000] if not isinstance(show, str) else show[:2000])
        raise SystemExit(1)
    ok_n += 1


# ───────────────────────── 1. 지시문·맥락 규칙 확인
print("1. 지시문과 맥락의 사전 검증 규칙")
work_md = open(os.path.join(HUB, "prompts", "work.md"), encoding="utf-8").read()
talk_md = open(os.path.join(HUB, "prompts", "talk.md"), encoding="utf-8").read()
plan_md = open(os.path.join(HUB, "prompts", "plan.md"), encoding="utf-8").read()
quick_md = open(os.path.join(HUB, "prompts", "quick.md"), encoding="utf-8").read()

check("work.md 에 [먼저 검증하기] 규칙이 있다",
      "[먼저 검증하기" in work_md and "이미 적용·처리돼 있으면 새로 고치거나 중복으로 만들지 않는다" in work_md and "바뀐 것: 없음" in work_md)
check("work.md 에 불필요한 요청·일부 반영 처리 기준이 있다",
      "굳이 할 필요가 없는 요청" in work_md and "일부만 이미 반영돼 있으면" in work_md)
check("talk.md 에 넘기기 전 사전 검증 규칙이 있다",
      "이미 적용·처리돼 있거나 굳이 할 필요가 없는 요청인지 먼저 검증" in talk_md and "이미 반영·처리됐거나 지금 상태로 충분해" in talk_md)
check("talk.md 의 플롭 피드백에도 사전 검증 규칙이 있다",
      "이미 반영돼 있거나 굳이 고칠 필요가 없는 내용인지 확인" in talk_md)
check("plan.md 의 body·plan·same 에 검증 및 중복 방지 규칙이 있다",
      "이미 적용·처리됐거나 굳이 바꿀 필요가 없는지 검증" in plan_md
      and "현재 상태·반영 여부를 먼저 확인" in plan_md
      and "새로 돌리지 않고 이미 처리됐다고 알린다" in plan_md)
check("quick.md 에 실행 전 사전 확인 규칙이 있다",
      "실행하거나 바꾸기 전에 이미 처리·반영돼 있거나 굳이 할 필요가 없는 상태인지 먼저 확인" in quick_md)

# ───────────────────────── 2. 단위 시험 (worker._amend, carryon, dispatch, talkabout, outgate, verify)
print("2. 단위 시험: 이미 끝난 일 중복 차단 · redo/수정 허용 · 보고/검토 호환")
T = os.path.realpath(tempfile.mkdtemp(prefix="verify502-"))
os.environ["HUB_DATA"] = T + "/data"
os.environ["HUB_CONFIG"] = T + "/data/config.json"
os.environ["HUB_WORK_DIR"] = T + "/Work"
os.makedirs(T + "/data")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True}},
          open(T + "/data/config.json", "w"))

import config  # noqa: E402
config.reload()
import carryon, dispatch, outgate, store, talkabout, verify, worker  # noqa: E402

st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)
w = worker.Worker(st, "http://127.0.0.1:1")
carryon.install(st, w)

# 2-1) 끝난 일에 same=True, redo=False → 재실행 없이 거두고 이미 처리됐다고 알림
e1 = st.add_entry("설정 자동 저장 켜기", "hub")
j1 = st.add_job(e1, "설정 자동 저장 켜기", "설정 자동 저장 켜기", "작업실", [{"t": "확인", "s": "d"}], status="queued")
st.finish_job(j1, "설정 자동 저장이 켜졌어요.", None, "요약: 설정 자동 저장이 켜졌어요.\n바뀐 것: 꺼짐 → 켜짐\n파일: 없음")
t1 = dispatch.new_thread(st, "설정 자동 저장 켜기", project="플롭")
dispatch.attach(st, "job", j1, t1)

e2 = st.add_entry("설정 자동 저장 켜 줘", "hub")
j2 = st.add_job(e2, "설정 자동 저장 켜 줘", "설정 자동 저장 켜기", "작업실", [{"t": "확인", "s": "w"}], status="planning")
t2 = dispatch.new_thread(st, "설정 자동 저장 켜기", project="플롭")
dispatch.attach(st, "job", j2, t2)

handled = w._amend(j1, j2, "설정 자동 저장을 켠다", same=True, redo=False)
r1, r2 = st.job(j1), st.job(j2)
talks = [dict(x) for x in st.q("SELECT * FROM talk ORDER BY id")]
check("이미 끝난 일 + same=True, redo=False → 처리됨 반환", handled is True)
check("앞 일은 다시 줄에 서지 않고 done 유지", r1["status"] == "done" and not r1.get("followup"), r1)
check("뒤 일은 취소되고 이미 끝난 일 번호가 기록됨", r2["status"] == "canceled" and ("#%d" % j1) in (r2.get("error") or "") and "이미 끝난 일" in (r2.get("error") or ""), r2)
check("대화에 이미 처리되어 새로 진행하지 않았다는 안내가 남음",
      any("이미 끝낸" in (x.get("text") or "") and "새로 진행하지 않았어요" in (x.get("text") or "") for x in talks), talks)
check("안내 말풍선이 앞 일의 줄에 붙었다",
      any(dispatch.mapped(st, "talk", x["id"]) == t1 for x in talks if "새로 진행하지 않았어요" in (x.get("text") or "")))

# 2-2) 결과가 있는 canceled 일(carryon)도 same=True, redo=False 면 done 으로 복원되고 재실행 안 함
st.update_job(j1, quiet=True, status="canceled")
e2b = st.add_entry("설정 자동 저장 다시 켜기", "hub")
j2b = st.add_job(e2b, "설정 자동 저장 다시 켜기", "설정 자동 저장 켜기", "작업실", [{"t": "확인", "s": "w"}], status="planning")
handled_c = w._amend(j1, j2b, "설정 자동 저장 켜기", same=True, redo=False)
check("carryon 결과 있는 canceled 일도 same=True, redo=False 면 done 유지·재실행 안 함",
      handled_c is True and st.job(j1)["status"] == "done" and not st.job(j1).get("followup") and st.job(j2b)["status"] == "canceled")

# 2-3) 같은 요청이라도 redo=True(결과가 틀려 다시 해 달라는 말)면 정상적으로 다시 줄에 선다
e3 = st.add_entry("안 고쳐졌어 다시 해 줘", "hub")
j3 = st.add_job(e3, "안 고쳐졌어 다시 해 줘", "설정 자동 저장 다시 하기", "작업실", [{"t": "다시 확인", "s": "w"}], status="planning")
handled_redo = w._amend(j1, j3, "안 고쳐져서 다시 확인한다", same=True, redo=True)
r1_redo = st.job(j1)
check("redo=True 면 같은 일이라도 다시 줄에 서서 재실행된다",
      handled_redo is True and r1_redo["status"] == "queued" and bool(r1_redo.get("followup")), r1_redo)

# 2-4) 줄·결과 맥락 문구에도 사전 검증 안내 포함
tc = dispatch.thread_context(st, t1)
ac = talkabout.context_text(st, j1, explicit=True)
check("dispatch.thread_context 에 사전 검증 안내가 있다", "이미 반영돼 있거나 굳이 고칠 필요가 없는지 확인" in tc)
check("talkabout.context_text 에 사전 검증 안내가 있다", "이미 반영돼 있거나 굳이 고칠 필요가 없는지 확인" in ac)

# 2-5) 일 AI 가 이미 반영됨을 확인하고 '바뀐 것: 없음'으로 끝냈을 때 보고 문지기·직접 검토 호환
already_reply = (
    "[단계 1]\n설정을 직접 열어 확인했어요.\n[검토]\n이미 적용돼 있어 고치지 않았어요.\n"
    "요약: 자동 저장 기능이 이미 켜져 있어 새로 고치지 않았어요.\n"
    "바뀐 것: 없음\n"
    "근거: 현재 설정에서 자동 저장이 이미 켜진 상태를 확인했어요.\n"
    "파일: 없음"
)
rep = outgate.gate(already_reply, title="설정 자동 저장 켜기", lv="easy")
check("outgate 가 '바뀐 것: 없음' 보고를 정상 통과시킨다",
      rep["changes"] == [] and "이미 켜져 있어" in rep["head"] and "nochange:changes" not in rep["gate"]["issues"], rep)
check("verify.wants 는 바뀐 것이 없으면 불필요한 재검토를 건너뛴다",
      verify.wants({"need": "code", "lvl": "normal"}, already_reply, None, T + "/data", {}) == (False, "바뀐 것이 없음"))

# ───────────────────────── 3. 실제 서버 통합 시험 (server.py + fake_claude.py)
print("3. 서버 통합 시험: 끝난 일에 같은 요청 재전송 시 재실행 차단 및 안내")
tmp = tempfile.mkdtemp(prefix="hub502-")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT),
           HUB_CLAUDE=tmp + "/claude", HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none",
           HUB_RAM_GATE="0", HUB_SELF_RESTART="0", HUB_PROBE="0", FAKE_SLOW="3", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
env.pop("PLOP_INSIDE", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"parallel": 4, "ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True}, "sian": {"auto": False}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def job_of(jid):
    return call("/jobs/%d" % jid)[1]["job"]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:   # polish-1210 포트가 다른 시험에 잡혀 있으면 서버는 다음 포트로 켜진다(server.main) → 실제로 연 포트(data/port)로 묻는다
    BASE = "http://127.0.0.1:%d" % int(open(tmp + "/data/port").read().strip())
except (OSError, ValueError):
    pass
try:
    # A. 첫 요청 완료
    c, d = call("/capture", {"text": "알림 소리 끄기 설정 추가하기", "mode": "task"})
    check("첫 요청 접수 200", c == 200 and d.get("parts"))
    a = d["parts"][0]["id"]
    ja = wait_for(lambda: (lambda j: j if j["status"] == "done" else None)(job_of(a)), 30)
    check("첫 요청이 끝남", bool(ja), job_of(a))
    runs_before = len(ja.get("runs") or [])

    # B. 이미 끝난 첫 요청과 같은 요청 다시 전송 (fake_claude.py: 같은일=N → amends=N, same=True)
    c, d = call("/capture", {"text": "같은일=%d 알림 소리 끄기 설정 추가하기" % a, "mode": "task"})
    b = d["parts"][0]["id"]
    jb = wait_for(lambda: (lambda j: j if j["status"] == "canceled" else None)(job_of(b)), 30)
    check("중복 요청은 취소되고 이미 끝난 일로 표시됨",
          jb and ("#%d" % a) in (jb.get("error") or "") and "이미 끝난 일" in (jb.get("error") or ""), job_of(b))
    time.sleep(1.5)
    ja2 = job_of(a)
    check("이미 끝난 첫 일은 새로 실행되지 않았다",
          ja2["status"] == "done" and len(ja2.get("runs") or []) == runs_before and not ja2.get("followup"), ja2)
    st_talk = call("/state")[1].get("talk") or []
    check("대화에 이미 처리돼 새로 진행하지 않았다고 알린다",
          any("이미 끝낸" in (t.get("text") or "") and "새로 진행하지 않았어요" in (t.get("text") or "") for t in st_talk), st_talk)

    # C. 수정 요청(앞일=N → amends=N, same=False)은 기존처럼 이어서 실행됨
    c, d = call("/capture", {"text": "앞일=%d 진동도 같이 끄게 바꿔줘" % a, "mode": "task"})
    e = d["parts"][0]["id"]
    check("수정 요청은 앞 일에 반영되어 거둬짐", wait_for(lambda: job_of(e)["status"] == "canceled", 30), job_of(e))
    ja3 = wait_for(lambda: (lambda j: j if j["status"] == "done" and len(j.get("runs") or []) > runs_before else None)(job_of(a)), 30)
    check("수정 요청은 앞 일에서 정상적으로 이어 실행됐다", bool(ja3), job_of(a))

    print("\n모두 통과 (%d)" % ok_n)
finally:
    srv.terminate()
    try:
        srv.wait(timeout=10)
    except Exception:
        srv.kill()
