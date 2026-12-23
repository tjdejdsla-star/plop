#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""나누기 맞힌 비율 재기 (v1.15): 사용자가 실제로 보낸 말로 만든 정답 세트(mine/tests/route_gold.json)를
지금 코드의 받기(worker.capture → 예약 → 말 나누기)에 그대로 넣어 보고, 처음 갈 곳과 쪼갠 수가 정답과 맞는지 잰다.

- AI 는 부르지 않는다(돈·시간 0, 몇 초). 받은 말을 규칙으로 처음 나누는 단계만 잰다.
  규칙으로 애매해서 대화 AI 에게 넘긴 말(route.to=pending)은 '넘김'으로 따로 센다(틀림이 아니라 1~2초 늦음).
- 서버를 고칠 때마다 돌린다. 맞힌 비율이 정답 세트의 floor 아래로 떨어지면 실패(종료 코드 1).
- 사람이 바꾸기 단추로 고친 말(kv route_fixes)은 --fixes <plop.db> 로 정답 세트에 더해 볼 수 있다(tools/route_gold_sync.py 가 정답 세트에 넣는다).

python3 tests/route_eval.py            요약과 틀린 것
python3 tests/route_eval.py --all      하나하나 다
python3 tests/route_eval.py --json     기계가 읽을 요약 (설정 화면의 '이번 주 맞힌 비율'과 같은 꼴)
"""
import json, os, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
GOLD = os.environ.get("PLOP_ROUTE_GOLD") or os.path.join(PLOP, "mine", "tests", "route_gold.json")

tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop-route-eval-"))
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_CLAUDE=tmp + "/none", PLOP_AGY=tmp + "/none",
                  PLOP_CODEX=tmp + "/none", PLOP_CARDS=os.path.join(PLOP, "cards.json"), PLOP_RAM_GATE="0", PLOP_PROBE="0",
                  PLOP_SELF_RESTART="0", PLOP_SESSIONS_DIR=tmp + "/sessions", PLOP_SCHED_TICK="99999", PYTHONDONTWRITEBYTECODE="1")
os.environ.setdefault("PLOP_TALK_FRONT", "0")   # 낱말 규칙이 가르는 길을 잰다
for d in (tmp + "/Work/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "parallel": 1}, f)
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True

import config, store as store_mod, worker as worker_mod   # noqa: E402


class Bad(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code = code


def build():
    st = store_mod.Store(tmp + "/data/plop.db")
    w = worker_mod.Worker(st, "http://127.0.0.1:1")
    # AI·Mac 을 건드리는 곳은 막는다: 고르기·어림·그림 찾기·Mac 파일 찾기
    w._prepick = lambda jid: None
    w._ref_att = lambda text: ("", None)
    w._find_mac = lambda text, f: {"parts": [], "talk": w._say(text, "(찾기)"), "find": {"where": f["where"]}}
    w._find_plop = lambda text, f: {"parts": [], "talk": w._say(text, "(찾기)"), "find": {"where": "plop"}}
    if getattr(worker_mod, "estimate", None):
        worker_mod.estimate = None
    routes = []
    try:
        import schedule
        sch = schedule.install(st, w, routes, Bad, tick=99999)
        try:
            import daily
            daily.install(st, sch, routes, Bad)
        except Exception:
            pass
    except Exception as e:
        sys.stderr.write("schedule install: %s\n" % e)
    import talkroute
    talkroute.install(st, w, routes, Bad)
    w._eval_routes = routes   # 시험이 /reroute·/route/week 손잡이를 쓰게
    return st, w


ATT = "\n\n[첨부]\n- 사진: /tmp/plop-eval/1.jpg\n(사진은 Read 도구로 그 파일을 열어 내용을 직접 보고 처리한다.)"


def first_route(w, it):
    """받기를 한 번 돌리고 (갈 곳, 일 수, 내 할 일 수) 를 돌려준다. 갈 곳: talk·task·mine·mixed·pending·quick·schedule·other"""
    out = w.capture(it["text"], "hub", "auto", None, att=ATT if it.get("att") else "")
    r = out.get("route") or {}
    parts = [p for p in out.get("parts") or [] if isinstance(p, dict)]
    tasks = parts
    mines = [x["event"] for x in out.get("schedule") or [] if x.get("event")] + [{"title": "메모"}] * (1 if out.get("memo") == "add" else 0)
    to = r.get("to") or "other"
    if mines and to != "mixed":
        to = "mine"   # 사람이 하는 일: 일정이나 메모로 간직
    if out.get("quick"):
        to = "quick"
    elif out.get("find") or out.get("drop") or out.get("me"):
        to = "talk" if not tasks and not mines else to
    return to, len(tasks), len(mines), [p.get("title") for p in tasks] + [p.get("title") for p in mines], [{"day": p["day"], "time": p["time"]} if p.get("day") else None for p in mines]


def judge(gold, to, n, nm):
    """(갈 곳 판정, 쪼개기 판정). 판정: ok | wait(AI 에게 넘김) | bad"""
    g = gold["to"]
    lo, hi = (gold.get("n") or [1, 1])
    if to == "pending":
        return "wait", None
    if to == "schedule":   # 때가 붙은 부탁을 예약으로 받음: 일로 맡긴 것과 같다 (일 수는 예약이 나눈다)
        return ("ok" if ("t" in g or "s" in g) else "bad"), None
    if to == "quick":   # 가벼운 부탁: 대화로 답하지만 일꾼이 한다 - 물음에도, 한 가지 일에도 맞다
        return ("ok" if ("a" in g or ("t" in g and lo <= 1)) else "bad"), None
    side = {"talk": "a", "task": "t", "mine": "m", "schedule": "t", "mixed": "x"}.get(to, "?")
    if side == "x":
        ok = "t" in g or g == "m"   # 일로 맡기고 물음에도 답함: 일 수가 맞으면 맞음
        return ("ok" if ok else "bad"), (("ok" if lo <= n <= hi else "bad") if "t" in g and n else None)
    if side == "m" or nm and not n:
        return ("ok" if "m" in g else "bad"), None
    if side not in g:
        return "bad", None
    if side == "t":
        return "ok", ("ok" if lo <= n <= hi else ("over" if n > hi else "under"))
    return "ok", None


def due_ok(want, dues):
    """정답 due {"day": "+1" | "MM-DD", "time": "HH:MM" | null} 와 붙은 때가 같은가. want 가 null 이면 때가 없어야 맞다."""
    from datetime import date, timedelta
    got = next((d for d in dues if d), None)
    if want is None:
        return got is None
    if not got:
        return False
    day = want.get("day") or ""
    today = date.today()
    if day.startswith("+"):
        exp = today + timedelta(days=int(day[1:]))
    elif day.startswith("wd"):   # wd4: 다가오는 금요일 (오늘이 그 요일이면 오늘)
        exp = today + timedelta(days=(int(day[2:]) - today.weekday()) % 7)
    else:
        mo, dd = [int(x) for x in day.split("-")]
        exp = date(today.year, mo, dd)
        if exp < today:
            exp = date(today.year + 1, mo, dd)
    return got.get("day") == exp.isoformat() and got.get("time") == want.get("time")


def fix_items(db):
    """돌고 있는 플롭의 plop.db 에서 사람이 바꾸기로 옮긴 말(kv route_fixes)을 정답으로 읽는다."""
    import sqlite3
    try:
        c = sqlite3.connect("file:%s?mode=ro" % db, uri=True)
        row = c.execute("SELECT v FROM kv WHERE k='route_fixes'").fetchone()
        c.close()
        L = json.loads(row[0]) if row and row[0] else []
    except Exception:
        return []
    out = []
    for i, f in enumerate(L):
        if not isinstance(f, dict) or f.get("to") not in ("talk", "task", "mine") or not f.get("text"):
            continue
        g = {"talk": {"to": "a"}, "task": {"to": "t", "n": [1, 8]}, "mine": {"to": "m"}}[f["to"]]
        out.append({"id": 5000 + i, "text": f["text"], "gold": g, "fix": True})
    return out


def run(items):
    st, w = build()
    rows = []
    for it in items:
        try:
            to, n, nm, titles, dues = first_route(w, it)
        except Exception as e:
            to, n, nm, titles, dues = "error:%s" % type(e).__name__, 0, 0, [], []
        dest, split = judge(it["gold"], to, n, nm)
        due = due_ok(it["gold"].get("due"), dues) if "due" in it["gold"] else None
        whole = dest == "ok" and split in (None, "ok") and due in (None, True)
        rows.append({"id": it["id"], "text": it["text"], "gold": it["gold"], "to": to, "n": n, "mine": nm, "titles": titles,
                     "dest": dest, "split": split, "due": due, "dues": dues, "ok": whole, "follow": bool(it.get("follow")),
                     "made": bool(it.get("made")), "fix": bool(it.get("fix"))})
    return rows


def summary(rows):
    real = [r for r in rows if not r["made"] and not r["fix"]]
    s = _sum(real)
    made = [r for r in rows if r["made"]]
    fix = [r for r in rows if r["fix"]]
    if made:
        s["made"] = _sum(made)
    if fix:
        s["fixes"] = _sum(fix)
    return s


def _sum(rows):
    N = len(rows)
    ok = sum(r["ok"] for r in rows)
    wait = sum(r["dest"] == "wait" for r in rows)
    bad = N - ok - wait
    tasks = [r for r in rows if r["split"] is not None]
    split_ok = sum(r["split"] == "ok" for r in tasks)
    return {"n": N, "ok": ok, "wait": wait, "bad": bad,
            "rate": round(100.0 * ok / N, 1) if N else None,                      # 처음부터 맞힘
            "rate_no_wait": round(100.0 * ok / (N - wait), 1) if N - wait else None,   # 넘긴 것 빼고 맞힘
            "split": {"n": len(tasks), "ok": split_ok, "over": sum(r["split"] == "over" for r in tasks),
                      "under": sum(r["split"] == "under" for r in tasks)},
            "dest_bad": sum(r["dest"] == "bad" for r in rows)}


def main(argv):
    with open(GOLD, encoding="utf-8") as f:
        gold = json.load(f)
    items = list(gold["items"])
    db = os.environ.get("PLOP_ROUTE_FIXES_DB") or os.path.join(PLOP, "data", "plop.db")
    if "--no-fixes" not in argv and os.path.exists(db):
        items += fix_items(db)
    rows = run(items)
    s = summary(rows)
    floor = gold.get("floor")
    if "--json" in argv:
        print(json.dumps(dict(s, floor=floor), ensure_ascii=False))
    else:
        print("정답 세트: 사용자가 보낸 말 %d개 (%s)" % (s["n"], os.path.basename(GOLD)))
        if s["n"]:
            print("  처음부터 맞힘 %d (%.1f%%) · AI 에게 넘김 %d · 틀림 %d" % (s["ok"], s["rate"], s["wait"], s["bad"]))
        print("  갈 곳 틀림 %d · 일 수 틀림 %d (더 잘게 %d, 덜 %d) / 일로 간 것 %d" % (
            s["dest_bad"], s["split"]["n"] - s["split"]["ok"], s["split"]["over"], s["split"]["under"], s["split"]["n"]))
        for key, name in (("made", "처음 보는 말로 만든 보기"), ("fixes", "바꾸기로 고친 말")):
            if s.get(key):
                m = s[key]
                print("  %s %d개: 맞힘 %d (%.1f%%) · 넘김 %d · 틀림 %d" % (name, m["n"], m["ok"], m["rate"], m["wait"], m["bad"]))
        show = rows if "--all" in argv else [r for r in rows if not r["ok"]]
        for r in show:
            mark = "맞음" if r["ok"] else ("넘김" if r["dest"] == "wait" else "틀림")
            g = r["gold"]["to"] + ("%s" % r["gold"]["n"] if r["gold"].get("n") else "")
            print("  %s #%d [정답 %s → %s %d%s] %s" % (mark, r["id"], g, r["to"], r["n"], (" 내할일%d" % r["mine"]) if r["mine"] else "",
                                                 r["text"][:60].replace("\n", " ⏎ ")))
            if r.get("due") is False:
                print("        때: %s (정답 %s)" % (r["dues"], r["gold"].get("due")))
            if r["split"] in ("over", "under") and "--all" not in argv:
                print("        나눈 것: " + " | ".join(t or "" for t in r["titles"]))
        if floor is not None and s["n"]:
            print("  기준(floor) %.1f%% %s" % (floor, "통과" if s["rate"] >= floor else "아래로 떨어짐"))
    if floor is not None and s["n"] and s["rate"] < floor:
        return 1
    mf = gold.get("floor_made")
    if mf is not None and s.get("made") and s["made"]["rate"] < mf:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
