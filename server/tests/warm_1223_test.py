#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""켜 둔 AI 자리(engines/warm.py): 이어 묻는 말은 자기 자리로, 새 대화는 새 자리로, 많아지면 오래 쉰 것부터 닫는다.
python3 tests/warm_1223_test.py"""
import json, os, stat, sys, tempfile, time
import _tools
check = _tools.Check(stop=False)

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop-warm-"))
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_AGY=tmp + "/agy", PLOP_CARDS=os.path.join(HERE, "..", "cards.json"))
os.makedirs(tmp + "/data")
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
# 가짜 agy: 켜질 때마다 한 줄 적고, 줄마다 한 차례씩 답한다. 토큰 수는 진짜처럼 대화를 연 때부터 더해 간다
with open(tmp + "/agy", "w") as f:
    f.write('''#!%s
import json, os, sys, uuid
a = sys.argv[1:]
open(%r, "a").write("%%d %%s\\n" %% (os.getpid(), " ".join(a).replace("\\n", " ")))
def out(o): print(json.dumps(o, ensure_ascii=False), flush=True)
if "--agent" in a and os.path.exists(%r):   # 우리 에이전트를 모르는 agy
    out({"event": "result", "result": {"conversation_id": "", "status": "ERROR", "error": 'unknown agent "%%s" (available: none)' %% a[a.index("--agent") + 1]}})
    sys.exit(1)
sid = a[a.index("--conversation") + 1] if "--conversation" in a else "c-" + uuid.uuid4().hex[:6]
if "--input-format" not in a:
    out({"event": "init", "conversation_id": sid})
    out({"event": "result", "result": {"status": "SUCCESS", "response": "cold " + sid, "usage": {"input_tokens": 7}}})
    sys.exit()
n, said = 0, []
for line in sys.stdin:
    q = json.loads(line)["message"]["content"]
    if "죽어" in q: sys.exit(3)
    n += 1; said.append(q)
    if n == 1: out({"event": "init", "conversation_id": sid})
    out({"event": "step_update", "step_update": {"step_type": "agent_response", "step_index": n, "text_delta": "답 %%d" %% n, "state": "DONE"}})
    out({"event": "result", "result": {"status": "SUCCESS", "response": "답 %%d (pid %%d, %%s)" %% (n, os.getpid(), " / ".join(said)),
         "usage": {"input_tokens": 100 * n, "output_tokens": 10 * n, "cache_read_tokens": 1000 * n}}})
''' % (sys.executable, tmp + "/starts.log", tmp + "/old-agy"))
os.chmod(tmp + "/agy", os.stat(tmp + "/agy").st_mode | stat.S_IXUSR)

import talkctx                      # noqa: E402
from engines import warm           # noqa: E402
from engines.agy import Agy        # noqa: E402
from engines.base import Req       # noqa: E402

eng = Agy("gemini", {"warm": True})
pool = warm.pool("gemini")


def starts():
    return len(open(tmp + "/starts.log").read().splitlines()) if os.path.exists(tmp + "/starts.log") else 0


def ask(q, resume=None):
    sid, res = None, None
    for ev in eng.start(Req("talk", q, system="지시", tools="read", cwd=tmp, resume=resume, timeout=20)).events():
        if ev["t"] == "session":
            sid = ev["id"]
        elif ev["t"] == "result":
            res = ev
    return sid, res


def wait(fn, sec=5):
    end = time.time() + sec
    while time.time() < end and not fn():
        time.sleep(0.05)
    return fn()


print("1. 이어 묻기와 새 대화")
a, r1 = ask("하나")
a2, r2 = ask("둘", a)
check("이어 묻는 말은 켜 둔 같은 자리", a2 == a and starts() == 1 and "하나" in r2["text"] and "둘" in r2["text"], (a, a2, starts()))
b, r3 = ask("셋")
check("새 대화는 앞 대화에 붙지 않는다", b != a and "하나" not in r3["text"], r3["text"])
a3, r4 = ask("넷", a)
check("앞 대화로 돌아가면 그 자리", a3 == a and starts() == 2 and "답 3" in r4["text"], r4["text"])

print("2. 미리 켜 둔 새 자리")
check("새 자리를 하나 켠다", pool.keep() == "spawned" and wait(lambda: starts() == 3))
check("이미 있으면 더 켜지 않는다", pool.keep() == "ready" and starts() == 3)
c, r5 = ask("다섯")
check("새 대화는 켜 둔 자리로 바로", c not in (a, b) and starts() == 3, starts())
pool.keep()
rows = pool.status()
check("오래 쉰 것부터 닫아 셋을 넘지 않는다", len(rows) == 3 and b not in [w.sid for L in pool.seats.values() for w in L], rows)
check("쉰 지 오래면 닫는다", (time.sleep(0.05), pool.keep(rest=0.01))[1] and all(w.fresh() for L in pool.seats.values() for w in L), pool.status())
pool.most = 1
d, _ = ask("여섯")
pool.keep()
check("램이 빠듯하면(자리 하나) 하던 대화를 지킨다", [w.sid for L in pool.seats.values() for w in L] == [d], pool.status())
pool.leave(d)
check("다 찬 대화의 자리는 닫는다", not pool.seats)
pool.most = 3

print("3. 고장")
e, _ = ask("일곱")
_, r = ask("죽어", e)
check("켜 둔 것이 말없이 죽으면 한 번 켜고 끝나는 길로", r["ok"] and r["text"].startswith("cold"), r)
check("죽은 자리는 남지 않는다", all(w.alive() for L in pool.seats.values() for w in L), pool.status())
pool.shapes.clear()
pool.keep()
check("쓴 적 없는 모양이면 켜 두지 않는다", not any(w.fresh() for L in pool.seats.values() for w in L))
warm.close_all()
check("모두 닫기", not pool.seats and warm.room(100) >= warm.room(1) == 1)


print("4. 이 차례에 쓴 양")


class Kv(dict):
    set = dict.__setitem__


kv = Kv()
s, u1 = ask("가")
_, u2 = ask("나", s)
own1 = talkctx.own_usage(kv, s, u1["usage"], False)
own2 = talkctx.own_usage(kv, s, u2["usage"], True)
check("더해서 오는 값에서 이 차례 몫만", (own1["input_tokens"], own2["input_tokens"], own2["cache_read"], own2["output_tokens"]) == (100, 100, 1000, 10), (own1, own2))
check("표시 칸은 지운다", "sums" not in own2)
warm.close_all()

print("5. 우리 에이전트")


def last():
    return open(tmp + "/starts.log").read().splitlines()[-1]


def once(role, tools, **kw):
    return [ev for ev in eng.start(Req(role, "글", system="지시", tools=tools, cwd=tmp, timeout=20, **kw)).events() if ev["t"] == "result"][0]


ask("하나")
read = open(tmp + "/data/run/agy/.agents/agents/plop-read.md").read()
check("대화는 읽기 도구만 든 우리 에이전트로", "--agent plop-read --add-dir %s/data/run/agy" % tmp in last() and "tools: [view_file, search_web]" in read, last())
check("글로만 답하는 일은 도구 없는 에이전트로", once("plan", "none")["ok"] and "--agent plop-text" in last(), last())
once("talk", "read", allow=["mcp__calendar"])
check("바깥 연결 도구를 여는 말은 예전 길", "--agent" not in last(), last())
warm.close_all()
open(tmp + "/old-agy", "w").close()
n = starts()
r = once("plan", "none")
check("에이전트를 모르는 agy 면 예전 길로 다시", r["ok"] and starts() == n + 2 and "--agent" not in last(), (r, last()))
s, r = ask("둘")
check("그 뒤로는 묻지 않고 예전 길", r["ok"] and starts() == n + 3 and "--agent" not in last(), (r, last()))
eng._agent_off = 0
warm.close_all()
s, r = ask("셋")
check("켜 두는 자리도 같다", r["ok"] and "셋" in r["text"] and "--agent" not in last(), (r, last()))
eng._agent_off = 0
warm.close_all()
eng.start(Req("talk", "", system="지시", tools="read", cwd=tmp)).learn()
n = starts()
pool.keep()
wait(lambda: starts() == n + 1 and not any(w.alive() for L in pool.seats.values() for w in L))
check("켜자마자 꺼지는 모양은 되풀이해 켜지 않는다", pool.keep() == "ready" and starts() == n + 1, starts() - n)
warm.close_all()

print("6. 짧은 말을 맡는 AI 와 인터넷을 찾는 AI 가 다르면 둘 다 켜 둔다")
from types import SimpleNamespace   # noqa: E402
from unittest.mock import patch     # noqa: E402
import engines, worker              # noqa: E402
os.remove(tmp + "/old-agy")
eng._agent_off = 0
two = {"gemini": eng, "quick": Agy("quick", {"warm": True})}


def keep_warm(first, web, room=3):
    """worker 가 1분마다 하는 일을 한 번 하고, 켜 둘 모양이 생긴 AI 이름을 돌려준다."""
    warm.close_all()
    for name in two:
        warm.pool(name).shapes.clear()
    w = SimpleNamespace(cool={}, plop_url="", store=SimpleNamespace(get=lambda k: None), _choose_talk=lambda req: ([(two[web if req.get("web") else first], None)], None, None))
    w._talk_req = lambda *a: worker.Worker._talk_req(w, *a)
    with patch.object(engines, "confs", lambda: dict.fromkeys(two, {})), patch.object(engines, "get", two.get), patch.object(warm, "room", lambda free: room):
        worker.Worker._keep_warm(w)
    return sorted(name for name in two if warm.pool(name).shapes)


check("둘이 다르면 둘 다", keep_warm("quick", "gemini") == ["gemini", "quick"])
check("같으면 하나만", keep_warm("gemini", "gemini") == ["gemini"])
check("램이 빠듯하면 짧은 말을 맡는 AI 만", keep_warm("quick", "gemini", room=2) == ["quick"])
warm.close_all()
for name in two:
    warm.pool(name).shapes.clear()

print("7. 한 번 묻고 닫는 자리")


def onereq(q="나눠 줘", model=None):
    r = Req("plan", q, tools="none", cwd=tmp, timeout=20, model=model)
    r.once = True
    return r


def askonce(q="나눠 줘", model=None):
    return [ev for ev in eng.start(onereq(q, model)).events() if ev["t"] == "result"][0]


n = starts()
r = askonce()
check("켜 둔 것이 없으면 기다리지 않고 예전 길로", r["ok"] and r["text"].startswith("cold") and starts() == n + 1 and not pool.seats, r)
eng.start(onereq("")).ready()
check("말이 오면 하나를 켜 둔다", wait(lambda: starts() == n + 2) and pool._talking() == 0 and len(pool.status()) == 1, pool.status())
eng.start(onereq("")).ready()
check("이미 켜 둔 것이 있으면 더 켜지 않는다", starts() == n + 2)
s1, _ = ask("하나")
check("대화는 이 자리를 쓰지 않는다", starts() == n + 3 and sum(w.once for L in pool.seats.values() for w in L) == 1, pool.status())
r = askonce("폴더 정리해 줘")
check("켜 둔 자리로 바로 묻는다", r["ok"] and "폴더 정리해 줘" in r["text"] and "답 1" in r["text"] and starts() == n + 3, r)
check("쓰고 나면 닫는다", not any(w.once for L in pool.seats.values() for w in L), pool.status())
eng.start(onereq("")).ready()
wait(lambda: starts() == n + 4)
seat = next(w for L in pool.seats.values() for w in L if w.once)
seat.busy.acquire()
eng.start(onereq("")).ready()
check("켜 둔 것이 일하는 중이면 다음 것을 켠다", wait(lambda: starts() == n + 5), starts() - n)
seat.busy.release()
eng.start(onereq("", model="다른모델")).ready()
wait(lambda: starts() == n + 6)
check("모델이 바뀌면 예전 모양은 닫는다", [("다른모델" in " ".join(w.p.args)) for L in pool.seats.values() for w in L if w.once] == [True], pool.status())
for L in pool.seats.values():
    for w in L:
        if w.once:
            w.at -= warm.ONCE + 1
pool.keep()
check("쓰지 않은 채 오래면 닫는다", not any(w.once for L in pool.seats.values() for w in L), pool.status())
n, pool.most = starts(), 1
eng.start(onereq("")).ready()
check("램이 빠듯하면 켜 두지 않는다", starts() == n and not any(w.once for L in pool.seats.values() for w in L))
pool.most = 3
eng.start(onereq("")).ready()
wait(lambda: starts() == n + 1)
r = askonce("죽어")
check("켜 둔 것이 말없이 죽으면 예전 길로 한 번 더", r["ok"] and r["text"].startswith("cold"), r)
warm.close_all()
open(tmp + "/old-agy", "w").close()
n = starts()
r = askonce()
check("에이전트를 모르는 agy 면 예전 길로 다시", r["ok"] and starts() == n + 2 and "--agent" not in last(), (r, last()))
os.remove(tmp + "/old-agy")
eng._agent_off = 0
warm.close_all()
print("모두 통과" if not check.bad else "실패 %d: %s" % (len(check.bad), check.bad))
sys.exit(1 if check.bad else 0)
