#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""memo-1210: 메모 담기 → 곱씹기 → 꺼내 묻기. 임시 폴더·가짜 AI·가짜 일꾼만 쓴다:  python3 tests/memo_1210_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="memo1210-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True}, "notify": {"quiet": ""}, "memo": {"rest_hours": 0}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import dispatch, flow, linkmemo, store  # noqa: E402

st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)
flow.ensure(st)
linkmemo.ensure(st)
linkmemo._FETCH_FN = lambda u: {"title": "", "excerpt": "", "source": ""}
linkmemo._YT_META_FN = lambda v: None

# 예전 메모장에 있던 것 셋(상태 칸이 생기기 전)
old1 = linkmemo.save_memo(st, url="https://youtu.be/old11111111", title="옛 영상", summary="예전에 적어 둔 요약", program="plop", action="apply",
                          apply_plan="plop 에 이렇게 적용")["item"]["id"]
old2 = linkmemo.save_memo(st, kind="note", title="옛 메모", summary="옛 메모 내용")["item"]["id"]
linkmemo.archive_memo(st, old2, True)
old3 = linkmemo.save_memo(st, url="https://example.com/a", title="맡긴 링크", summary="일로 맡김",
                          applied={"line": "해 줘", "program": "plop", "jobs": [7], "at": time.time()})["item"]["id"]

import memo  # noqa: E402

memo.ensure(st)
rows = {r["id"]: dict(r) for r in st.q("SELECT * FROM memos")}
print("1. 옛 메모장에서 넘어오기")
check("옛 메모는 담아 둠·접음·적용함으로 나뉨", (rows[old1]["state"], rows[old2]["state"], rows[old3]["state"]) == ("kept", "folded", "applied"), rows)
check("옛 요약·적용 줄이 생각으로 옮겨지고 기록 한 줄", json.loads(rows[old1]["think"])["step"] == "plop 에 이렇게 적용"
      and json.loads(rows[old1]["log"])[0]["text"] == "담았어요.", rows[old1])
check("옛 메모는 새 눈으로 다시 보기 전에는 꺼내지 않음", memo.why_not(st, rows[old1])[0] == "ready")


class W:
    def __init__(self):
        self.store, self.got = st, []
        self.wake = type("E", (), {"set": lambda s: None})()

    def _capture_tasks(self, text, pieces, src, want=None, note=None):
        self.got.append(text)
        jid = st.x("INSERT INTO jobs(title,status,created) VALUES(?,?,?)", ("메모 적용 일", "queued", time.time()))
        return [{"id": jid, "title": "메모 적용 일"}]


w = W()
memo._S.update(store=st, worker=w)
memo.wrap_linkmemo(st)
memo.wrap_flow(st)

print("2. 조용히 담기")
check("'메모: …'는 적을 글만", memo.note_of("메모: 카드 뒷면에 물 준 날짜 찍기") == "카드 뒷면에 물 준 날짜 찍기")
check("'… 메모해 둬'도 적을 글", memo.note_of("물 주는 소리를 계절마다 다르게 하면 좋겠다 메모해 둬") == "물 주는 소리를 계절마다 다르게 하면 좋겠다",
      memo.note_of("물 주는 소리를 계절마다 다르게 하면 좋겠다 메모해 둬"))
