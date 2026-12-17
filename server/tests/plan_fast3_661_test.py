#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-661 3단계 시험:
1) 대화 AI 가 [일로 넘김] 한 단일 가벼운 요청은 plan_q 대기(이중 정리) 없이 즉시 queued + 줄 카드로 진입
2) [플롭 피드백] 단일 가벼운 수정도 원패스 즉시 queued + PLOPFIX_TAG + FIX_TOPIC 반영
3) 안전 차단: 새로 만들기·앞일 참조·첨부·복합(2개 이상)은 원패스 차단 → 기존 plan_q 경로로 브리프·병합 보장
4) 접수 직후 즉시 카드 및 job_public(j)["now"] 실시간 준비 단계 스트리밍 검증
"""
import json, os, sys, tempfile, time
os.environ["HUB_FEEDBACK_MODE"] = "job"   # 설치판(.git 없음)은 기본이 note 라서

os.environ["HUB_RAM_GATE"] = "0"
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubplanfast3-")
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ["HUB_DATA"] = tmp + "/data"
os.environ["HUB_WORK_DIR"] = tmp + "/Work"
sys.path.insert(0, HUB)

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

st = store.Store(tmp + "/data/hub.db")
dispatch.ensure(st)
w = worker.Worker(st, "http://127.0.0.1:8787")

ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def drain_plan_q():
    items = []
    while not w.plan_q.empty():
        items.append(w.plan_q.get_nowait())
    return items


# ---- 1. 대화 -> [일로 넘김] 단일 가벼운 요청 원패스 전달
now = time.time()
st.db.execute("INSERT OR REPLACE INTO projects(name, about, state, created, updated) VALUES (?,?,?,?,?)",
              ("모임준비", "모임 자료와 안내서", "on", now, now))
st.db.commit()

drain_plan_q()
me1 = st.add_talk("me", "모임 자료 폴더 정리해 줘 (프로젝트: 모임준비)")
rep1 = st.add_talk("hub", "", done=False, extra={"reply_to": me1})
w._talk_split(rep1, "모임 자료 폴더 정리해 줘 (프로젝트: 모임준비)", "web", "모임 자료 폴더를 정리해 둘게요.",
              [(worker.MARK_TASK, "모임 자료 폴더 정리해 줘")], routed=False)

queued_in_plan = drain_plan_q()
jobs1 = st.q("SELECT * FROM jobs ORDER BY id DESC LIMIT 1")
j1 = dict(jobs1[0])
tid1 = dispatch.thread_of(st, "job", j1["id"])

check("대화 원패스: plan_q 에 넣지 않음(추가 정리 대기 0초)", len(queued_in_plan) == 0)
check("대화 원패스: 즉시 status='queued', step=1, size='light', topic='모임준비'",
      j1["status"] == "queued" and j1["step"] == 1 and j1["size"] == "light" and j1["topic"] == "모임준비")
check("대화 원패스: 줄(thread) 카드가 즉시 생성됨", tid1 is not None)

# ---- 2. 대화 -> [플롭 피드백] 단일 가벼운 수정 원패스 전달
drain_plan_q()
me2 = st.add_talk("me", "설정 화면 오타 고쳐 줘")
rep2 = st.add_talk("hub", "", done=False, extra={"reply_to": me2})
w._talk_split(rep2, "설정 화면 오타 고쳐 줘", "web", "설정 화면 오타를 바로 고쳐 둘게요.",
              [(worker.MARK_FB, "설정 화면 오타 고쳐 줘")], routed=False)

queued_fb = drain_plan_q()
j2 = dict(st.q("SELECT * FROM jobs ORDER BY id DESC LIMIT 1")[0])
check("플롭 피드백 단일 수정도 원패스 즉시 queued + PLOPFIX_TAG + FIX_TOPIC",
      len(queued_fb) == 0 and j2["status"] == "queued" and w.is_fix(j2) and j2["topic"] == worker.FIX_TOPIC)

# ---- 3. 안전 차단 검증 (새로 만들기·앞일 참조·첨부·복합은 반드시 plan_q 경유)
check("새로 만들기 요청은 원패스 차단(브리프 보호)",
      not w._talk_onepass_ok(["새 출석부 앱 만들어 줘"], q="새 출석부 앱 만들어 줘"))
check("원문에 새로 만들기 표현이 있으면 원패스 차단",
      not w._talk_onepass_ok(["출석부 화면 작업"], q="새 출석부 화면 만들어 줘"))
check("앞일 참조('아까')는 원패스 차단(amends 보호)",
      not w._talk_onepass_ok(["아까 그 문서 날짜 바꿔 줘"], q="아까 그 문서 날짜 바꿔 줘"))
check("첨부 포함 시 원패스 차단",
      not w._talk_onepass_ok(["문서 정리해 줘"], q="문서 정리해 줘", att="\n\n[첨부]\n- 사진: /tmp/a.png"))
check("2개 이상 복합 요청은 원패스 차단",
      not w._talk_onepass_ok(["폴더 정리해 줘", "메일 확인해 줘"], q="폴더 정리하고 메일 확인해 줘"))

drain_plan_q()
me3 = st.add_talk("me", "새 출석부 앱 만들어 줘")
rep3 = st.add_talk("hub", "", done=False, extra={"reply_to": me3})
w._talk_split(rep3, "새 출석부 앱 만들어 줘", "web", "새 출석부 앱을 만들어 볼게요.",
              [(worker.MARK_TASK, "새 출석부 앱 만들어 줘")], routed=False)
queued_make = drain_plan_q()
j3 = dict(st.q("SELECT * FROM jobs ORDER BY id DESC LIMIT 1")[0])
check("새로 만들기 [일로 넘김] 은 기존 plan_q 로 들어가 브리프 절차 유지",
      len(queued_make) == 1 and j3["status"] == "planning")

# ---- 4. 접수 직후 즉시 카드 및 준비 단계 실시간 스트리밍(job_public["now"])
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


fast_esc = json.dumps({"escalate": True, "items": [{"raw": "회의 메모 오타 고쳐 줘", "title": "회의 메모", "size": "heavy"}]}, ensure_ascii=False)
full_done = json.dumps({"items": [{"raw": "회의 메모 오타 고쳐 줘", "title": "회의 메모 고치기", "cat": "작업실",
                                   "body": "회의 메모 오타를 고친다.", "plan": ["확인", "수정"], "size": "light", "need": "write", "level": "easy"}]}, ensure_ascii=False)
obs_eng = ObserveEng([fast_esc, full_done])
w._candidates = lambda role, size=None, want=None, cat=None: ([(obs_eng, "sonnet")], [], [(obs_eng, "sonnet")])
w._plan(j4["entry_id"])

check("1단계 실행 중 now='빠르게 정리하는 중' 스트리밍됨", len(observed_nows) >= 1 and observed_nows[0] == "빠르게 정리하는 중")
check("2단계 승격 실행 중 now='상세 계획을 세우는 중' 스트리밍됨", len(observed_nows) >= 2 and observed_nows[1] == "상세 계획을 세우는 중")

# dispatch.thread_now() 도 planning 중 최신 진행 문구 반환하는지 확인
eid5 = st.add_entry("긴 문서 요약", "web")
jid5 = st.add_job(eid5, "긴 문서 요약", "긴 문서 요약", "작업실", [], status="planning")
cur = st.db.execute("INSERT INTO threads(project, title, state, created, updated) VALUES (?,?, 'open', ?, ?)",
                    ("모임준비", "긴 문서 요약", now, now))
st.db.commit()
tid5 = cur.lastrowid
dispatch.attach(st, "job", jid5, tid5)
w._plan_progress(eid5, "상세 계획을 세우는 중")
tnow, _ = dispatch.thread_now(st, tid5)
check("dispatch.thread_now() 도 planning 중 실시간 진행 문구 표시", tnow == "상세 계획을 세우는 중")

print("\n모두 통과 (%d개)" % ok_n)
