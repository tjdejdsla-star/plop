# -*- coding: utf-8 -*-
"""완주가 다음에 할 일을 고르는 순수 계산.

기록(events)만 보고 표를 만들고(fold), 표만 보고 다음 할 일 하나를 고른다(decide).
시계, 파일, AI 를 부르지 않으므로 어디서 끊겨도 같은 기록이면 늘 같은 답이 나온다.
기록과 답의 짝은 tests/finish_cases.json 에 있고, 윈도우판과 Rust 본체도 같은 파일로 시험한다.
규칙이 바뀌어도 옛 기록은 지우지 않고 더한다.

표의 한 줄 = 기준 하나.  claim: None(아직 모름) | "pass" | "fail" | "human"(사람만 볼 수 있음)
                          ver:   그 판정을 얻은 결과물의 판. 지금 판과 다르면 옛 증거다.
                          by:    통과라고 한 AI 대화들의 이름. 만든 대화는 세지 않는다.
"""
from __future__ import annotations
import copy

RULES = {
    "other_way": 1,     # 최고 기록이 이만큼 그대로면 같은 AI 가 노력을 올려 다른 길로
    "other_ai": 2,      # 이만큼 그대로면 다른 AI 가 이어받음
    "stop": 3,          # 이만큼 그대로면 막힘
    "rounds": 8,        # 고치기는 모두 합쳐 이만큼까지
    "calls": 60,        # 마지막 안전줄: 어떤 까닭으로든 AI 를 이만큼 불렀으면 멈춘다
    "waits": (30, 120, 600),                    # 잠깐 끊김: 같은 단계를 다시 하는 간격(초)
    "long": (600, 1800, 3600, 7200, 14400),     # 저절로 이어 했는데 한 걸음도 못 가고 또 막히면 이렇게 늘려 기다린다(초). 다 쓰면 사용자에게
    "eyes": 2,          # 눈으로 보는 기준은 지금 판에서 만들지 않은 대화 이만큼이 통과라고 해야 한다(다듬은 뒤에는 eyes 참고)
    "crash": 2,         # 같은 단계가 까닭 없이 이만큼 죽으면 다른 AI, 한 번 더 죽으면 멈춤
}
AUTO = {"limit", "net"}                              # 풀리면 저절로 이어 하는 멈춤
ASK = {"login", "disk", "pay", "denied", "folder"}   # 사용자가 하실 일. 해결되면 저절로 이어 함
ONLY_YOU = {"user", "still", "broken"}               # 사용자가 눌러야만 다시 움직임
WORK = {"make", "fix", "polish", "merge"}            # 결과물을 바꾸는 단계
USES_AI = {"plan", "make", "look", "fix", "polish"}


def new():
    return {"crits": {}, "full": False, "ver": 0, "best": None, "passed": None, "checked": None,
            "rounds": 0, "stall": 0, "calls": 0, "nets": 0, "dead": 0, "idle": 0, "ai": 0, "says": 0, "notes": 0, "polished": False,
            "gen": 1, "n": 0, "step": None, "hold": None, "sends": {}, "makers": [], "end": None, "rules": {}}


def rule(s, name):
    """이 일의 규칙. 첫 줄(plan)에 따로 적어 둔 것이 앞선다."""
    return s["rules"].get(name, RULES[name])


def eyes(s, k):
    """기준 k 를 지금 판에서 직접 해 봐야 할 AI 의 수. 이만큼이 통과시킨 판을 다듬기만 했으면 한 명이면 된다: 깨졌으면 그 판으로 돌아간다."""
    n, was = rule(s, "eyes"), s["passed"]["crits"].get(k) if s["passed"] and s["passed"]["ver"] != s["ver"] else None
    return 1 if was and was["claim"] == "pass" and len(was["by"]) >= n else n


def _row(kind):
    return {"kind": kind, "claim": "human" if kind == "human" else None, "ver": None, "by": [], "unsure": 0}


def _need(crits):
    """AI 나 명령으로 볼 수 있는 기준."""
    return {k: c for k, c in crits.items() if c["claim"] != "human"}