check("만들어 달라는 일은 메모가 아님", memo.note_of("메모장 앱 만들어 줘") is None and memo.note_of("내일 회의 자료 정리해 줘") is None)
check("메모 보여 달라는 말은 메모가 아님", memo.note_of("메모 보여 줘") is None)
n_talk = len(st.talk_list(50))
out = memo.take(w, "https://www.instagram.com/reel/abc123/", "hub", "auto", None, "")
check("링크만 보내면 조용히 담음", out and out["memo"] == "keep" and out["parts"] == [] and len(out["memo_ids"]) == 1, out)
m1 = out["memo_ids"][0]
tk = st.talk_list(50)
check("답은 '담아 뒀어요' 한 줄뿐", len(tk) == n_talk + 2 and tk[-1]["text"] == "담아 뒀어요." and tk[-1]["role"] == "hub", tk[-2:])
r = memo.row(st, m1)
check("읽는 중으로 담김, 인스타그램", r["state"] == "reading" and r["kind"] == "instagram" and r["origin"] == "link", r)
check("링크와 함께 물으면 예전처럼 대화로", memo.take(w, "https://example.com/x 이거 무슨 내용인지 요약해 줘", "hub", "auto", None, "") is None)
check("물어보기로 정해 보내면 담지 않음", memo.take(w, "https://example.com/x", "hub", "ask", None, "") is None)
check("맡기기로 정해 보내면 담지 않음", memo.take(w, "https://example.com/x", "hub", "task", None, "") is None)
out = memo.take(w, "메모: 식물 카드 뒷면에 물 준 날짜가 손글씨처럼 찍히면 좋겠다", "hub", "auto", None, "")
m2 = out["memo_ids"][0]
r2 = memo.row(st, m2)
check("직접 적은 메모도 담김", r2["state"] == "reading" and r2["kind"] == "note" and r2["origin"] == "note"
      and r2["title"].startswith("식물 카드 뒷면"), r2)
out = memo.take(w, "https://youtu.be/abcdefghijk 나중에 보게 메모해 둬", "hub", "auto", None, "")
m3 = out["memo_ids"][0]
check("링크 + '메모해 둬'도 조용히", memo.row(st, m3)["state"] == "reading" and memo.row(st, m3)["body"] == "", memo.row(st, m3))
check("담기만 한 말은 줄로 나누지 않음", set(x["id"] for x in st.talk_list(50) if x["role"] == "me" and x["id"] > n_talk) <= set(st.get("dispatch_talk_seen") or [])
      and not dispatch._pending_talk(st))
check("글에 새어 든 줄 번호는 줄 이름으로", memo._no_line_ids(st, "L999 줄과 겹쳐요 (L3)") == "그 줄과 겹쳐요")
check("비밀번호 같은 것은 담지 않음", memo.capture(st, "메모: 내 비밀번호는 hunter2!pass 야")["ok"] is False)
b = memo.brief(st)
check("state.memos 에 읽는 중 수", b["reading"] == 3 and b["n"] == 4 and b["out"] is None, b)

print("3. 곱씹기")
dispatch.add_project(st, "plop", "어디서든 한 줄로 맡기는 앱")
dispatch.add_project(st, "가계북", "식물 카드 앱")
t_plop = dispatch.new_thread(st, "한도 넘겨받기", "plop")
t_deck = dispatch.new_thread(st, "카드 인쇄 질감", "가계북")
ANS = {}


def fake(worker, store_, m, prompt, drop):
    fake.prompts.append(prompt)
    a = ANS.get(m["id"])
    return (json.dumps(a, ensure_ascii=False) if isinstance(a, dict) else a), "시험"


fake.prompts = []
memo._ASK = fake
ANS[m1] = {"title": "한도 끝난 날 무료 대안 5가지", "gist": "무료 도구 다섯 가지를 견준 글이에요.", "line": "한도가 찼을 때 이어받을 길로 쓸 만해요.",
           "project": "Plop", "thread": t_plop, "where": "plop · 한도 넘겨받기", "cost": "20분쯤, 되돌릴 수 있어요", "block": "없어요",
           "step": "이어받는 차례에 하나를 더하고 넘어갈 때 한 줄로 알리기", "small": True, "safe": True, "needs": [], "fit": 86, "topic": "한도 대안",
           "same": [], "date": None, "read": "all", "ask": "한도가 찼을 때 이어받는 차례에 도구 하나를 더해 볼까요?", "why": "어제 한도로 받아 둔 말이 쌓였어요."}
check("처음 읽을 것부터", memo.next_job(st) == (m1, True), memo.next_job(st))
check("읽고 생각을 적음", memo.ponder(st, w, m1) is True)
r = memo.row(st, m1)
th = json.loads(r["think"])
check("담아 둠 + 새 생각 고리 + 제목·프로젝트", r["state"] == "kept" and r["fresh"] == 1 and r["title"] == "한도 끝난 날 무료 대안 5가지"
      and r["program"] == "plop" and th["project"] == "plop", r)
