#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""대화가 넘긴 일이 나누기를 거쳐 줄로 들어가기까지:
1) 대화 AI 가 `[일로 넘김]`·`[플롭 피드백]` 으로 넘긴 일은 받자마자 카드가 뜨고 나누기를 기다린다(프로젝트·앞일·브리프는 나누는 AI 가 본다)
2) 접수 직후 카드와 job_public(j)["now"] 에 준비 단계가 실시간으로 보인다
"""
import json, os, sys, tempfile, time
from _tools import check
os.environ["PLOP_FEEDBACK_MODE"] = "job"   # 설치판(.git 없음)은 기본이 note 라서

os.environ["PLOP_RAM_GATE"] = "0"
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="plopplanfast3-")
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ["PLOP_DATA"] = tmp + "/data"
os.environ["PLOP_WORK_DIR"] = tmp + "/Work"
sys.path.insert(0, PLOP)

import config, dispatch, store, worker

cfg = {
    "owner": {"name": "시험", "about": ""},
    "cats": [{"name": "작업실", "match": ""}],
    "engines": {"claude": {"type": "claude_code"}},
    "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude"]},
}
with open(tmp + "/data/config.json", "w", encoding="utf-8") as f:
    json.dump(cfg, f, ensure_ascii=False)
config.reload()

st = store.Store(tmp + "/data/plop.db")
dispatch.ensure(st)
w = worker.Worker(st, "http://127.0.0.1:8787")


def drain_plan_q():
    items = []
    while not w.plan_q.empty():
        items.append(w.plan_q.get_nowait())
    return items


# ---- 1. 대화가 넘긴 일은 받자마자 카드로, 정리는 나누는 AI 가 한 번에
now = time.time()
st.db.execute("INSERT OR REPLACE INTO projects(name, about, state, created, updated) VALUES (?,?,?,?,?)",
              ("모임준비", "모임 자료와 안내서", "on", now, now))
st.db.commit()


def hand(said, ans, cuts):
    drain_plan_q()
    last = st.q("SELECT MAX(id) m FROM jobs")[0]["m"] or 0
    me = st.add_talk("me", said)
    rep = st.add_talk("hub", "", done=False, extra={"reply_to": me})
    w._talk_split(rep, said, "web", ans, cuts, False)
    return [dict(r) for r in st.q("SELECT * FROM jobs WHERE id>? ORDER BY id", (last,))], drain_plan_q()


jobs, planned = hand("모임 자료 폴더 정리해 줘\n(프로젝트: 모임준비)", "모임 자료 폴더를 정리해 둘게요.", [(worker.MARK_TASK, "모임 자료 폴더 정리")])
check("넘긴 일은 곧바로 카드가 되고 나누기를 한 번 거친다", len(jobs) == 1 and jobs[0]["status"] == "planning" and planned == [jobs[0]["entry_id"]])
check("받은 글에 프로젝트 표시가 남아 나누는 AI 가 본다", "(프로젝트: 모임준비)" in st.entry(jobs[0]["entry_id"])["text"])
jobs, planned = hand("설정 화면 오타 고쳐 줘", "설정 화면 오타를 고쳐 둘게요.", [(worker.MARK_FB, "설정 화면 오타 고치기")])
check("plop 을 고치는 일은 고치기 표시가 붙는다", len(jobs) == 1 and w.is_fix(jobs[0]) and jobs[0]["topic"] == worker.FIX_TOPIC and len(planned) == 1)
jobs, planned = hand("폴더 정리하고 메일도 확인해 줘", "폴더를 정리하고 메일을 확인해 둘게요.", [(worker.MARK_TASK, "폴더 정리"), (worker.MARK_TASK, "메일 확인")])
check("따로 끝나는 일이 둘이면 카드도 둘, 나누기는 한 번", [j["title"] for j in jobs] == ["폴더 정리", "메일 확인"] and len(planned) == 1)

# ---- 2. 접수 직후 즉시 카드 및 준비 단계 실시간 스트리밍(job_public["now"])
drain_plan_q()
parts = w._capture_tasks("회의 메모 오타 고쳐 줘", ["회의 메모 오타 고쳐 줘"], "web")
jid4 = parts[0]["id"]
j4 = st.job(jid4)
pub4 = st.job_public(j4)
check("접수 직후 planning 카드에 즉시 now='요청 접수 · 바로 준비 중' 표시",
      pub4["status"] == "planning" and "요청 접수" in (pub4.get("now") or ""))

# 정리 진행 중 단계 문구 실시간 스트리밍 확인
observed_nows = []


class ObserveRun:
    def __init__(self, jid, text):
        self.jid = jid
        self.text = text

    def kill(self):
        pass

    def events(self):
        observed_nows.append(st.job_public(st.job(self.jid)).get("now"))
        yield {"t": "result", "ok": True, "text": self.text, "usage": {}, "fail": None, "subtype": "", "stderr": ""}


class ObserveEng:
    def __init__(self, responses):
        self.name = "claude"
        self.type = "claude_code"
        self.auth = "subscription"
        self.label = "Claude"
        self.conf = {}
        self.responses = list(responses)

    def available(self):
        return True

    def models(self):
        return ["sonnet"]

    def start(self, req):
        return ObserveRun(jid4, self.responses.pop(0))


full_done = json.dumps({"items": [{"raw": "회의 메모 오타 고쳐 줘", "title": "회의 메모 고치기", "cat": "작업실",
                                   "body": "회의 메모 오타를 고친다.", "plan": ["확인", "수정"], "size": "light", "need": "write", "level": "easy"}]}, ensure_ascii=False)
obs_eng = ObserveEng([full_done])
w._candidates = lambda role, size=None, want=None, cat=None: ([(obs_eng, "sonnet")], [], [(obs_eng, "sonnet")])
w._plan(j4["entry_id"])

check("나누는 동안 now='계획을 세우는 중' 스트리밍됨", observed_nows == ["계획을 세우는 중"])

# dispatch.thread_now() 도 planning 중 최신 진행 문구 반환하는지 확인
eid5 = st.add_entry("긴 문서 요약", "web")
jid5 = st.add_job(eid5, "긴 문서 요약", "긴 문서 요약", "작업실", [], status="planning")
cur = st.db.execute("INSERT INTO threads(project, title, state, created, updated) VALUES (?,?, 'open', ?, ?)",
                    ("모임준비", "긴 문서 요약", now, now))
st.db.commit()
tid5 = cur.lastrowid
dispatch.attach(st, "job", jid5, tid5)
w._plan_progress(eid5, "계획을 세우는 중")
tnow, _ = dispatch.thread_now(st, tid5)
check("dispatch.thread_now() 도 planning 중 실시간 진행 문구 표시", tnow == "계획을 세우는 중")

print("\n모두 통과 (%d개)" % check.n)
