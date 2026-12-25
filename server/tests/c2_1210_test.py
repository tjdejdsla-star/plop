"""c2-1210: worker._run_one 끼울 자리(hooks.around) — 차례·인자 그대로·자리 없을 때 감싸기·다시 켤 때 이어받기(adopt)."""
import types
import os
import _tools
check = _tools.Check(stop=False)
import sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import hooks


# 1. 자리 있는 물건: 먼저 붙은 것이 안쪽
class T:
    HOOKS = hooks.table(("go",))

    def go(self, x, y=0, adopt=False, _core=False):
        if not _core and self.HOOKS["go"]["around"]:
            return hooks.run_around(self.HOOKS, "go", lambda *a, **k: self.go(*a, _core=True, **k), x, y=y, adopt=adopt)
        trail.append("core:%s:%s:%s" % (x, y, adopt))
        return "r"


trail = []
t = T()


def mk(tag):
    def f(nxt, x, *a, **k):
        trail.append(tag + ">")
        out = nxt(x, *a, **k)
        trail.append("<" + tag)
        return out + tag
    return f


hooks.around(t, "go", mk("A"), by="A")
hooks.around(t, "go", mk("B"), by="B")
out = t.go(1, y=2, adopt=True)
check("나중에 붙은 것이 바깥, 먼저 붙은 것이 안쪽", trail == ["B>", "A>", "core:1:2:True", "<A", "<B"])
check("결과가 안에서 밖으로 다듬어진다", out == "rAB")
check("adopt 같은 이름 인자가 끝까지 간다", "core:1:2:True" in trail)

# 2. 자리 없는 물건: 예전처럼 감싼다
class U:
    def go(self, x, adopt=False):
        return "u%s%s" % (x, adopt)


u = U()
hooks.around(u, "go", lambda nxt, x, **k: "[" + nxt(x, **k) + "]", by="C")
check("자리 없으면 감싸서 똑같이 동작", u.go(3, adopt=True) == "[u3True]")

# 3. 보기
reg = hooks.known("test", T.HOOKS)
row = [r for r in hooks.listing() if r["at"] == "test.go"]
check("listing 에 around 가 바깥부터 보인다", row and row[0]["around"] == ["B", "A"])

# 4. 진짜 worker: 일꾼마다 자리가 있고, adopt=True 가 조각을 지나도 TypeError 가 나지 않는다
import worker
src = open(worker.__file__, encoding="utf-8").read()
check("일꾼이 _run_one 자리를 만든다", 'self.hooks = hooks.known("worker", hooks.table(("_run_one",' in src)
check("_run_one 이 자리를 지난다", 'hooks.run_around(reg, "_run_one"' in src)
w = object.__new__(worker.Worker)
w.store = types.SimpleNamespace(job=lambda jid: None)   # 일꾼에는 늘 저장소가 있다(작업 폴더를 먼저 본다)
w.hooks = hooks.table(("_run_one",))
seen = []
orig = worker.Worker._run_one


def patched(self, jid, eng, model, more, before=None, adopt=False, _core=False):
    if not _core:
        return orig(self, jid, eng, model, more, before=before, adopt=adopt, _core=False)
    seen.append((jid, adopt, _core))
    return "done"


# 네 조각과 같은 꼴: (다음, jid, *a, **k)
hooks.around(w, "_run_one", lambda nxt, jid, *a, **k: nxt(jid, *a, **k), by="carryon")
hooks.around(w, "_run_one", lambda nxt, jid, *a, **k: nxt(jid, *a, **k), by="shipgate")
w2 = object.__new__(worker.Worker)
w2.hooks = hooks.table(("_run_one",))
check("일꾼끼리 자리가 섞이지 않는다", len(w.hooks["_run_one"]["around"]) == 2 and not w2.hooks["_run_one"]["around"])
worker.Worker._run_one = patched
try:
    try:
        r = w._run_one(7, "e", "m", more=False, adopt=True)
        check("다시 켤 때 이어받기(adopt) 가 조각을 지나 본래 일까지", r == "done" and seen == [(7, True, True)])
    except TypeError as e:
        check("다시 켤 때 이어받기(adopt) 가 조각을 지나 본래 일까지 (%s)" % e, False)
finally:
    worker.Worker._run_one = orig

# 5. 네 조각이 더는 바꿔 끼우지 않는다
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
for n in ("carryon.py", "shipgate.py", "guard.py", "worksite.py"):
    s = open(os.path.join(root, n), encoding="utf-8").read()
    check("%s 는 끼울 자리에 붙는다" % n, "worker._run_one = " not in s and 'hooks.around(worker, "_run_one"' in s)

print("\n%d 실패" % len(check.bad) if check.bad else "\n모두 통과")
sys.exit(1 if check.bad else 0)