check("기록에 생각 한 줄", [x["text"] for x in json.loads(r["log"])] == ["담았어요.", "한도가 찼을 때 이어받을 길로 쓸 만해요."], r["log"])
check("지시문에 프로젝트·줄·다른 메모가 들어감", "한도 넘겨받기" in fake.prompts[-1] and "식물 카드 앱" in fake.prompts[-1] and "#%d" % old1 in fake.prompts[-1],
      fake.prompts[-1][:600])
ANS[m2] = "죄송해요, 답을 못 했어요"
check("AI 가 엉뚱하게 답하면 다시 볼 것으로 남김", memo.ponder(st, w, m2) is False and memo.row(st, m2)["state"] == "reading"
      and memo.row(st, m2)["try_at"] > time.time())
st.x("UPDATE memos SET try_at=NULL WHERE id=?", (m2,))
ANS[m2] = {"title": "다른 제목", "gist": "카드 뒷면에 돌본 기록이 쌓이게 하자는 생각이에요.", "line": "인쇄 질감 작업이 끝난 뒤가 좋아요.", "project": "가계북",
           "where": "가계북 · 카드 뒷면", "cost": "한두 시간", "block": "지금 열린 줄과 같은 파일을 고쳐요", "step": "뒷면에 날짜 한 줄을 찍는 시안부터",
           "small": False, "safe": True, "needs": [], "fit": 55, "topic": "카드 뒷면", "same": [], "read": "all", "ask": "뒷면 날짜 시안을 만들어 볼까요?", "why": ""}
memo.ponder(st, w, m2)
check("직접 적은 메모의 제목은 내 말 그대로", memo.row(st, m2)["title"].startswith("식물 카드 뒷면"), memo.row(st, m2)["title"])
ANS[m3] = {"title": "CLI 도구 연결", "gist": "설치형 도구예요.", "line": "설치가 필요해서 먼저 꺼내지는 않을게요.", "project": "plop", "where": "plop · Mac 프로그램",
           "cost": "반나절쯤", "block": "설치가 하나 필요해요", "step": "도구를 설치해 프로그램 하나만 시험하기", "small": True, "safe": True, "needs": ["install"],
           "fit": 90, "topic": "도구", "same": [m1], "read": "all", "ask": "도구를 깔아 볼까요?", "why": "지금 쓸 만해요."}
memo.ponder(st, w, m3)
check("설치가 끼면 되돌릴 수 없는 것으로", json.loads(memo.row(st, m3)["think"])["safe"] is False)
check("같은 얘기는 묶임", memo.row(st, m3)["grp"] and memo.row(st, m3)["grp"] == memo.row(st, m1)["grp"] and len(memo.groups(st)) == 1, memo.groups(st))

print("4. 꺼내는 기준 넷")
now = time.time()
check("설치가 끼는 것은 fit 이 높아도 안 꺼냄", memo.why_not(st, memo.row(st, m3))[0] == "small")
check("작지 않거나 눈높이에 못 미치면 안 꺼냄", memo.why_not(st, memo.row(st, m2))[0] == "small")
config.get().setdefault("memo", {})["rest_hours"] = 3
check("담은 지 얼마 안 된 것은 아직 꺼내지 않음(보내자마자 되묻지 않게)", memo.why_not(st, memo.row(st, m1))[0] == "rest", memo.why_not(st, memo.row(st, m1)))
config.get()["memo"]["rest_hours"] = 0
check("넷 모두 넘으면 꺼낼 수 있음", memo.why_not(st, memo.row(st, m1)) == (None, "닿는 줄이 요즘 움직였어요"), memo.why_not(st, memo.row(st, m1)))
st.x("UPDATE threads SET updated=?, created=? WHERE id=?", (now - 5 * 86400, now - 5 * 86400, t_plop))
check("닿는 줄이 요즘 안 움직였으면 때가 아님", memo.why_not(st, memo.row(st, m1))[0] == "when")
st.x("UPDATE threads SET updated=?, created=? WHERE id=?", (now - 30 * 86400, now - 30 * 86400, t_plop))
check("프로젝트가 죽어 있으면 쓸 곳이 없음", memo.why_not(st, memo.row(st, m1))[0] == "where")
st.x("UPDATE threads SET updated=?, created=? WHERE id=?", (now - 3600, now - 86400, t_plop))
tt = [dispatch.new_thread(st, "기다리는 줄 %d" % i, "plop") for i in range(5)]
j_ask = []
for t in tt:
    jid = st.x("INSERT INTO jobs(title,status,created,finished) VALUES(?,?,?,?)", ("멈춘 일", "failed", now, now))
    dispatch.attach(st, "job", jid, t)
    j_ask.append(jid)
