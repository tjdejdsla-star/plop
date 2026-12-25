#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""그 자리 답(talkreply-1204) 시험. 임시 DB 로만 돈다(서버·AI 를 켜지 않음). python3 tests/talkreply_1204_test.py"""
import json, os, sys, tempfile, time, types
from _tools import check

PLOP = os.environ.get("PLOP_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)
os.environ.setdefault("PLOP_RAM_GATE", "0")
import store as S
import dispatch as D
import flow as F
import worker as W
import talkreply as T

tmp = tempfile.mkdtemp(prefix="plopreply-")
st = S.Store(os.path.join(tmp, "plop.db"))
D.ensure(st)
F.ensure(st)


# ---- 가짜 worker·서버
model_answer = {"text": '{"ack": "로고 말고 카드 금박과 옆면에 넣을게요.", "title": "카드 금박과 옆면에 넣기"}'}


class FakeWorker:
    def _gate_rewrite(self, jid, conf, cat=None):
        def fn(prompt):
            model_answer["prompt"] = prompt
            return model_answer["text"]
        return fn


def r_one(h, qs, tid):
    t = D.thread(st, int(tid))
    d = D.thread_public(st, t, brief=False)
    d["items"] = F.flow_items(st, int(tid), D.thread_items(st, int(tid)))
    return d


wk = FakeWorker()
srv = types.SimpleNamespace(STORE=st, WORKER=wk, ROUTES=[(r"/threads/(\d+)", "GET", r_one)])
check("붙이기", T.install(srv) is True)
get_one = srv.ROUTES[0][2]


def wait(cond, sec=5):
    end = time.time() + sec
    while time.time() < end:
        if cond():
            return True
        time.sleep(0.05)
    return cond()


# ---- 1. 대화 AI 가 넘긴 줄과 넘기며 한 말
ans, cuts = W.cut_marks("[일로 넘김] 카드 금박과 옆면에 셰이더 넣기\n카드 금박에 넣을게요.")
check("넘긴 줄은 떼어지고 받아 말한 문장은 남음", cuts == [("[일로 넘김]", "카드 금박과 옆면에 셰이더 넣기")] and ans == "카드 금박에 넣을게요.", (ans, cuts))
ans, cuts = W.cut_marks("로고 말고 카드 금박과 옆면에 넣을게요.\n[일로 넘김]")
check("내용 없는 표시: 받은 말 그대로 맡긴다는 뜻", ans == "로고 말고 카드 금박과 옆면에 넣을게요." and cuts == [("[일로 넘김]", "")], (ans, cuts))
check("표시만 있어도 떼어짐", W.cut_marks("[일로 넘김]") == ("", [("[일로 넘김]", "")]), W.cut_marks("[일로 넘김]"))
check("넘김 없는 답은 그대로", W.cut_marks("그냥 답이에요.") == ("그냥 답이에요.", []))
check("이어 시킨 차례의 이름: 대화 AI 가 풀어 쓴 줄이 짧으면 그대로", T.line_title("카드 옆면까지 금박 넣기\n(원문: 옆면도)") == "카드 옆면까지 금박 넣기" and T.line_title("옆면도") == "")

# ---- 2. 줄 하나: 일 → 끝 → 이어 말함 → 이어 시킴
t0 = time.time() - 1800
jid = st.add_job(1, "이 글 방식으로 금박 셰이더 시안 만들기", "가계북 금박 셰이더 시안 만들기", "작업실", [{"t": "하기"}], status="planning")
st.x("UPDATE jobs SET created=?, status='running', started=? WHERE id=?", (t0, t0 + 5, jid))
tid = D.new_thread(st, "가계북 금박 은은하게 빛나게 하기", "MoneyBook")
st.x("UPDATE threads SET created=? WHERE id=?", (t0, tid))
D.attach(st, "job", jid, tid)
me1 = st.add_talk("me", "이 글 방식으로 금박 셰이더 시안 만들기")
st.x("UPDATE talk SET at=? WHERE id=?", (t0 + 0.2, me1))
D.attach(st, "talk", me1, tid)
st.x("INSERT INTO runs(job_id, kind, started, finished, ok) VALUES(?,?,?,?,1)", (jid, "work", t0 + 6, t0 + 600))
st.finish_job(jid, "금박 시안 3개를 만들었어요.", "_AI작업실/drafts/a.html", "금박 시안 3개를 만들었어요.")
st.x("UPDATE done SET at=? WHERE job_id=?", (t0 + 900, jid))
st.x("UPDATE jobs SET finished=? WHERE id=?", (t0 + 900, jid))

d = get_one(None, {}, str(tid))
steps = [i for i in d["items"] if i["kind"] == "step"]
check("끝난 첫 차례: 걸음 하나(끝남)", len(steps) == 1 and steps[0]["s"] == "d" and steps[0]["round"] == 1, steps)
check("첫 차례 걸린 시간은 일한 때부터", steps[0].get("took") == 894, steps[0].get("took"))
kinds = [i["kind"] for i in d["items"]]
check("첫 차례: 내 말, 그 말로 생긴 일, 그 일의 걸음 차례(일이 먼저 붙었어도)", kinds == ["opened", "talk", "job", "step"], kinds)

# 이어 말함: 사람 말 + 답 자리(대화 AI 가 넘김 표시만 냄 → 중계 말)
t1 = time.time() - 30
me2 = st.add_talk("me", "로고말고 카드 금박에 적용해줘 옆면도\n(프로젝트: MoneyBook)")
rep = st.add_talk("hub", "", done=False)
st.x("UPDATE talk SET at=? WHERE id IN (?,?)", (t1, me2, rep))
D.attach(st, "talk", me2, tid)
D.attach(st, "talk", rep, tid)
# talkabout.followup 과 같은 차례 바꾸기 (끝난 일 → queued + followup)
st.update_job(jid, status="queued", step=1, error=None, followup="금박 셰이더를 로고(인장) 말고 가계북 카드의 금박에 넣기. 카드 옆면에도.")
recs = st.get(T.ROUNDS)[str(jid)]
check("이어 시킨 차례를 적음", len(recs) == 1 and "카드의 금박" in recs[0]["text"], recs)
st.set_talk(rep, "일로 맡겼어요 · 가계북 금박 셰이더 시안 만들기", done=True, extra={"moved": {"to": "task", "jobs": [jid]}})

d = get_one(None, {}, str(tid))
steps = [i for i in d["items"] if i["kind"] == "step"]
check("옛 앱(steps 없음): 기다리는 차례는 안 보냄", len(steps) == 1, steps)
d = get_one(None, {"steps": ["2"]}, str(tid))
items = d["items"]
steps = [i for i in items if i["kind"] == "step"]
check("새 앱: 차례 둘(끝남·기다림)", [s["s"] for s in steps] == ["d", "w"] and [s["round"] for s in steps] == [1, 2], steps)
idx_rep = next(k for k, i in enumerate(items) if i.get("kind") == "talk" and i.get("id") == rep)
idx_w = next(k for k, i in enumerate(items) if i.get("kind") == "step" and i.get("round") == 2)
check("둘째 차례는 그 답 자리 바로 뒤", idx_w == idx_rep + 1, [(i["kind"], i.get("id"), i.get("round")) for i in items])
check("첫 차례 끝난 결과 한 줄(sum)", "금박 시안 3개" in (steps[0].get("sum") or ""), steps[0])

# ---- 3. 답 자리 채우기(뒤에서 가벼운 모델)
ok_fill = wait(lambda: "금박과 옆면" in (st.q("SELECT text FROM talk WHERE id=?", (rep,))[0]["text"] or ""))
row = st.q("SELECT text, extra FROM talk WHERE id=?", (rep,))[0]
check("답 자리가 한 문장 답으로", ok_fill and row["text"] == "로고 말고 카드 금박과 옆면에 넣을게요.", row["text"])
ex = json.loads(row["extra"])
check("extra 에 ack·옮김 정보는 그대로", ex["ack"]["by"] == "model" and ex["moved"]["jobs"] == [jid], ex)
check("모델에게 사람 말과 이어 하는 일을 줌", "로고말고 카드 금박에 적용해줘 옆면도" in model_answer["prompt"] and "이어서" in model_answer["prompt"]
      and "(프로젝트:" not in model_answer["prompt"].split("plop 이 맡은 일")[0], model_answer["prompt"][-400:])
check("차례 이름도 지음", wait(lambda: (st.get(T.ROUNDS)[str(jid)][0].get("title") == "카드 금박과 옆면에 넣기")), st.get(T.ROUNDS))
d = get_one(None, {"steps": ["2"]}, str(tid))
it = next(i for i in d["items"] if i.get("kind") == "talk" and i.get("id") == rep)
check("줄 화면: 답 자리는 말풍선 글(중계 아님)", it["text"] == "로고 말고 카드 금박과 옆면에 넣을게요." and not it.get("relay"), it)
w = next(i for i in d["items"] if i.get("kind") == "step" and i.get("round") == 2)
check("둘째 차례 이름", w["t"] == "카드 금박과 옆면에 넣기", w)

# 하는 중 → 끝남, 끝났어요 로 덮이지 않음
st.x("UPDATE jobs SET status='running', started=? WHERE id=?", (time.time() - 10, jid))
d = get_one(None, {}, str(tid))
w = [i for i in d["items"] if i.get("kind") == "step"]
check("하는 중: 둘째 차례 r(옛 앱에도)", [s["s"] for s in w] == ["d", "r"], w)
st.finish_job(jid, "카드 금박과 옆면에 넣었어요.", None, "카드 금박과 옆면에 넣었어요.")
st.set_talk(rep, "끝났어요 · 가계북 금박 셰이더 시안 만들기", done=True, quiet=True, extra=json.loads(st.q("SELECT extra FROM talk WHERE id=?", (rep,))[0]["extra"]))
check("끝난 뒤에도 답 한 줄 그대로", st.q("SELECT text FROM talk WHERE id=?", (rep,))[0]["text"] == "로고 말고 카드 금박과 옆면에 넣을게요.")
d = get_one(None, {}, str(tid))
w = [i for i in d["items"] if i.get("kind") == "step"]
check("둘 다 끝남, 자리 그대로", [s["s"] for s in w] == ["d", "d"], w)
items = d["items"]
idx_rep = next(k for k, i in enumerate(items) if i.get("kind") == "talk" and i.get("id") == rep)
check("끝난 둘째 차례도 답 자리 바로 뒤", items[idx_rep + 1].get("kind") == "step" and items[idx_rep + 1].get("round") == 2)

# ---- 4. 모델이 엉뚱한 답 → 기본 문장
model_answer["text"] = '{"ack": "일로 맡겼어요 · 무엇", "title": ""}'
me3 = st.add_talk("me", "SHOP 알림 문구 바꿔 줘")
jid2 = st.add_job(1, "SHOP 알림 문구 바꿔 줘", "SHOP 알림 문구 바꾸기", "일", [{"t": "하기"}], status="planning")
tr = st.add_talk("hub", "일로 맡겼어요 · SHOP 알림 문구 바꾸기", extra={"trace": {"to": "task", "jobs": [{"id": jid2, "title": "SHOP 알림 문구 바꾸기"}]}})
st.changed()
time.sleep(1.5)
check("줄에 안 든 말(첫 화면)은 건드리지 않음", st.q("SELECT text FROM talk WHERE id=?", (tr,))[0]["text"].startswith("일로 맡겼어요"))
tid2 = D.new_thread(st, "SHOP 알림 문구", "SHOP")
D.attach(st, "talk", me3, tid2)
D.attach(st, "talk", tr, tid2)
st.changed()
check("줄에 들면 채움 · 엉뚱한 모델 답은 버리고 기본 문장", wait(lambda: st.q("SELECT text FROM talk WHERE id=?", (tr,))[0]["text"] == "바로 시작할게요."),
      st.q("SELECT text FROM talk WHERE id=?", (tr,))[0]["text"])

# ---- 4-2. 대화 AI 가 넘기며 한 말이 있으면 모델을 부르지 않고 그 말이 답이 된다
model_answer.pop("prompt", None)
me5 = st.add_talk("me", "알림 문구 더 짧게")
rep5 = st.add_talk("hub", "일로 맡겼어요 · SHOP 알림 문구 바꾸기", extra={"moved": {"to": "task", "jobs": [jid2]}, "say": "알림 문구를 더 짧게 줄일게요."})
for x in (me5, rep5):
    D.attach(st, "talk", x, tid2)
st.changed()
check("넘기며 한 말이 그 줄의 답", wait(lambda: st.q("SELECT text FROM talk WHERE id=?", (rep5,))[0]["text"] == "알림 문구를 더 짧게 줄일게요.")
      and "prompt" not in model_answer and json.loads(st.q("SELECT extra FROM talk WHERE id=?", (rep5,))[0]["extra"])["ack"]["by"] == "talk")

# ---- 5. 답 한 줄 뒤 따로 붙은 중계 말(앞이 사람 말이 아님)은 건드리지 않음
model_answer["text"] = '{"ack": "고칠게요.", "title": "x"}'
me4 = st.add_talk("me", "이거 왜 이래? 그리고 고쳐 줘")
ackrow = st.add_talk("hub", "버튼이 겹쳐서 그래요. 고칠게요.")
tr2 = st.add_talk("hub", "일로 맡겼어요 · 버튼 겹침 고치기", extra={"trace": {"to": "task", "jobs": [{"id": jid2}]}})
for x in (me4, ackrow, tr2):
    D.attach(st, "talk", x, tid2)
st.changed()
time.sleep(1.2)
st.changed()
time.sleep(0.5)
check("답이 이미 있으면 중계 말은 그대로", st.q("SELECT text FROM talk WHERE id=?", (tr2,))[0]["text"].startswith("일로 맡겼어요"))

# ---- 6. 끝나기 전에 덧붙인 말은 같은 차례, 옛 쪽지로도 차례를 찾음
jid3 = st.add_job(1, "카드 색 고치기", "카드 색 고치기", "일", [{"t": "하기"}], status="planning")
st.x("UPDATE jobs SET created=?, status='running' WHERE id=?", (time.time() - 3000, jid3))
st.finish_job(jid3, "고쳤어요.", None, "고쳤어요.")
st.x("UPDATE done SET at=? WHERE job_id=?", (time.time() - 2500, jid3))
st.update_job(jid3, status="queued", followup="빨간색으로")
st.update_job(jid3, followup="빨간색으로\n테두리도")   # 덧붙임: 차례 기록 안 늚
j3 = st.job(jid3)
check("덧붙인 말은 차례를 늘리지 않음", len(T.rounds(st, j3)) == 2, T.rounds(st, j3))
notes = [{"at": time.time() - 2000, "t": T.ROUND_NOTE + ": 옛 이어 시키기"}]
jid4 = st.add_job(1, "옛 일", "옛 일", "일", [{"t": "하기"}], status="planning")
st.x("UPDATE jobs SET created=?, status='running', notes=? WHERE id=?", (time.time() - 4000, json.dumps(notes, ensure_ascii=False), jid4))
st.x("INSERT INTO done(job_id, title, cat, at, path, summary, topic) VALUES(?,?,?,?,?,?,?)", (jid4, "옛 일", "일", time.time() - 3000, None, "첫 결과", None))
st.x("INSERT INTO done(job_id, title, cat, at, path, summary, topic) VALUES(?,?,?,?,?,?,?)", (jid4, "옛 일", "일", time.time() - 1000, None, "둘째 결과", None))
st.x("UPDATE jobs SET status='done' WHERE id=?", (jid4,))
rs = T.rounds(st, st.job(jid4))
check("옛 쪽지로 찾은 차례 둘, 각각 끝남", len(rs) == 2 and all(r["end"] for r in rs) and rs[1]["sum"] == "둘째 결과", rs)
check("차례 이름(모델 없을 때): 앞 번호 떼고 첫 문장", T.short_title("플롭-435 금박 셰이더를 로고 말고 카드에 넣기. 옆면도.") == "금박 셰이더를 로고 말고 카드에 넣기", T.short_title("플롭-435 금박 셰이더를 로고 말고 카드에 넣기. 옆면도."))
check("답 한 줄 거르기", T.clean_ack("일로 맡겼어요") is None and T.clean_ack("카드 금박에 넣을게요") == "카드 금박에 넣을게요.")

# ---- 7. 끄기
import config
c = config.get()
c["talkreply"] = {"rounds": False}
d = get_one(None, {"steps": ["2"]}, str(tid))
check("rounds 끄면 예전 경과 줄", all("round" not in i for i in d["items"] if i.get("kind") == "step"))
c.pop("talkreply", None)
print("통과 %d개" % check.n)