def _score(crits, now):
    """통과한 기준의 수. 그사이 사람 몫이 된 것은 양쪽에서 똑같이 뺀다."""
    return sum(1 for k, c in crits.items() if c["claim"] == "pass" and now[k]["claim"] != "human")


def _snap(s):
    return {"ver": s["ver"], "crits": copy.deepcopy(s["crits"])}


def _table_of(s, snap):
    """그 판의 표. 그 뒤에 사람 몫이 된 기준은 사람 몫으로 둔다."""
    return {k: (s["crits"][k] if s["crits"][k]["claim"] == "human" else c) for k, c in snap["crits"].items()}


def _return_to(s, snap):
    if snap["ver"] != s["ver"]:
        s["crits"], s["ver"], s["checked"] = copy.deepcopy(_table_of(s, snap)), snap["ver"], snap["ver"]


def _to_best(s):
    """가장 좋았던 판과 그 판의 증거로 돌아간다."""
    if s["best"] is None:
        s["best"] = _snap(s)
    _return_to(s, s["best"])


def _stop(s, why, until=None):
    if why in AUTO | ASK and s["idle"] >= len(rule(s, "long")):
        why, until = "still", None       # 이어 해도 자꾸 그 자리: 혼자 돌지 않고 사용자에게
    s["hold"] = {"why": why, "until": until,
                 "wait": rule(s, "long")[s["idle"]] if why in AUTO and until is None else None}
    s["gen"] += 1                        # 앞서 돌던 것의 답은 이제 받지 않는다
    s["nets"] = s["dead"] = 0


def fold(events, s=None):
    s = s or new()
    for e in events:
        s = apply(s, e)
    return s