flow.bump()
check("내 차례가 셋을 넘으면 미룸", flow.inbox(st, full=False)["count"] > 3 and memo.calm(st) == "내 차례가 많이 쌓여 있어요" and memo.try_out(st) is None,
      (flow.inbox(st, full=False)["count"], memo.calm(st)))
for jid in j_ask:
    st.x("UPDATE jobs SET status='canceled' WHERE id=?", (jid,))
flow.bump()
check("이제 방해가 아님", memo.calm(st) is None, memo.calm(st))
pushes = []
st.notify_fns.append(lambda kind, title, text, extra: pushes.append((kind, title, text, extra)))
got = memo.try_out(st)
check("기준을 넘은 하나를 꺼냄", got == m1, got)
r = memo.row(st, m1)
p = flow.phase(st, dispatch.thread(st, r["out_thread"]))
check("꺼낸 줄은 내 차례, need.kind=memo", r["state"] == "out" and p["phase"] == "me" and p["need"]["kind"] == "memo" and p["need"]["memo"] == m1, p)
check("단추는 적용하기(act 없을 때)·나중에·내일 알려 주기 (둘만 그리는 화면에서도 미루기가 보이게)", [(a["id"], a["label"], a["call"]["path"]) for a in p["need"]["acts"]]
      == [("apply", "적용하기", "/memos/%d/apply" % m1), ("later", "나중에", "/memos/%d/later" % m1), ("remind", "내일 알려 주기", "/memos/%d/apply" % m1)], p["need"]["acts"])
check("묻는 말과 까닭", "도구 하나를 더해 볼까요" in p["need"]["text"] and p["need"]["sub"] == "어제 한도로 받아 둔 말이 쌓였어요.", p["need"])
check("그 프로젝트에 줄이 열림", dispatch.thread(st, r["out_thread"])["project"] == "plop" and dispatch.thread(st, r["out_thread"])["title"].startswith("한도 끝난 날"))
check("가벼운 inbox 후보에도", r["out_thread"] in [x["id"] for x in flow._candidates(st)])
check("내 차례 푸시 한 번", len([x for x in pushes if x[0] == "turn" and x[3].get("nid") == "memo-%d" % m1]) == 1, pushes)
check("하나를 묻는 동안 또 꺼내지 않음", memo.calm(st) == "이미 하나를 꺼내 여쭤보는 중이에요" and memo.try_out(st) is None)
b = memo.brief(st)
check("state.memos.out 에 꺼낸 메모", b["out"] == m1 and b["apply_n"] == 1, b)

