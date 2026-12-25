# -*- coding: utf-8 -*-
"""완주 계산(loop.py)이 지켜야 할 것을 아무렇게나 흔들어 본다: 아무 때나 꺼짐, 멈춤, 늦게 온 답, 겹쳐 온 답, 도중에 바뀐 말.
지킬 것은 loop 의 표를 믿지 않고 여기서 따로 센다. AI·바깥 없음. python3 tests/finish_loop_test.py [번 수]
정답 파일 tests/finish_cases.json 은 윈도우판과 Rust 본체도 함께 쓴다(다시 뽑기: --cases, 옛 기록은 지우지 않고 더한다. 규칙을 일부러 바꿨을 때만 답을 새로 적는다)."""
import collections, json, multiprocessing, os, random, sys
sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import loop  # noqa: E402
from _tools import check  # noqa: E402

NAMES = ["claude:1", "claude:2", "codex:1", "gemini:1", "gemini:2"]
KINDS = ("net", "limit", "dead", "login", "disk", "env", "처음 보는 것")
R = loop.RULES


def one(seed, keep=None):
    r = random.Random(seed)
    crits = [["c0", "eye"]] + [["c%d" % i, r.choice(("cmd", "eye"))] for i in range(1, r.randint(1, 6))]
    if r.random() < .2:
        crits.append(["h", "human"])
    mood = dict(ok=r.choice((.2, .6, .9)), odd=r.choice((0, .1, .3)), fault=r.choice((0, .1, .1, .6)), empty=r.choice((0, 0, .5)))
    ev, s = keep if keep is not None else [], loop.new()
    seen = collections.defaultdict(set)      # (판, 기준) → 통과라고 한 AI 들. 여기서 따로 센다
    makers, stale = set(), []
    st = collections.Counter()
    rounds = calls = idle = says = 0
    sent = 0
    base, shone = None, False                # 둘이 통과시킨 뒤 다듬기 시작한 판, 이번 말씀에서 이미 다듬었나

    def put(e):
        nonlocal s, base, shone
        if e["t"] == "say" and "ok" not in e or e.get("do") == "merge":
            base, shone = None, shone and e["t"] != "say"
        ev.append(e)
        s = loop.apply(s, e)
        if r.random() < .05:                 # 꺼졌다 켜짐: 기억은 사라지고 기록만 남는다
            st["껐다 켬"] += 1
            again = loop.fold(json.loads(json.dumps(ev)))
            assert again == json.loads(json.dumps(s)), (seed, "다시 읽으니 다르다")
            s = again

    def same(e, why):                        # 이 줄은 표를 바꾸지 않아야 한다
        before = json.dumps(s, sort_keys=True)
        put(e)
        assert json.dumps(s, sort_keys=True) == before, (seed, why, e)

    late_more = False
    put({"t": "plan", "crits": [["c0", "eye"]]} if r.random() < .6 else {"t": "plan", "crits": crits, "full": True})
    have = r.random() < .2                   # 이미 있는 결과를 완주로 이어 하기
    if have:
        put({"t": "have", "ver": 1, "who": "claude:1"}); makers.add("claude:1")
    top = 1
    for turn in range(3000):
        if not s["full"] and not late_more and r.random() < .5:       # 만드는 사이 다른 AI 가 찾은 빠진 기준
            put({"t": "more", "add": crits[1:], "says": s["says"]}); late_more = True
        elif s["full"] and r.random() < .02:
            same({"t": "more", "add": [["z", "eye"]], "says": s["says"]}, "이미 다 뽑은 뒤의 것")
        x = r.random()
        if x < .03 and not s["end"]:         # 사용자가 멈춤. 그 뒤에는 무엇이 와도 그대로
            st["멈춤"] += 1
            if s["step"]:
                stale.append(dict(gen=s["gen"], id=s["step"]["id"]))
            put({"t": "hold", "why": "user"})
            for _ in range(3):
                assert loop.decide(s, ("mail",)) == ("wait", "user"), seed
                if stale:
                    st["늦은 답"] += 1
                    same(dict(r.choice(stale), t=r.choice(("done", "fault")), kind="limit", ver=99, got={"c0": "pass"}, who=["codex:1"], key="mail"), "늦게 온 답")
                same({"t": "hold", "why": r.choice(("limit", "net", "login", "restart"))}, "다른 까닭이 사용자의 멈춤을 덮음")
                same({"t": "go", "why": r.choice(("limit", "net", "login", "restart", "user"))}, "저절로 다시 움직임")
            hit = [k for k in s["crits"] if r.random() < .3]
            for v, k in seen:                # 바깥이 바뀌면 어느 판의 증거든 낡는다
                if k in hit:
                    seen[(v, k)].clear()
            idle = 0; calls += bool(s["step"] and s["step"]["do"] in loop.USES_AI)
            put({"t": "go", "by": "user", "touched": hit})
        elif x < .04 and not s["hold"] and not s["end"]:      # plop 이 스스로 다시 켬(새 판 넣기)
            put({"t": "hold", "why": "restart"})
            assert loop.decide(s)[0] == "wait", seed
            calls += bool(s["step"] and s["step"]["do"] in loop.USES_AI)
            put({"t": "go", "why": "restart"})
        elif x < .05 and says < 3:           # 도중이나 끝난 뒤에 하신 말씀
            says += 1; rounds = calls = idle = 0
            put({"t": "say", "add": [["n%d" % says, r.choice(("cmd", "eye"))]], "cut": r.random() < .3})
            assert not s["end"], seed
        elif x < .052:                       # 이대로 끝내기
            busy = s["step"] and s["step"]["do"] == "send"
            was, best = s["end"], s["best"] and s["best"]["ver"]
            if s["step"]:
                stale.append(dict(gen=s["gen"], id=s["step"]["id"]))
            put({"t": "enough"})
            assert busy or was or (s["end"] == "enough" and (best is None or s["ver"] == best)), seed

        elif x < .06 and s["ver"] and not (s["end"] or s["hold"] or s["step"]):       # 하는 사이 원본이 바뀌어 합침
            st["원본 합침"] += 1
            put({"t": "begin", "do": "merge", "who": "plop"})
            top += 1
            put({"t": "done", "gen": s["gen"], "id": s["step"]["id"], "ver": top, "touched": [k for k in s["crits"] if r.random() < .3]})

        do, arg = loop.decide(s, ("mail",))
        if do == "over":
            if stale:
                same(dict(r.choice(stale), t="done", ver=98, got={"c0": "fail"}, who=["codex:1"], key="mail"), "끝난 뒤 늦게 온 답")
            if s["end"] == "stuck" and s["best"]:
                assert s["ver"] == s["best"]["ver"], (seed, "막혔을 때 가장 좋은 판이 아니다")
            proven(s, seen, base, seed)
            st["끝 " + s["end"]] += 1
            if says < 3 and s["end"] != "enough" and r.random() < .3:       # 끝난 뒤에 다시 하신 말씀
                if s["end"] == "left" and r.random() < .5:
                    put({"t": "say", "ok": arg_human}); st["좋아요"] += 1
                    assert s["end"] == "finish", (seed, "좋다고 하셨는데 끝나지 않는다")
                    continue
                elif s["end"] != "stuck" and r.random() < .3:             # 원본에 합치려다 막혀 풀고 다시 확인한다
                    st["다시 염"] += 1
                    put({"t": "open"})
                    put({"t": "begin", "do": "merge", "who": "plop"})
                    top += 1
                    put({"t": "done", "gen": s["gen"], "id": s["step"]["id"], "ver": top, "touched": None if r.random() < .5 else [k for k in s["crits"] if r.random() < .3]})
                else:
                    says += 1; rounds = calls = idle = 0
                    put({"t": "say"} if r.random() < .5 else {"t": "say", "add": [["n%d" % says, "eye"]]})
                assert not s["end"], seed
                continue
            break
        if do == "wait":
            if arg in loop.ONLY_YOU:
                same({"t": "go", "why": arg}, "저절로 다시 움직임")
                st["사용자가 누르심"] += 1; idle = 0
                calls += bool(s["step"] and s["step"]["do"] in loop.USES_AI)
                put({"t": "go", "by": "user"})
            else:
                idle += 1
                assert idle <= len(R["long"]), (seed, "한 걸음도 못 가면서 저절로 자꾸 이어 한다")
                calls += bool(s["step"] and s["step"]["do"] in loop.USES_AI)
                put({"t": "go", "why": arg})
            continue
        if do == "ask-sent":
            put({"t": "sent", "key": "mail", "ok": True}); continue
        if do == "back":
            put({"t": "back", "ver": arg})
            assert s["ver"] == arg and loop.decide(s, ("mail",))[0] != "back", (seed, "되돌리기를 되풀이한다")
            continue
        assert not (have and do == "make"), (seed, "이미 있는 결과를 다시 만든다")
        if do != "again":
            if do == "finish" or do == "left":
                assert s["full"], (seed, "기준을 다 뽑지 않고 끝맺는다")
                arg_human = arg
            who = r.choice(NAMES)
            if do in loop.WORK:
                makers.add(who)
            if do == "polish":
                assert not shone, (seed, "두 번 다듬는다")
                base, shone = None, True
                proven(s, seen, base, seed, True)
                base = s["ver"]
            also = {"notes": 1} if do == "fix" and not shone and r.random() < .3 else {}      # 고치면서 더 나아질 것까지 함께
            shone = shone or bool(also)
            put(dict({"t": "begin", "do": do}, **({"key": arg} if do == "send" else dict(also, who=who) if do in loop.WORK else {})))
            calls += do in loop.USES_AI
            if do == "fix":
                rounds += 1
                bad, way, base = arg
                assert rounds <= R["rounds"], (seed, "고치기가 너무 많다")
                assert s["ver"] == base and bad and bad == sorted(k for k, c in s["crits"].items() if c["claim"] == "fail"), (seed, "고칠 곳이 그 판의 것이 아니다")
            if do == "send":
                sent += 1
                assert sent == 1, (seed, "두 번 보낸다")
                proven(s, seen, base, seed, True)
            work = arg
        assert s["step"]["do"] not in loop.USES_AI or calls <= R["calls"], (seed, "AI 를 너무 많이 부른다", calls)
        step, me = s["step"], dict(gen=s["gen"], id=s["step"]["id"])
        do = step["do"]
        if do in loop.USES_AI and r.random() < mood["fault"]:
            kind = r.choice(KINDS)           # dead 는 plop 까지 함께 꺼졌다가 다시 켜지며 적은 것이기도 하다
            before = s["hold"]
            put(dict(me, t="fault", kind=kind))
            calls += s["hold"] is None
            st["탈"] += 1
            continue
        if do == "send" and r.random() < .1:
            continue                         # 보내는 중에 꺼짐
        idle = 0
        if do == "plan":
            put(dict(me, t="done", add=crits[1:]))
        elif do in loop.WORK:
            if r.random() < mood["empty"]:   # 빈손
                if do == "make":
                    put(dict(me, t="done", ver=None)); calls += s["hold"] is None
                else:
                    was = s["stall"]
                    put(dict(me, t="done", ver=s["ver"], wrong=work[0][:1] if do == "fix" and r.random() < .3 else []))
                    assert do != "fix" or s["stall"] == was + 1, seed
                continue
            top += 1
            put(dict(me, t="done", ver=top, touched=None if r.random() < .2 else [k for k in s["crits"] if r.random() < .3]))
        elif do in ("run", "look"):
            who = r.sample(NAMES, r.choice((1, 2)))      # 가끔 만든 대화가 섞여 들어온다
            got = {k: ("pass" if r.random() < mood["ok"] else "unsure" if do == "look" and r.random() < mood["odd"] else "wrong" if do == "look" and r.random() < .05 else "fail") for k in work}
            eyes = {k: r.sample(who, 1) for k, v in got.items() if do == "look" and v == "pass" and len(who) > 1 and r.random() < .2}      # 한 명은 이 기준을 못 봤다
            if do == "run" or set(who) - makers:
                for k, v in got.items():
                    if v == "pass":
                        seen[(s["ver"], k)] |= {"plop"} if do == "run" else set(eyes.get(k, who)) - makers
                    else:
                        seen[(s["ver"], k)].clear()
            put(dict(me, t="done", got=got, who=who if do == "look" else [], notes=r.randint(0, 1), **({"eyes": eyes} if eyes else {})))
        else:
            put(dict(me, t="done", key="mail"))
        if r.random() < .1:
            same(dict(me, t="done", ver=77, got={"c0": "fail"}, who=["codex:1"], key="mail"), "같은 답이 두 번 옴")
    else:
        raise AssertionError((seed, "끝나지 않는다"))
    st["줄"] = len(ev)
    return s["end"], len(ev), st


