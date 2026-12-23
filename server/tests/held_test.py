#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-481: 한도·꺼짐 동안 온 말을 받아 두었다가 풀리면 정리해서 차례로 나누는지 시험.
임시 폴더와 가짜 AI 만 쓴다:  PLOP_RAM_GATE=0 python3 tests/held_test.py"""
from __future__ import annotations
import json, os, queue, sys, tempfile, threading, time

os.environ["PLOP_RAM_GATE"] = "0"
os.environ["PLOP_REPORT_GATE"] = "0"
T = os.path.dirname(os.path.abspath(__file__))
HERE = os.path.dirname(T)
sys.path.insert(0, HERE)

tmp = tempfile.mkdtemp(prefix="plop481-")
os.makedirs(tmp + "/Work/_AI작업실/drafts")
os.makedirs(tmp + "/data")
os.environ.update(
    PLOP_DATA=tmp + "/data",
    PLOP_WORK_DIR=tmp + "/Work",
    PLOP_CARDS=T + "/cards-test.json",
    PLOP_CLAUDE=T + "/fake_claude.py",
    PLOP_AGY="/nonexistent/agy",
    PLOP_CODEX="/nonexistent/codex",
)
os.chmod(os.path.join(T, "fake_claude.py"), 0o755)

import dispatch, held, server, store, talkretry, worker  # noqa: E402

ok_n = 0


def ok(cond, msg=""):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + msg, flush=True)
    assert cond, msg
    ok_n += 1


def talk(st, tid):
    return st.q("SELECT * FROM talk WHERE id=?", (tid,))[0]


# =============================================================== 1) 규칙만: 묶기·접기·건너뛰기·차례
print("1) 묶기·접기·건너뛰기·차례")
held.ON = True
s1 = store.Store(os.path.join(tmp, "logic.db"), owner=True)
dispatch.ensure(s1)


class FakeW:
    def __init__(self, st):
        self.store, self.cool, self.paused_until, self.drops = st, {}, 0, {}
        self.talk_q = queue.Queue()


fw = FakeW(s1)
now = time.time()


def put(text, wrote, why="limit", **kw):
    me = s1.add_talk("me", text)
    rep = s1.add_talk("hub", "받아 뒀어요", extra={"reply_to": me})
    return held.add(s1, text, "app", why, me=me, reply=rep, wrote=wrote, **kw)


a = put("https://youtu.be/y2nSGwdLVwQ?si=EGbeKr9RoUqXGuVk", now - 600)
b = put("이 영상에서 플롭에서 받아들일만한게 있는지 기록 및 제안해", now - 590)
c = put("https://youtu.be/y2nSGwdLVwQ?si=다른꼬리", now - 500)   # 같은 영상을 다시 보냄
d = put("10분 뒤 알려 줘", now - 3600)                           # 때가 지난 말
e = put("내일 회의 일정 캘린더에 넣어 줘", now - 400)
f = put("가계북 앱 화면 고쳐 줘", now - 300)
g = put("지금 서울 날씨 어때?", now - 200)
rows = {r["id"]: r for r in held.waiting(s1)}
ok(rows[b]["grp"] == rows[a]["grp"], "링크 뒤 '이 영상에서…' 는 링크와 같은 묶음")
ok(rows[c]["grp"] == rows[a]["grp"], "같은 영상 주소(꼬리만 다른 것)를 다시 보내면 같은 묶음")
ok(len(set(r["grp"] for r in rows.values())) == 5, "묶음은 다섯 (영상, 때 지난 말, 일정, 앱 고치기, 날씨)")

plan, bid = held.arrange(fw)
titles = [p["title"] for p in plan]
ok([p["tier"] for p in plan] == [1, 2, 3, 4], "차례: 때가 걸린 것 → 짧은 물음 → 링크 → 큰 일: %r" % [(p["tier"], p["title"]) for p in plan])
vid = [p for p in plan if p["tier"] == 3][0]
ok("youtu.be/y2nSGwdLVwQ" in vid["q"] and "이 영상에서" in vid["q"] and "\n" not in vid["q"], "링크와 부탁이 한 줄로 합쳐져 한 번에 간다: %r" % vid["q"])
ok(len(vid["items"]) == 2, "다시 보낸 같은 링크는 접혀서 묶음에 두 말만 남는다")
st_rows = {r["id"]: r for r in s1.q("SELECT * FROM held")}
ok(st_rows[c]["state"] == "merged" and st_rows[d]["state"] == "skipped", "다시 보낸 링크는 합침, 때 지난 말은 건너뜀")
card = s1.q("SELECT text FROM talk WHERE id=(SELECT talk FROM held_batch WHERE id=?)", (bid,))[0]["text"]
ok("기다리던 말 7개를 4묶음으로 정리했어요" in card and "때가 지난 말 1개" in card and "같은 링크를 다시 보낸 것 1개" in card,
   "정리 한 줄이 대화에 남는다:\n%s" % card)

# =============================================================== 2) 나누기: 차례대로 하나씩, 또 한도면 멈춤
print("2) 나누기")
seen = []


def answer(script):
    """가짜 대화 일꾼: 받은 차례를 적고 script 대로 답 줄을 끝낸다."""
    def run():
        for outcome in script:
            new, q, src, forced, want, hint = fw.talk_q.get(timeout=10)
            seen.append(q)
            if outcome == "limit":
                s1.set_talk(new, "Claude 사용 한도에 닿아서 지금은 답할 수 없어요.", done=True, failed=True)
            elif outcome == "fail":
                s1.set_talk(new, "답하지 못했어요. 잠시 뒤 다시 물어봐 주세요.", done=True, failed=True)
            else:
                s1.set_talk(new, "답했어요: " + q[:10], done=True)
    th = threading.Thread(target=run, daemon=True)
    th.start()
    return th


fast = lambda _: time.sleep(0.02)
th = answer(["ok", "limit"])
out = held.run(fw, plan, bid, wait=5, sleep=fast)
th.join(5)
ok([x[1] for x in out] == ["ok", "limit"], "첫 묶음은 답, 둘째에서 또 한도면 거기서 멈춘다: %r" % out)
ok(seen[0].startswith("내일 회의 일정"), "때가 걸린 말이 먼저 나간다")
left = held.waiting(s1)
ok(len(left) == 4 and set(r["grp"] for r in left) == {plan[1]["grp"], plan[2]["grp"], plan[3]["grp"]},
   "한도로 멈춘 묶음부터 뒤는 순서 그대로 기다린다: %r" % [(r["id"], r["state"]) for r in left])
ok(not s1.q("SELECT id FROM talk WHERE failed=1"), "또 한도에 걸린 보낸 줄은 지워져 실패 줄이 쌓이지 않는다")
done_note = talk(s1, rows[e]["reply"])["text"]
ok(held.DONE_NOTE.strip() in done_note, "끝난 말의 '받아 뒀어요' 줄에 아래에 답했다고 덧붙인다")
ok(not [c for c in talkretry.candidates(s1, ignore_gap=True)], "talkretry 는 받아 둔 말·보낸 줄을 다시 하지 않는다")

seen.clear()
plan2, bid2 = held.arrange(fw)
th = answer(["ok", "fail", "ok"])
out2 = held.run(fw, plan2, bid2, wait=5, sleep=fast)
th.join(5)
ok([x[1] for x in out2] == ["ok", "failed", "ok"], "다시 풀리면 남은 묶음을 이어서: %r" % out2)
ok(any("youtu.be" in q and "이 영상에서" in q for q in seen), "영상 묶음은 링크와 부탁이 함께 간다")
w_after = held.waiting(s1)
ok(len(w_after) == 2 and all(r["tries"] == 1 for r in w_after), "다른 까닭으로 못 한 묶음은 횟수를 하나 쓰고 다시 기다린다")

# =============================================================== 3) 고르기·켜질 때·꺼진 동안
print("3) 고르기·되돌리기·꺼진 동안")
ok(held.act(s1, d, "go")[0] and [r for r in held.waiting(s1) if r["id"] == d], "건너뛴 말은 다시 넣을 수 있다")
ok(held.act(s1, d, "drop")[0] and not [r for r in held.waiting(s1) if r["id"] == d], "기다리는 말은 뺄 수 있다")
last = held.waiting(s1)[-1]
ok(held.act(s1, last["id"], "first")[0], "앞으로 빼기")
p3, _ = held.arrange(fw)
ok(p3[0]["grp"] == last["grp"], "앞으로 뺀 묶음이 맨 앞")

me_r = s1.add_talk("me", "끊긴 질문 하나")
rep_r = s1.add_talk("hub", "", done=False, extra={"reply_to": me_r})
s1.x("UPDATE talk SET done=1, failed=1, text='서버가 다시 켜져서 답이 끊겼어요. 다시 물어봐 주세요.' WHERE id=?", (rep_r,))
sent_id = held.add(s1, "보내던 중이던 말", "app", "limit")
held._set(s1, [sent_id], state="sent", sent=s1.add_talk("hub", "", done=False))
back, took = held.restore(fw)
ok(back == 1 and took == 1, "켜질 때: 보내던 묶음 1개, 끊긴 대화 1개를 다시 기다림으로: %r" % ((back, took),))
rr = talk(s1, rep_r)
ok(not rr["failed"] and "다시 켜지느라" in rr["text"], "끊긴 대화 줄은 실패 대신 받아 둔 말 안내로")
ok(held.restore(fw) == (0, 0), "두 번 켜져도 같은 말을 두 번 받지 않는다")

ok(held.offline(fw, "꺼진 동안 쓴 말", "hub", held.STARTED - 100), "plop 이 꺼져 있던 동안 쓴 텔레그램 글은 받아 둔다")
ok(not held.offline(fw, "방금 쓴 말", "hub", time.time()), "켜진 뒤 쓴 글은 평소처럼")

# =============================================================== 4) 실제 대화 길: 한도 → 받아 두기 → 가리키는 말 묶기 → 풀림 → 정리·나누기
print("4) 실제 대화 길")
st = store.Store(os.path.join(tmp, "data", "plop.db"), owner=True)
dispatch.ensure(st)
st.set("paused", True)
w = worker.Worker(st, "http://127.0.0.1:0")
server.STORE, server.WORKER = st, w
held.loop = lambda _w: None       # 시험은 tick 을 손으로 부른다
held.install(server)
ok(any(r[0] == "/capture/held" for r in server.ROUTES), "주소 /capture/held, /held 가 붙는다")
threading.Thread(target=w._talk_loop, daemon=True).start()

me1 = st.add_talk("me", "한도 질문: 오늘 무엇부터 할까?")
rep1 = st.add_talk("hub", "", done=False, extra={"reply_to": me1})
w._talk(rep1, "한도 질문: 오늘 무엇부터 할까?", "app", False, None, None)
r1 = talk(st, rep1)
ok(r1["done"] and not r1["failed"] and r1["text"].startswith("받아 뒀어요"), "한도로 못 답하면 실패 줄 대신 받아 둔다: %r" % r1["text"])
ok(w.cool.get("claude", 0) > time.time(), "한도에 닿은 AI 는 쉬게 둔다")

out_j = w.capture("그거 말고 이번 주 할 일 위주로 다시 봐 줘", "app")
ok(out_j.get("held") and talk(st, out_j["talk"]["reply_id"])["text"].startswith("앞에 보낸 말과 한 묶음으로"),
   "기다리는 말 뒤에 이어 말하면 AI 가 비어 있어도 같은 묶음으로 기다린다")
hw = held.waiting(st)
ok(len(hw) == 2 and hw[0]["grp"] == hw[1]["grp"], "두 말이 한 묶음")
ok(held.join(w, "이거 해줘", "app", "task") is None, "가리킬 링크·첨부가 없는 묶음에는 '이거' 만으로 끌어오지 않는다")
ok(held.tick(w) is None, "한도가 풀리기 전에는 정리하지 않는다")

held.GATHER, held.QUIET = 0, 0
w.clear_cooldown()
res = held.tick(w)
ok(res and res[0][1] == "limit", "풀린 줄 알았는데 또 한도면 묶음을 그대로 다시 기다리게 한다: %r" % res)
ok(len(held.waiting(st)) == 2, "또 한도 뒤에도 두 말 모두 기다림")
cards = [t for t in st.q("SELECT text FROM talk WHERE role='hub' ORDER BY id") if "정리했어요" in (t["text"] or "")]
ok(cards and "기다리던 말 2개를 1묶음으로" in cards[-1]["text"], "정리 한 줄이 남는다: %r" % (cards[-1]["text"] if cards else None))

st.x("UPDATE held SET text=replace(text, '한도 ', '') WHERE state='wait'")   # 진짜로 풀림
w.clear_cooldown()
res = held.tick(w)
ok(res and res[0][1] == "ok", "다시 풀리면 묶음을 한 번에 보내 답을 받는다: %r" % res)
ans = st.q("SELECT text FROM talk WHERE role='hub' AND text LIKE '%바로 답합니다%' ORDER BY id DESC LIMIT 1")
ok(bool(ans), "가짜 AI 가 묶음에 답했다: %r" % (ans[0]["text"] if ans else None))
ok(not held.waiting(st) and "이어서 답했어요" in talk(st, rep1)["text"], "기다리던 말은 끝, 원래 줄에 아래에 답했다고 덧붙음")

print("\n모두 통과 (%d개)" % ok_n)