print("5. 나중에")
tid_out = r["out_thread"]
res = memo.later(st, m1)
r = memo.row(st, m1)
check("다시 담아 둠, 꺼냈던 줄은 거둠", res["ok"] and r["state"] == "kept" and r["later_n"] == 1 and dispatch.thread(st, tid_out)["state"] == "hidden", r)
check("눈높이가 올라감", memo._tune(st) == 5)
check("기록에 남음", "나중에 보기로 하셨어요" in json.loads(r["log"])[-1]["text"])
st.set(memo.OUT, None)
check("사정이 그대로면 다시 묻지 않음", memo.why_not(st, r)[0] == "later" and memo.try_out(st) is None, memo.why_not(st, r))
made_max = st.q("SELECT MAX(created) c FROM threads WHERE project='plop' AND state!='hidden'")[0]["c"]
check("거둔 줄은 '움직임'으로 치지 않음", memo._moved_at(st, "plop")[1] == made_max and dispatch.thread(st, tid_out)["created"] > made_max)
st.x("UPDATE memos SET later_at=? WHERE id=?", (now - 4 * 86400, m1))
st.x("UPDATE threads SET created=? WHERE project='plop'", (now - 10 * 86400,))
check("며칠 지나도 사정이 그대로면 안 물음", memo.why_not(st, memo.row(st, m1))[0] == "later")
dispatch.new_thread(st, "한도 넘겨받기 2차", "plop")
check("그 프로젝트에 새 줄이 열리면 다시 물을 수 있음", memo.why_not(st, memo.row(st, m1))[0] is None, memo.why_not(st, memo.row(st, m1)))
st.x("UPDATE memos SET think=json_set(think,'$.fit',72) WHERE id=?", (m1,))
check("눈높이가 올라가 있어 72 는 모자람", memo.why_not(st, memo.row(st, m1))[0] == "fit", memo.why_not(st, memo.row(st, m1)))
st.x("UPDATE memos SET think=json_set(think,'$.fit',86) WHERE id=?", (m1,))

print("6. 적용하기")
got = memo.try_out(st)
r = memo.row(st, m1)
check("다시 꺼냄", got == m1 and r["state"] == "out")
tid_out = r["out_thread"]
res = memo.apply(st, w, m1)
r = memo.row(st, m1)
check("적용하면 일이 그 줄에 붙음", res["ok"] and r["state"] == "applied" and res["jobs"] and dispatch.mapped(st, "job", res["jobs"][0]) == tid_out, res)
check("일 지시문에 첫걸음·프로젝트·링크", "이어받는 차례에 하나를 더하고" in w.got[-1] and "instagram.com/reel/abc123" in w.got[-1], w.got[-1])
check("내 차례에서 내려감", flow.phase(st, dispatch.thread(st, tid_out))["phase"] != "me" or flow.phase(st, dispatch.thread(st, tid_out))["need"]["kind"] != "memo")
check("기록에 줄 이름", "줄로 넘겼어요" in json.loads(r["log"])[-1]["text"], r["log"])
check("눈높이가 조금 내려감", memo._tune(st) == 2)
check("두 번 누르면 거절", memo.apply(st, w, m1)["ok"] is False)
res = memo.apply(st, w, m2, note="봄 카드부터")
check("담아 둔 것도 열어서 바로 맡길 수 있음", res["ok"] and memo.row(st, m2)["state"] == "applied" and "봄 카드부터" in w.got[-1], res)

print("7. 접기·덧붙이기·다시 보내기")
check("접고 다시 꺼내 둠", memo.fold(st, m3, True)["item"]["state"] == "folded" and memo.row(st, m3)["archived"] == 1
      and memo.fold(st, m3, False)["item"]["state"] == "kept" and memo.row(st, m3)["archived"] == 0)
res = memo.add_note(st, m3, "설치 없이 되는 길이 있는지 봐 줘")
check("덧붙이면 다시 볼 것으로", res["ok"] and memo.row(st, m3)["redo"] == 1 and memo.next_job(st) == (m3, False), memo.next_job(st))
ANS[m3] = dict(ANS[m3], line="설치 없이 되는 길은 없었어요.", needs=["install"])
memo.ponder(st, w, m3)
check("다시 본 기록", json.loads(memo.row(st, m3)["log"])[-1]["text"] == "다시 봤어요. 설치 없이 되는 길은 없었어요." and "설치 없이 되는 길이 있는지" in fake.prompts[-1])
got = memo.capture(st, "https://youtu.be/abcdefghijk")
check("같은 링크를 또 보내면 새로 만들지 않고 알림", got["again"] and got["items"][0]["id"] == m3 and got["say"].startswith("전에 담아 둔"), got)
check("옛 길로 보관해도 접음으로 맞춰짐", linkmemo.archive_memo(st, old1, True) and memo.listing(st, state="folded")["items"][0]["state"] == "folded")
linkmemo.archive_memo(st, old1, False)