def proven(s, seen, base, seed, sending=False):
    """완주나 확인만 남음이면: 볼 수 있는 기준마다 지금 판의 증거가 있고, 눈으로 볼 것은 만들지 않은 둘이 보았다. 둘이 본 판(base)을 다듬기만 했으면 한 명이다."""
    if not sending and s["end"] not in ("finish", "left"):
        return
    assert "c0" in s["crits"], (seed, "하신 말씀이 기준에서 빠졌다")
    for k, c in s["crits"].items():
        if c["claim"] == "human" or c["kind"] == "human":
            continue
        got = seen[(s["ver"], k)]
        assert c["claim"] == "pass" and got, (seed, k, "증거 없이 통과")
        assert c["kind"] != "eye" or len(got) >= R["eyes"] or base and len(seen[(base, k)]) >= R["eyes"], (seed, k, "만들지 않은 둘이 보지 않았다", got, base)   # 본 때에 만든 대화였던 것은 애초에 세지 않았다
    if not sending:
        assert (s["end"] == "left") == any(c["claim"] == "human" for c in s["crits"].values()), seed
        assert s["sends"].get("mail") == "done", seed


def always(kind, auto=True):
    """한 가지 탈만 끝없이 날 때, 사용자를 부르기까지 AI 를 몇 번 부르고 얼마나 기다리나."""
    s, n, wait = loop.apply(loop.new(), {"t": "plan", "crits": [["c0", "eye"]], "full": True}), 1, 0
    s = loop.apply(s, {"t": "begin", "do": "make", "who": "a"})
    while True:
        s = loop.apply(s, {"t": "fault", "kind": kind, "gen": s["gen"], "id": s["step"]["id"]})
        if s["hold"]:
            if s["hold"]["why"] in loop.ONLY_YOU:
                return n, wait
            wait += s["hold"]["wait"] or 0
            s = loop.apply(s, {"t": "go", "why": s["hold"]["why"]})
        else:
            wait += s["step"]["again"]
        n += 1
        assert n < 100, kind


