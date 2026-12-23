"""열린 화면에 보내는 줄(feed.py): 달라진 칸만 얹어도 전체 상태와 늘 같고, 느린 화면에 지난 상태가 쌓이지 않는다.
돌리기: python3 tests/feed_1223_test.py"""
import json, os, random, sys, threading, time
import _tools
check = _tools.Check(stop=False)

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import feed


def apply(kept, item):
    event, data = item
    data = json.loads(data)
    if event == "state":
        return data
    kept = dict(kept, **data["set"])
    for k in data["gone"]:
        kept.pop(k, None)
    return kept


s = {"jobs": [{"id": 1, "제목": "가 \"나\"\n다"}], "worker": "idle", "빈": {}, "n": None}
check("전체 글은 json.dumps 와 같다", feed.State(s).full() == json.dumps(s, ensure_ascii=False))

rnd = random.Random(1223)
state = {"jobs": [], "worker": "idle"}
part, whole = feed.Feed(part=True), feed.Feed()
seen = {"part": None, "whole": None}
same = small = True
for i in range(400):
    for _ in range(rnd.randrange(3)):
        k = rnd.choice(["jobs", "talk", "done", "worker", "low", "msgs"])
        if rnd.random() < .2:
            state.pop(k, None)
        else:
            state[k] = rnd.choice([None, rnd.random(), "글%d" % rnd.randrange(3), [rnd.randrange(3)] * 3, {"a": {"b": rnd.randrange(3)}}])
    now = feed.State(state)
    part.put("state", now)
    whole.put("state", now)
    if rnd.random() < .5:   # 어떤 화면은 가끔만 받는다
        for name, f in (("part", part), ("whole", whole)):
            got = f.get(0)
            if got:
                seen[name] = apply(seen[name], got)
            same = same and seen[name] == json.loads(json.dumps(state))
check("달라진 칸만 얹은 것과 전체를 받은 것이 늘 같다", same)

f = feed.Feed()
f.put("state", feed.State({"n": 1}))
f.put("talk", '{"id": 1}')
f.put("state", feed.State({"n": 2}))
f.put("state", feed.State({"n": 3}))
check("기다리는 상태는 가장 새것 하나, 다른 소식은 차례대로", [f.get(0), f.get(0), f.get(0)] == [("talk", '{"id": 1}'), ("state", '{"n": 3}'), None])
f.put("state", feed.State({"n": 3}))
check("지난번과 같은 상태는 보내지 않는다", f.get(0) is None)
old = feed.State({"n": 0}, at=f.sent.at - 1)
f.put("state", old)
check("먼저 만들기 시작한 옛 상태가 늦게 와도 되돌아가지 않는다", f.get(0) is None)
for i in range(300):
    f.put("talk", str(i))
f.put("state", feed.State({"n": 4}))
got = []
while True:
    x = f.get(0)
    if not x:
        break
    got.append(x)
check("줄이 차도 새 상태는 들어간다", len(got) == 201 and got[-1] == ("state", '{"n": 4}'))

t = time.monotonic()
threading.Timer(.1, lambda: f.put("state", feed.State({"n": 4}))).start()   # 같은 것이라 보낼 것이 없음
check("같은 상태가 와도 쉬는 신호를 낼 때를 지킨다", f.get(.3) is None and .25 < time.monotonic() - t < 1)
threading.Timer(.05, lambda: f.put("msg", "{}")).start()
check("기다리다가 오면 바로 준다", f.get(5) == ("msg", "{}") and time.monotonic() - t < 2)

print("실패 %d" % len(check.bad))
sys.exit(1 if check.bad else 0)