print("8. 목록·예전 길")
ls = memo.listing(st)
it = next(x for x in ls["items"] if x["id"] == m3)
check("목록 모양", set(["state", "fresh", "line", "gist", "where", "cost", "block", "step", "log", "group", "say", "origin"]) <= set(it)
      and it["log"][0]["day"].endswith("일") and ls["seg"]["applied"] == 3, (it, ls["seg"]))
ANS[old1] = dict(ANS[m1], title="옛 영상 다시", line="다시 보니 쓸 만해요.", fit=50)
st.x("UPDATE memos SET redo=0 WHERE id=?", (m3,))
check("옛 메모는 차례가 오면 새 눈으로 한 번", memo.next_job(st) == (old1, False), memo.next_job(st))
memo.ponder(st, w, old1)
check("그 뒤에는 기준대로 따짐", memo.why_not(st, memo.row(st, old1))[0] == "fit", memo.why_not(st, memo.row(st, old1)))
check("옛 메모는 제목을 그대로 두고 고리도 켜지 않음", memo.row(st, old1)["title"] == "옛 영상" and memo.row(st, old1)["fresh"] == 0
      and json.loads(memo.row(st, old1)["log"])[-1]["text"] == "다시 보니 쓸 만해요.", memo.row(st, old1))
shown, item = linkmemo.learn(st, "https://example.com/q 이거 뭐야", "웹 글이에요.\n- 요점\n\n[링크메모] 메모 | 새 글 | 궁금해서 | 없음 | 없음 | 글")
check("물어본 링크의 답에 긴 메모 안내가 붙지 않음", "메모장" not in shown and item and memo.row(st, item["id"])["state"] == "kept"
      and memo.row(st, item["id"])["redo"] == 1, shown)
ex = linkmemo.talk_extra(item)
check("말풍선에 적용 제안 단추를 싣지 않음", ex["proposals"] == [] and ex["apply_plan"] == "")
res = linkmemo.handle_command(st, w, {"op": "add", "text": "말로 적는 메모"})
check("말로 적은 메모도 같은 길", res["say"] == "담아 뒀어요." and res["extra"]["memo"]["id"])
mid = memo.adopt_found(st, {"url": "https://developer.apple.com/x", "title": "Xcode 공식 문서", "why": "빌드가 느릴 때 볼 만해요", "apply": "빌드 설정 살펴보기"})
r = memo.row(st, mid)
check("찾아 둔 것의 보관은 메모로", r["origin"] == "found" and r["state"] == "kept" and "찾아 온 것을 담으셨어요" in json.loads(r["log"])[0]["text"], r)

print("9. 찾아 둔 것(suggest)과 합치기")
import suggest  # noqa: E402
memo.wrap_suggest(st)
d = suggest._load(st)
d["items"].append({"id": 1, "title": "퀴즈 만드는 AI", "url": "https://quiz.example.org/a", "why": "모임 퀴즈에 쓸 만해요", "kind": "도구",
                   "status": "new", "at": time.time(), "apply": "퀴즈 초안 5문항 만들어 보기"})
suggest._save(st, d)
check("plop 이 스스로 내던 적용 카드는 내지 않음", suggest.offer(st, 1, "퀴즈 초안 5문항 만들어 보기") is None
      and not [x for x in st.q("SELECT * FROM msgs") if "적용" in (dict(x).get("text") or "")])
o, say = suggest.act(st, w, 1, "keep")
r = st.q("SELECT * FROM memos WHERE norm_url=?", (linkmemo.norm_url("https://quiz.example.org/a"),))
check("보관하면 메모로 들어옴", o["status"] == "kept" and say.startswith("메모에 담아 뒀어요") and r and dict(r[0])["origin"] == "found"
      and json.loads(dict(r[0])["think"])["step"] == "퀴즈 초안 5문항 만들어 보기", (o, say))
suggest.act(st, w, 1, "unkeep")
check("보관을 풀면 그 메모는 접힘", memo.row(st, dict(r[0])["id"])["state"] == "folded")
mid_card = suggest.offer(st, 1, "퀴즈 초안 5문항 만들어 보기", asked=True, found="알아본 것")
check("'더 알아봐 줘'에 대한 답 카드는 그대로 냄", bool(mid_card))

print("\n모두 통과 %d" % ok_n)