def fixed(result, first=("fail",)):
    """늘 같은 결과만 내는 AI 를 붙였을 때 끝나기까지 부른 차례."""
    s, did, ver, i = loop.apply(loop.new(), {"t": "plan", "crits": [["c0", "eye"]], "full": True}), [], 1, 0
    while not s["end"]:
        do, arg = loop.decide(s)
        did.append(do if do != "fix" else "fix:" + arg[1])
        s = loop.apply(s, {"t": "begin", "do": do, "who": "m%d" % len(did)})
        i += 1
        e = {"t": "done", "gen": s["gen"], "id": s["step"]["id"]}
        if do in ("make", "fix"):
            ver += result != "그대로" or do == "make"
            e.update(ver=ver)
        elif do == "look":
            e.update(got={"c0": "pass" if result == "늘 통과" else "fail"}, who=["r%d" % i])
        s = loop.apply(s, e)
    return s["end"], did


def many(a):
    c, most, tot = collections.Counter(), 0, collections.Counter()
    for i in range(*a):
        end, k, st = one(i)
        c[end] += 1; most = max(most, k); tot.update(st)
    return c, most, tot


def answers(ev):
    s, out = loop.new(), []
    for e in ev:
        s = loop.apply(s, e)
        out.append(json.loads(json.dumps(loop.decide(s, ("mail",)))))
    return out