def apply(s, e):
    t = e["t"]
    if t == "plan":                      # 맨 처음 plop 이 적는 기준. 0번은 늘 하신 말씀 그대로
        s["crits"], s["full"] = {k: _row(kind) for k, kind in e["crits"]}, bool(e.get("full"))
        s["rules"] = dict(e.get("rules") or {})
        return s
    if t == "more":                      # 만드는 사이 다른 AI 가 찾은 빠진 기준. 그사이 말씀이 바뀌었으면 버린다
        if not s["full"] and e.get("says", 0) == s["says"]:
            s["crits"].update({k: _row(kind) for k, kind in e["add"] if k not in s["crits"]})
            s["full"] = True
        return s
    if t == "have":                      # 이미 있는 결과에서 시작: 만들기를 건너뛰고 확인부터
        s["ver"], s["makers"] = e["ver"], [e["who"]] if e.get("who") else []
        return s
    if t == "hold":                      # 사용자가 멈춤 / 한도 / 끊김 / plop 이 스스로 다시 켜기 전(restart)
        if not s["end"] and (not s["hold"] or e["why"] == "user"):      # 이미 멈춰 있으면 사용자의 멈춤만 덮는다
            _stop(s, e["why"], e.get("until"))
        return s
    if t == "go":                        # 이어 하기
        by_you = e.get("by") == "user"
        if not s["hold"] or not (by_you or (e.get("why") == s["hold"]["why"] and e["why"] not in ONLY_YOU)):
            return s                     # 사용자가 멈춘 것은 사용자만 다시 움직인다. 저절로 이어 하기는 그 까닭이 풀렸을 때만
        s["idle"] = 0 if by_you else s["idle"] + (s["hold"]["why"] in AUTO | ASK)
        s["nets"] = 0 if by_you or s["hold"]["why"] != "net" else len(rule(s, "waits"))     # 한 번 길게 쉬었으면 다음은 딱 한 번만 불러 본다
        s["hold"] = None
        s["gen"] += 1
        if s["step"] and s["step"]["do"] != "send":
            s["step"]["gen"] = s["gen"]  # 멈출 때 하던 단계를 이번 세대로 다시 잡는다
            s["calls"] += _cost(s["step"])
        for crits in [s["crits"]] + [x["crits"] for x in (s["best"], s["passed"]) if x]:
            for k in e.get("touched", ()):   # 그사이 바깥이 바뀌었으면 앞선 판의 증거도 함께 낡은 것이 된다
                if k in crits and crits[k]["claim"] == "pass":
                    crits[k].update(claim="human" if crits[k]["kind"] == "human" else "pass", ver=None, by=[])
        return s
    if t == "say":                       # 더하거나 바꾼 말씀, 또는 "이건 좋아요"(ok). 끝난 뒤에 하셔도 거기서 이어 간다
        s["crits"].update({k: _row(kind) for k, kind in e.get("add", ())})
        for k in e.get("drop", ()):
            s["crits"].pop(k, None)
        for k in e.get("ok", ()):
            if k in s["crits"]:
                s["crits"][k].update(kind="human", claim="pass", ver=s["ver"], by=["user"])
        if e.get("ok") and not (e.get("add") or e.get("drop")):     # 좋다고만 하셨으면 새로 다듬거나 다시 보지 않는다. 남은 것이 없어졌으면 완주다
            if s["end"] and all(c["claim"] == "pass" for c in s["crits"].values()):
                s["end"] = "finish"
            return s
        s["end"] = None
        if e.get("undone") and s["ver"]:
            for k, kind in e.get("add", ()):    # 아직 안 한 것이 뻔한 말씀: 확인하느라 돌지 않고 바로 만드는 AI 에게
                if kind != "human":
                    s["crits"][k].update(claim="fail", ver=s["ver"])
        if e.get("cut") and s["step"] and s["step"]["do"] != "send":
            s.update(step=None, gen=s["gen"] + 1, nets=0, dead=0)       # 하던 것이 쓸모없어졌으면 그 자리에서 끊는다
        s.update(best=None, passed=None, checked=None, stall=0, rounds=0, calls=0, idle=0, notes=0, polished=False, says=s["says"] + 1)
        return s
    if t == "open":                      # 끝난 것을 원본에 합치려다 막혔다: 표는 그대로 두고 다시 이어 간다
        s["end"] = None
        return s
    if t == "enough":                    # "지금 결과로 마치기", 또는 말씀하신 때가 됨. 지금까지 가장 좋은 판으로 끝낸다
        if not s["end"] and not (s["step"] and s["step"]["do"] == "send"):
            if s["best"]:
                _to_best(s)
            s.update(step=None, hold=None, gen=s["gen"] + 1, end="enough")
        return s
    if t == "back":                      # 앞선 판으로 되돌림: 그 판의 증거가 그대로 살아 있다
        for snap in (s["passed"], s["best"]):
            if snap and snap["ver"] == e["ver"]:
                _return_to(s, snap)
                break
        s["notes"] = 0 if s["polished"] else s["notes"]
        return s
    if t == "sent":                      # 보냈는지 사용자(나 받는 쪽)가 확인해 줌
        s["step"] = None
        s["sends"][e["key"]] = "done"
        if not e["ok"]:
            s["sends"].pop(e["key"])
        return s
    if t == "begin":
        do = e["do"]
        s["n"] += 1
        s["step"] = {"id": s["n"], "do": do, "gen": s["gen"]}
        if e.get("ai", 1) != 1:
            s["step"]["ai"] = e["ai"]    # 함께 부르는 AI 의 수
        s["calls"] += _cost(s["step"])
        if do in ("fix", "stuck"):
            _to_best(s)
        if do == "fix":
            s["rounds"] += 1
            s["polished"] = s["polished"] or bool(e.get("notes"))     # 고치면서 더 나아질 것까지 함께 맡겼으면 따로 다듬지 않는다
        if do == "polish":
            s["polished"], s["passed"] = True, _snap(s)
        if do == "merge":
            s["passed"] = None           # 바탕이 달라졌다: 다시 둘이 본다
        if do in WORK and e.get("who") and e["who"] not in s["makers"]:
            s["makers"] = sorted(s["makers"] + [e["who"]])
        if do == "send":
            s["sends"].setdefault(e["key"], "writing")
        return s

    # 여기부터는 단계의 결과. 세대나 번호가 다르면(멈춘 뒤 늦게 온 답, 겹쳐 온 답) 버린다.
    if not s["step"] or e.get("gen") != s["gen"] or e.get("id") != s["step"]["id"]:
        return s
    do = s["step"]["do"]
    if t == "fault" or (do == "make" and not e.get("ver")):     # 빈손으로 끝났다고 한 것도 탈로 센다
        k = e.get("kind", "empty")
        if k == "net" and s["nets"] < len(rule(s, "waits")):
            s["step"]["again"] = rule(s, "waits")[s["nets"]]    # 짧게 쉬고 같은 단계를 다시
            s["nets"] += 1
        elif k in AUTO or k in ASK:
            _stop(s, k, e.get("until"))
            return s
        else:                            # 꺼짐, 조용함, 환경이 깨짐, 처음 보는 오류. plop 까지 함께 꺼졌으면 다시 켜질 때 이 줄을 적는다
            s["dead"] += 1
            s["step"]["again"] = 0
            if s["dead"] == rule(s, "crash"):
                s["ai"] += 1
            elif s["dead"] > rule(s, "crash"):
                _stop(s, "broken")
                return s
        s["calls"] += _cost(s["step"])
        return s

    s["nets"] = s["dead"] = s["idle"] = 0
    s["step"] = None
    if do == "plan":
        s["crits"].update({k: _row(kind) for k, kind in e["add"] if k not in s["crits"]})
        s["full"] = True
    elif do in WORK:
        for k in e.get("wrong", ()):     # "이 기준은 틀렸어요": 다른 AI 가 보고 맞다고 하면 사람 몫이 된다
            if k in s["crits"] and s["crits"][k]["claim"] == "fail":
                s["crits"][k].update(claim=None, ver=None, by=[])
        if e["ver"] == s["ver"]:
            s["stall"] += do == "fix"    # 고친 것이 없다: 확인하느라 시간을 쓰지 않고, 나아지지 않은 것으로 센다
            return s
        hit = e.get("touched")
        s["ver"], s["checked"] = e["ver"], None
        for k, c in s["crits"].items():
            touched = hit is None or k in hit or c["claim"] == "fail"
            if c["kind"] == "human":
                if touched:
                    c.update(claim="human", ver=None, by=[])
                elif c["claim"] == "pass":
                    c["ver"] = s["ver"]
            elif touched and c["claim"] != "human":
                c.update(claim=None, ver=None, by=[])
    elif do in ("run", "look"):
        who = [w for w in e.get("who", ()) if w not in s["makers"]]     # 만든 대화의 판정은 세지 않는다
        if do == "look" and not who:
            return s
        for k, v in e["got"].items():
            c = s["crits"].get(k)
            if not c or c["claim"] == "human":
                continue
            eyes = [w for w in e.get("eyes", {}).get(k, who) if w not in s["makers"]]     # 함께 보았어도 이 기준을 통과라고 한 대화만
            if v == "unsure":            # 볼 길이 없었다: 다른 AI 가 한 번 더, 그래도면 사람 몫
                c["unsure"] += 1
                c.update(claim="human" if c["unsure"] >= 2 else None, ver=None, by=[])
            elif v == "wrong":
                c.update(claim="human", ver=None, by=[])
            else:
                old = c["by"] if c["claim"] == "pass" and c["ver"] == s["ver"] else []
                c.update(claim=v, ver=s["ver"], by=sorted(set(old) | set(eyes)) if v == "pass" else [])
        s["notes"] = max(s["notes"], e.get("notes", 0))
        if all(c["claim"] for c in s["crits"].values()):
            if s["checked"] != s["ver"]:     # 이 판을 다 보았다: 최고 기록과 견준다
                s["checked"] = s["ver"]
                if s["best"] is None or _score(s["crits"], s["crits"]) > _score(s["best"]["crits"], s["crits"]):
                    s["best"], s["stall"] = _snap(s), 0
                elif s["best"]["ver"] != s["ver"]:
                    s["stall"] += 1
            elif s["best"] and s["best"]["ver"] == s["ver"]:
                s["best"] = _snap(s)         # 마지막에 다시 보다 틀린 것이 나왔다: 기록을 바로잡는다
    elif do == "send":
        s["sends"][e["key"]] = "done"
    elif do in ("finish", "left", "stuck") and decide(s)[0] == do:
        s["end"] = do                    # 끝맺기 직전에 표를 한 번 더 본다. 그사이 달라졌으면 끝맺지 않는다
    return s


