#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""auto2-1211: 일 AI 가 청하는 예약·하위 일·묻기(363·364·374), 줄 이어 하는 예약·언제까지(376), 예시·미리 보기·가져오기(380~382).
진짜 AI·바깥 없음. python3 tests/auto2_1211_test.py"""
import json, os, sys, tempfile, threading, time, types
from datetime import datetime, timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="auto2-1211-"))
os.makedirs(T + "/data")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SITE_FETCH="0", HUB_SCHED_TICK="3600")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store, dispatch, choice, schedule, aiflow  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)


class FakeWorker:
    def __init__(self):
        self.lock = threading.Lock()
        self.active = {}
        self.wake = threading.Event()
        self.got = []

    def _capture_tasks(self, text, pieces, src, want=None, note=None):
        eid = st.add_entry(text, src)
        parts = []
        for raw in pieces:
            jid = st.add_job(eid, raw, raw[:30], "work", [], status="queued", want=want)
            parts.append({"id": jid, "raw": raw, "title": raw[:30], "cat": "work"})
        return parts

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append(text)
        return {"parts": self._capture_tasks(text, [text], src, want)}


W = FakeWorker()


def done_job(title, engine=None, summary="끝냄", tid=None):
    jid = st.add_job(None, title, title, "work", [], status="done")
    st.update_job(jid, engine=engine) if engine else None
    st.x("INSERT INTO done(job_id,title,cat,at,path,summary) VALUES(?,?,?,?,?,?)", (jid, title, "work", time.time(), "", summary))
    if tid:
        dispatch.attach(st, "job", jid, tid, at=time.time())
    return jid


def talks(tid):
    return [r["text"] for r in st.q("SELECT t.text FROM thread_items i JOIN talk t ON t.id=i.ref WHERE i.thread=? AND i.kind='talk' ORDER BY i.at", (tid,))]


print("1. 하위 일 맡기기 (364)")
tid = dispatch.new_thread(st, "보고서 쓰기", "플롭")
p = done_job("보고서 쓰기", engine="claude", tid=tid)
made = aiflow.take(st, W, p, "요약: 반쯤 썼어요\n맡기기: 작년 자료에서 숫자 세 개 찾아 표로 정리\n바뀐 것: 없음")
check("하위 일 하나", len(made) == 1, made)
c = made[0]
check("같은 줄에 붙음", dispatch.thread_of(st, "job", c) == tid)
check("줄에 한 줄 남음", any("하위 일을 맡겼어요" in x for x in talks(tid)), talks(tid))
check("맡긴 일 머리가 붙은 글", "이 나눠 맡긴 하위 일" in (st.job(c)["raw"] or ""))
check("아직 형제가 안 끝나면 돌려주지 않음", aiflow.finished(st, W, c, "") is None and st.job(p)["status"] == "done")
st.update_job(c, status="done")
back = aiflow.finished(st, W, c, "숫자 셋: 1, 2, 3")
pj = st.job(p)
check("다 끝나면 맡긴 일에 이어 하기로 돌려줌", back == p and pj["status"] == "queued" and "숫자 셋" in (pj.get("followup") or ""), dict(pj))
check("두 번 돌려주지 않음", aiflow.finished(st, W, c, "x") is None)

print("2. 깊이·수 제한")
d1 = aiflow.take(st, W, c, "맡기기: 손자 일 하나 해 줘요")
check("하위 일은 한 번 더 맡길 수 있음(2단계)", len(d1) == 1)
d2 = aiflow.take(st, W, d1[0], "맡기기: 증손 일 하나 해 줘요")
check("3단계는 안 만듦", d2 == [])
p2 = done_job("여러 개", tid=tid)
d3 = aiflow.take(st, W, p2, "\n".join("맡기기: 일 %d 해 주세요" % i for i in range(5)))
check("한 일에 셋까지", len(d3) == 3, d3)

print("3. 다른 일에 묻기 (374)")
tgt = done_job("디자인 고르기", engine="gemini", summary="파란 쪽으로 정했어요. 까닭: 대비가 큼", tid=tid)
asker = done_job("화면 만들기", engine="claude", tid=tid)
m = aiflow.take(st, W, asker, "묻기: #%d | 어떤 색으로 정했어요?" % tgt)
check("묻기 일 하나·물은 일의 AI 로", len(m) == 1 and st.job(m[0]).get("want") == "gemini", st.job(m[0]) if m else None)
check("물음에 그 일의 결과가 들어감", "파란 쪽" in st.job(m[0])["raw"])
check("줄에 '…에게 물었어요'", any("에게 물었어요" in x for x in talks(tid)))
st.update_job(m[0], status="done")
check("답이 물은 일로 돌아감", aiflow.finished(st, W, m[0], "파란색이에요") == asker and "파란색" in (st.job(asker).get("followup") or ""))
other = dispatch.new_thread(st, "딴 줄", "플롭")
far = done_job("딴 줄 일", tid=other)
check("다른 줄의 일에는 못 물음", aiflow.take(st, W, asker, "묻기: #%d | 뭐 했어요?" % far) == [])
run = st.add_job(None, "도는 일", "도는 일", "work", [], status="running")
dispatch.attach(st, "job", run, tid, at=time.time())
a2 = done_job("기다리는 쪽", tid=tid)
check("도는 일에 물으면 기다림", aiflow.take(st, W, a2, "묻기: #%d | 언제 끝나요?" % run) == [] and len(st.get(aiflow.KV + ":wait")) == 1)
st.update_job(run, status="done")
n0 = st.q("SELECT MAX(id) m FROM jobs")[0]["m"]
aiflow.finished(st, W, run, "")
check("그 일이 끝나면 그때 물음", st.q("SELECT MAX(id) m FROM jobs")[0]["m"] == n0 + 1 and not st.get(aiflow.KV + ":wait"))

print("4. 실패한 하위 일도 돌려줌")
p3 = done_job("실패 시험", tid=tid)
s3 = aiflow.take(st, W, p3, "맡기기: 안 될 일 해 봐 주세요")
st.update_job(s3[0], status="failed")
check("실패로 돌려줌", aiflow.finished(st, W, s3[0], "") == p3 and "실패" in (st.job(p3).get("followup") or ""))

print("5. 예약 청하기 (363)")
sch = schedule.Scheduler(st, W)
schedule.SCH = sch
p4 = done_job("지표 보기", tid=tid)
n = aiflow.sched_cards(st, p4, "요약: 봤어요\n예약: 매주 월요일 9시 | 이 지표 다시 보고 바뀐 것 알려 주기")
asks = [dict(r) for r in st.q("SELECT * FROM asks WHERE job_id=? AND kind=?", (p4, choice.KIND))]
check("카드 한 장", n == 1 and len(asks) == 1, asks)
more = json.loads(asks[0]["more"])
check("카드에 예약 내용·줄", more["sched"]["what"].startswith("이 지표") and more["sched"]["thread"] == tid, more)
item = aiflow.make_sched(st, more)
r = sch.row(item["id"])   # merge1-1211
check("만들면 켜진 예약·줄에 이음", r["status"] == "on" and sch._th(r) == tid and item["thread"] == tid and item["repeat"], dict(r))
check("못 읽는 때는 카드 없음", aiflow.sched_cards(st, p4, "예약: 언젠가 | 뭐 하기") == 0)

print("6. 줄 이어 하는 예약·언제까지 (376)")
import when  # noqa: E402
DAY = when.read("매일 아침 9시", datetime.now())
r = sch.add("결과 다시 확인", DAY["rule"], DAY["next"], DAY["say"], "run", "hub", None)
r = sch.bind(r["id"], thread=tid, until=time.time() + 3 * 86400)
pub = sch.public(r)
check("public 에 thread·until", pub["thread"] == tid and pub.get("until_say", "").endswith("까지"), pub)
nj = len(W.got)
sch.fire(r)
last = st.q("SELECT MAX(id) m FROM jobs")[0]["m"]
check("돌면 같은 줄에 붙음", len(W.got) == nj + 1 and dispatch.thread_of(st, "job", last) == tid)
st.x("UPDATE sched SET next=?, until=? WHERE id=?", (time.time() - 5, time.time() - 1, r["id"]))
sch._due(sch.row(r["id"]), time.time())
check("언제까지가 지나면 끝", sch.row(r["id"])["status"] == "done" and len(W.got) == nj + 1, dict(sch.row(r["id"])))
r = sch.add("한 번 더", DAY["rule"], DAY["next"], DAY["say"], "run", "hub", None)
st.x("UPDATE sched SET next=? WHERE id=?", (time.time() - 5, r["id"]))
r = sch.bind(r["id"], until=time.time() + 60)
sch._due(sch.row(r["id"]), time.time())
check("다음 차례가 기한 뒤면 이번이 마지막", sch.row(r["id"])["status"] == "done" and len(W.got) == nj + 2, dict(sch.row(r["id"])))

print("7. API: 예시·미리 보기·가져오기·thread/until (376·380·381·382)")
routes = []
Bad = type("Bad", (Exception,), {"__init__": lambda self, c, m: Exception.__init__(self, c, m)})
W2 = FakeWorker()
sch2 = schedule.install(st, W2, routes, Bad, tick=3600)
R = {(p_, m_): f for p_, m_, f in routes}


class H:
    def __init__(self, d=None):
        self.d = d or {}

    def body(self):
        return dict(self.d)


g = R[(r"/schedule/templates", "GET")](H(), {})["groups"]
check("예시 네 묶음·24개", len(g) == 4 and sum(len(x["items"]) for x in g) == 24 and all(it["text"] for x in g for it in x["items"]))
check("예시 글은 모두 예약으로 읽힘", all(sch2.read_line(it["text"], lenient=True) for x in g for it in x["items"]),
      [it["text"] for x in g for it in x["items"] if not sch2.read_line(it["text"], lenient=True)])
pv = R[(r"/schedule/preview", "POST")](H({"text": "매주 금요일 오후 5시에 이번 주 바뀐 것 정리해 줘", "thread": tid, "until": "12월 31일"}), {})
check("미리 보기 네 가지", pv["when"] and pv["what"] and pv["tell"] == "이 줄에 이어 붙여요" and pv["ask"] and pv["until"], pv)
check("미리 보기는 만들지 않음", not [x for x in sch2.listing() if "이번 주 바뀐 것" in x["text"]])
nw = R[(r"/schedule", "POST")](H({"text": "매일 아침 9시에 서버 살펴 줘", "thread": tid, "until": "다음 주 금요일"}), {})
check("만들 때 thread·until", nw["item"]["thread"] == tid and nw["item"].get("until"), nw)
try:
    R[(r"/schedule", "POST")](H({"text": "매일 아침 9시에 서버 살펴 줘", "until": "언젠가"}), {})
    check("못 읽는 until 은 400", False)
except Bad:
    check("못 읽는 until 은 400", True)
ed = R[(r"/schedule/(\d+)", "POST")](H({"until": None}), {}, str(nw["item"]["id"]))
check("until null 이면 뗌", "until" not in ed["item"], ed)
src_txt = "1. 매일 아침 7시에 날씨 알려 줘\n- 매주 월요일 9시에 주간 계획 정리\n그냥 메모 한 줄"
im = R[(r"/schedule/import", "POST")](H({"text": src_txt}), {})
check("가져오기 계획: 둘 옮김·하나 건너뜀", [x["ok"] for x in im["items"]] == [True, True, False] and not im["made"], im)
im = R[(r"/schedule/import", "POST")](H({"text": src_txt, "apply": True}), {})
check("가져오면 꺼 둔 채로", len(im["made"]) == 2 and all(sch2.row(i)["status"] == "paused" for i in im["made"]), im)
check("SCH 채워짐", schedule.SCH is sch2)

print("통과 %d, 실패 0" % ok_n)