def pairs(ev, nxt):
    """줄의 종류와 그 뒤 할 일의 짝. 정답 파일은 이 짝이 모두 들어갈 때까지 고른다."""
    was, shone = None, ""
    for e, n in zip(ev, nxt):
        shone = "" if e["t"] == "say" or e.get("do") == "merge" else "다듬음" if e.get("do") == "polish" else "함께" if e["t"] == "begin" and e.get("notes") else shone
        if e["t"] == "done" and shone and n[0] in ("look", "finish", "left", "polish", "back"):      # 다듬은 뒤의 확인은 짝을 따로 센다
            yield (shone, was, n[0])
        yield (e["t"], e.get("kind") or e.get("why") or e.get("do") or e.get("by") or ("eyes" in e and "eyes") or ("ok" in e and "ok"), was, n[0], n[1][1] if n[0] == "fix" else n[1] if n[0] in ("wait", "over") else None)
        was = n[0]


CASES = os.path.join(HERE, "finish_cases.json")


def more_cases(most=60):
    """정답 파일에 아직 없는 짝이 든 기록을 더한다."""
    out = [dict(c, next=answers(c["events"])) for c in json.load(open(CASES, encoding="utf-8"))] if os.path.exists(CASES) else []
    have, pool = {p for c in out for p in pairs(c["events"], c["next"])}, []
    for seed in range(6000):
        ev = []
        one(seed, ev)
        ev = json.loads(json.dumps(ev))
        nxt = answers(ev)
        if 6 <= len(ev) <= 60:
            pool.append((seed, ev, nxt, set(pairs(ev, nxt))))
    for _ in range(most):
        seed, ev, nxt, got = max(pool, key=lambda c: len(c[3] - have) / (10 + len(c[1])))
        if not got - have:
            break
        have |= got
        out.append({"name": "%s-%d" % (nxt[-1][1], seed), "events": ev, "next": nxt})
    with open(CASES, "w", encoding="utf-8") as f:
        f.write("[\n" + ",\n".join(json.dumps(c, ensure_ascii=False, separators=(",", ":")) for c in out) + "\n]\n")
    print(len(out), "가지")