def _cost(step):
    return step.get("ai", 1) if step["do"] in USES_AI else 0


def _open(crits):
    return sorted(k for k, c in crits.items() if c["claim"] in (None, "fail"))


def decide(s, sends=()):
    """→ (할 일, 덧붙일 것). 기록이 같으면 늘 같다."""
    if s["end"]:
        return ("over", s["end"])
    if s["hold"]:
        return ("wait", s["hold"]["why"])
    if s["step"]:
        if s["step"]["do"] == "send":    # 보내던 중에 끊겼다: 보냈는지 모르니 다시 보내지 않고 알아본다
            return ("ask-sent", s["step"]["id"])
        todo = ("again", s["step"]["do"])
        uses = s["step"]["do"] in USES_AI
    else:
        todo = _next(s, sends)
        uses = todo[0] in USES_AI
    if uses and s["calls"] >= rule(s, "calls"):
        return ("stuck", _open(s["crits"]))
    return todo


def _next(s, sends):
    if not s["ver"]:
        return ("make", None)
    if not s["full"]:                    # 기준을 다 뽑기 전에는 확인도 끝도 없다
        return ("plan", None)
    need = _need(s["crits"])
    if any(c["kind"] == "cmd" and c["claim"] is None for c in need.values()):
        return ("run", sorted(k for k, c in need.items() if c["kind"] == "cmd"))   # AI 없이 plop 이 직접. 싸므로 늘 전부
    miss, fail = [k for k, c in need.items() if c["claim"] is None], any(c["claim"] == "fail" for c in need.values())
    thin = sorted(k for k, c in need.items() if c["claim"] and (c["ver"] != s["ver"] or (c["kind"] == "eye" and len(c["by"]) < eyes(s, k))))
    if miss:                             # 고칠 것이 더 없으면 옛 증거뿐인 것까지 한 번에: 고친 것만 먼저 보고 나머지를 또 보면 두 배로 걸린다
        return ("look", sorted(miss + [k for k in thin if need[k]["kind"] == "eye" and not fail]))
    if fail:
        if s["passed"] and s["passed"]["ver"] != s["ver"]:      # 다듬다가 깨졌으면 모두 통과했던 판으로 되돌려 끝낸다
            return ("back", s["passed"]["ver"])
        top = s["best"] if s["best"] and s["best"]["ver"] != s["ver"] else _snap(s)
        bad = sorted(k for k, c in _table_of(s, top).items() if c["claim"] == "fail")
        if not bad:                      # 가장 좋았던 판에서 안 되던 것이 사람 몫이 되었다
            return ("back", top["ver"])
        if s["stall"] >= rule(s, "stop") or s["rounds"] >= rule(s, "rounds"):
            return ("stuck", bad)
        way = "ai" if s["stall"] >= rule(s, "other_ai") else "way" if s["stall"] >= rule(s, "other_way") else "same"
        return ("fix", [bad, way, top["ver"]])
    cmd = [k for k in thin if s["crits"][k]["kind"] == "cmd"]
    if cmd:
        return ("run", cmd)              # 통과했지만 옛 판의 증거뿐인 것
    if thin:
        return ("look", thin)            # 옛 증거뿐이거나 한 명만 본 것. 아직 안 본 AI 가 본다
    if s["notes"] and not s["polished"]:
        return ("polish", s["notes"])
    for k in sends:
        if s["sends"].get(k) != "done":
            return ("send", k)
    human = sorted(k for k, c in s["crits"].items() if c["claim"] == "human")
    return ("left", human) if human else ("finish", None)
