#!/usr/bin/env python3
"""스레드 안 순서: 내 말 → plop 의 답 → 그 말로 생긴 일. 붙은 때가 아니라 말하고 맡긴 때로 선다. python3 tests/order_1223_test.py"""
from _tools import Check
import json, os, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.dont_write_bytecode = True
tmp = tempfile.mkdtemp(prefix="order-")
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp + "/config.json", PLOP_PROBE="0")
import dispatch as D, flow, store  # noqa: E402

st = store.Store(tmp + "/plop.db")
D.ensure(st)
flow.ensure(st)
check = Check(stop=False)
T0 = 1_797_000_000.0


def talk(role, text, at, **extra):
    i = st.x("INSERT INTO talk(role,text,at,done,extra) VALUES(?,?,?,1,?)", (role, text, T0 + at, json.dumps(extra) if extra else None))
    return i


def job(raw, at, status="done"):
    i = st.add_job(None, raw, raw[:20], "작업실", [], status=status)
    st.x("UPDATE jobs SET created=? WHERE id=?", (T0 + at, i))
    return i


def thread(*items):
    """items: (종류, 번호, 붙은 때)"""
    t = D.new_thread(st, "시험")
    t = t["id"] if isinstance(t, dict) else int(t)
    for kind, ref, at in items:
        D.attach(st, kind, ref, t, at=T0 + at)
    return t


def seen(t):
    return [("일", i["id"]) if i["kind"] == "job" else ("나" if i.get("who") == "me" else "plop", i.get("id")) for i in D.thread_items(st, t)]


# 1. 맡기자마자 일이 붙고 말은 뒤에 붙는다: 그래도 내 말이 먼저
j = job("로고 시안을 세 개 만들어 줘", 0)
me, ack = talk("me", "로고 시안을 세 개 만들어 줘", 0.06), talk("hub", "일로 맡겼어요 · 로고 시안", 0.06, trace={"to": "task", "jobs": [{"id": j}]}, ack=True)
t = thread(("job", j, 0.01), ("talk", me, 1.2), ("talk", ack, 1.2))
check("내 말이 일보다 먼저, 맡겼다는 말은 일 카드가 대신한다", seen(t) == [("나", me), ("일", j)], seen(t))
card = [i for i in D.thread_items(st, t) if i["kind"] == "job"][0]
check("맡긴 말이 위에 보이니 카드에는 또 적지 않는다", card["ask"] == "", card["ask"])

# 2. 답이 먼저 나오고 몇 초 뒤 일이 생긴다: 내 말 → 답 → 일
me, ans = talk("me", "그럼 두 번째 안으로 해 줘", 100), None
j = job("두 번째 안으로 로고를 다듬기", 113)
ans = talk("hub", "두 번째 안으로 다듬을게요.", 100, then={"jobs": [{"id": j}]}, reply_to=me)
t = thread(("job", j, 113), ("talk", me, 114), ("talk", ans, 114))
check("답이 그 일보다 먼저", seen(t) == [("나", me), ("plop", ans), ("일", j)], seen(t))

# 3. 가리킴이 없어도 거의 같은 때의 말이면 그 말로 생긴 일이다. 멀면 아니다
j, far = job("사진을 정리해 줘", 200), job("예약해 둔 점검", 260)
me = talk("me", "사진을 정리해 줘", 200.24)
t = thread(("job", j, 200), ("talk", me, 201), ("job", far, 260))
check("가까운 말 바로 뒤에 일", seen(t) == [("나", me), ("일", j), ("일", far)], seen(t))
asks = {i["id"]: i["ask"] for i in D.thread_items(st, t) if i["kind"] == "job"}
check("말 없이 생긴 일은 무엇을 맡겼는지 카드에 남는다", asks[j] == "" and asks[far], asks)

# 4. 같은 일에 이어 말하면 그 일은 처음 자리에 남고, 뒤의 말은 뒤에 온다
j = job("표를 만들어 줘", 300)
a, b = talk("me", "표를 만들어 줘", 300.1), talk("hub", "표를 만들게요.", 300.1, trace={"jobs": [{"id": j}]})
c, d = talk("me", "글자를 더 크게", 900), talk("hub", "글자를 키울게요.", 900, trace={"jobs": [{"id": j}]})
t = thread(("job", j, 300), ("talk", a, 301), ("talk", b, 301), ("talk", c, 901), ("talk", d, 901))
got = seen(t)
check("이어 한 말은 일 뒤에", got.index(("일", j)) < got.index(("나", c)) and got[0] == ("나", a), got)

# 5. 말만 오간 스레드와 일만 있는 스레드는 그대로
a, b = talk("me", "안녕", 1000), talk("hub", "안녕하세요.", 1000, reply_to=1)
j1, j2 = job("가", 1100), job("나", 1200)
check("말만", seen(thread(("talk", a, 1001), ("talk", b, 1001))) == [("나", a), ("plop", b)])
check("일만", seen(thread(("job", j2, 1), ("job", j1, 2))) == [("일", j1), ("일", j2)])

print("통과 %d · 실패 %d" % (check.n, len(check.bad)))
sys.exit(1 if check.bad else 0)