def step(s, **e):
    return loop.apply(s, dict(e, gen=s["gen"], id=s["step"]["id"]))


def made(rules=None, crits=(("c0", "eye"),)):
    s = loop.apply(loop.new(), {"t": "plan", "crits": [list(c) for c in crits], "full": True, "rules": rules or {}})
    s = loop.apply(s, {"t": "begin", "do": "make", "who": "m1"})
    return step(s, t="done", ver="v1")


def rules():
    print("1. 한 가지 탈만 끝없이 나면 AI 를 몇 번 부르고 사용자에게 오나")
    for kind, most in (("net", 9), ("limit", 6), ("login", 6), ("dead", 3), ("env", 3), ("처음 보는 것", 3)):
        n, wait = always(kind)
        check("%s: %d번 부르고 멈춤 (그사이 %.1f시간 쉼)" % (kind, n, wait / 3600), n == most, n)
    check("늘 통과면 바로 끝", fixed("늘 통과") == ("finish", ["make", "look", "look", "finish"]), fixed("늘 통과"))
    check("늘 안 되면 세 길을 해 보고 막힘", fixed("늘 안 됨") == ("stuck", ["make", "look", "fix:same", "look", "fix:way", "look", "fix:ai", "look", "stuck"]), fixed("늘 안 됨"))
    check("고친 것이 없으면 다시 보지 않음", fixed("그대로") == ("stuck", ["make", "look", "fix:same", "fix:way", "fix:ai", "stuck"]), fixed("그대로"))

    print("2. 일마다 다른 규칙 (보통 일은 한 번 보고 한 번 고친다)")
    s = made({"rounds": 1, "eyes": 1})
    s = loop.apply(s, {"t": "begin", "do": "look"})
    s = step(s, t="done", got={"c0": "fail"}, who=["r1"])
    check("안 되면 고치기", loop.decide(s)[0] == "fix", loop.decide(s))
    s = loop.apply(s, {"t": "begin", "do": "fix", "who": "m1"})
    s = step(s, t="done", ver="v2")
    s = loop.apply(s, {"t": "begin", "do": "look"})
    check("그래도 안 되면 한 번으로 그침", loop.decide(step(json.loads(json.dumps(s)), t="done", got={"c0": "fail"}, who=["r2"]))[0] == "stuck")
    check("한 명만 보아도 끝", loop.decide(step(s, t="done", got={"c0": "pass"}, who=["r2"]))[0] == "finish")

    print("3. 도중이나 끝난 뒤에 하신 말씀")
    s = loop.apply(made(), {"t": "begin", "do": "look", "ai": 2})
    s = step(s, t="done", got={"c0": "pass"}, who=["r1", "r2"])
    check("함께 부른 AI 를 모두 셈", s["calls"] == 3, s["calls"])
    s = step(loop.apply(s, {"t": "begin", "do": "finish"}), t="done")
    check("끝남", s["end"] == "finish")
    s = loop.apply(s, {"t": "say", "add": [["s1", "eye"]], "undone": True})
    check("아직 안 한 말씀이면 확인하지 않고 바로 고치기", loop.decide(s) == ("fix", [["s1"], "same", "v1"]), loop.decide(s))
    s = loop.apply(made(crits=(("c0", "eye"), ("c1", "human"))), {"t": "begin", "do": "look", "ai": 2})
    s = step(loop.apply(step(s, t="done", got={"c0": "pass"}, who=["r1", "r2"]), {"t": "begin", "do": "left"}), t="done")
    s, n = loop.apply(s, {"t": "say", "ok": ["c1"]}), s["calls"]
    check("직접 보고 좋다고 하시면 AI 를 더 부르지 않고 완주", loop.decide(s) == ("over", "finish") and s["calls"] == n, s)
    s = loop.apply(loop.apply(loop.new(), {"t": "plan", "crits": [["c0", "eye"]]}), {"t": "say", "add": [["s1", "eye"]], "undone": True})
    check("만들기 전이면 그대로 만들기", loop.decide(s) == ("make", None) and s["crits"]["s1"]["claim"] is None, s)

    print("4. 다듬기")
    s = step(loop.apply(made(), {"t": "begin", "do": "look", "ai": 2}), t="done", got={"c0": "pass"}, who=["r1", "r2"], notes=1)
    s = step(loop.apply(s, {"t": "begin", "do": "polish", "who": "m1"}), t="done", ver="v2")
    check("다듬은 판은 다시 보되", loop.decide(s) == ("look", ["c0"]), loop.decide(s))
    s = loop.apply(s, {"t": "begin", "do": "look"})
    one_eye = step(json.loads(json.dumps(s)), t="done", got={"c0": "pass"}, who=["r3"], notes=1)
    check("한 명이면 되고, 또 다듬지 않는다", loop.decide(one_eye) == ("finish", None), loop.decide(one_eye))
    check("깨졌으면 둘이 통과시킨 판으로", loop.decide(step(json.loads(json.dumps(s)), t="done", got={"c0": "fail"}, who=["r3"])) == ("back", "v1"))
    s = step(loop.apply(one_eye, {"t": "begin", "do": "merge", "who": "m1"}), t="done", ver="v3")
    s = step(loop.apply(s, {"t": "begin", "do": "look"}), t="done", got={"c0": "pass"}, who=["r4"])
    check("원본과 합친 판은 다시 둘이", loop.decide(s) == ("look", ["c0"]), loop.decide(s))
    s = step(loop.apply(made(), {"t": "begin", "do": "look", "ai": 2}), t="done", got={"c0": "fail"}, who=["r1", "r2"], notes=1)
    s = step(loop.apply(s, {"t": "begin", "do": "fix", "who": "m1", "notes": 1}), t="done", ver="v2")
    s = step(loop.apply(s, {"t": "begin", "do": "look"}), t="done", got={"c0": "pass"}, who=["r3"], notes=1)
    check("고치면서 함께 다듬은 판은 둘이 보고", loop.decide(s) == ("look", ["c0"]), loop.decide(s))
    s = step(loop.apply(s, {"t": "begin", "do": "look"}), t="done", got={"c0": "pass"}, who=["r4"])
    check("따로 다듬지 않는다", loop.decide(s) == ("finish", None), loop.decide(s))
    s = loop.apply(s, {"t": "say", "add": [["s1", "eye"]], "undone": True})
    s = step(loop.apply(s, {"t": "begin", "do": "fix", "who": "m1"}), t="done", ver="v3")
    s = step(loop.apply(s, {"t": "begin", "do": "look", "ai": 2}), t="done", got={"c0": "pass", "s1": "pass"}, who=["r5", "r6"])
    check("새로 하신 말씀까지 되면 앞에서 다듬은 것을 다시 다듬지 않는다", loop.decide(s) == ("finish", None), loop.decide(s))

    print("5. 정답 파일 (윈도우판·Rust 본체와 함께 씀)")
    cases = json.load(open(CASES, encoding="utf-8"))
    bad = [(c["name"], n) for c in cases for n, (a, b) in enumerate(zip(answers(c["events"]), c["next"])) if a != b]
    check("기록 %d가지 %d줄의 답이 모두 같음" % (len(cases), sum(len(c["events"]) for c in cases)), not bad, bad[:5])


if __name__ == "__main__":
    if "--cases" in sys.argv:
        more_cases()
        raise SystemExit
    rules()
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
    print("6. %d번 흔들기" % n)
    p = min(4, multiprocessing.cpu_count())
    parts = [(i * n // (p * 8), (i + 1) * n // (p * 8)) for i in range(p * 8)]
    c, most, tot = collections.Counter(), 0, collections.Counter()
    with multiprocessing.Pool(p) as pool:
        for a, b, d in pool.imap_unordered(many, parts):
            c.update(a); most = max(most, b); tot.update(d)
    check("모두 지킴 %s, 가장 긴 기록 %d줄, 껐다 켬 %d번, 늦은 답 %d번" % (dict(c), most, tot["껐다 켬"], tot["늦은 답"]), sum(c.values()) == n)
    print("모두 통과")
