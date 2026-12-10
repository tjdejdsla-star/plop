#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""만져서 고치기(playground.py)·저절로 다듬기(autotune.py) 시험(2026-12-03). 가짜 Claude·임시 폴더·다른 포트로만 돈다.
진짜 plop(8787)·진짜 Mac 램 상태·진짜 앱 원본은 건드리지 않는다. python3 tests/tune_playground_test.py"""
import json, os, shutil, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubtune-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
LAB = WORK + "/작업실"
PRESS = tmp + "/pressure.json"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=HUB + "/tests/fake_claude.py",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HUB + "/cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0", FAKE_SLOW="1",
           HUB_REPORT_GATE="0", HUB_TUNE_FAKE=tmp + "/propose.py", HUB_TUNE_PRESSURE=PRESS, HUB_PLAYGROUND_FAKE=tmp + "/board.json",
           HUB_SCHED_TICK="1")
for k in ("HUB_PARALLEL", "HUB_FEEDBACK_MODE"):
    env.pop(k, None)
for d in (LAB, tmp + "/data", tmp + "/sessions", LAB + "/projects/hub-ios/AppShared/Native/Rebuild", LAB + "/tunetest", LAB + "/playground"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 2, "sian": {"auto": False},
               "tune": {"ram_wait_min": 1}, "blocked_dirs": ["mysite-host"]}, f)
# 가짜 앱 원본: 판이 지금 값을 파일에서 읽는지
with open(LAB + "/projects/hub-ios/AppShared/Native/Rebuild/PlopKit.swift", "w") as f:
    f.write("enum K {\n    static let bg = kc(0xF0F0F0, 0x000000)\n    static let side: CGFloat = 22\n    static let gap: CGFloat = 28\n"
            "    static let spring = Animation.spring(response: 0.40, dampingFraction: 0.70)\n}\n")
# 다듬을 것: n 이 작을수록 좋은 점수
with open(LAB + "/tunetest/calc.txt", "w") as f:
    f.write("설정\nn = 10\n끝\n")
# 가짜 제안자: 차례마다 정해 둔 수를 낸다(1: 7로 줄임, 2: 9로 늘림 → 되돌려야 함, 3: 4로 줄임, 4: 없는 글 → 못 고침)
with open(tmp + "/propose.py", "w") as f:
    f.write(r'''
import json, re, sys, time
prompt = sys.stdin.read()
work, rnd = sys.argv[1], int(sys.argv[2])
cur = re.search(r"n = (\d+)", open(work + "/calc.txt").read()).group(1)
if "SLOWAI" in prompt:
    time.sleep(1.5)
want = {1: "7", 2: "9", 3: "4"}.get(rnd)
if want:
    print(json.dumps({"idea": "n 을 %s 로" % want, "edits": [{"file": "calc.txt", "old": "n = " + cur, "new": "n = " + want}]}, ensure_ascii=False))
else:
    print(json.dumps({"idea": "없는 글 고치기", "edits": [{"file": "calc.txt", "old": "없는 글", "new": "x"}]}, ensure_ascii=False))
''')
with open(tmp + "/board.json", "w") as f:
    json.dump({"title": "시험 카드 판", "about": "카드 여백", "target": {"kind": "task", "where": "tunetest/card.css"},
               "preview": {"html": "<div class=c>카드</div>", "css": ".c{padding:calc(var(--pad)*1px)}<script>alert(1)</script>"},
               "controls": [{"id": "pad", "label": "안쪽 여백", "type": "range", "min": 0, "max": 40, "step": 1, "value": 12, "unit": "px"},
                            {"id": "bad id!", "label": "x", "type": "range"}, {"id": "c", "type": "color"}]}, f)
with open(LAB + "/playground/demo-board.json", "w") as f:
    json.dump({"title": "데모 판", "target": {"kind": "task", "where": "tunetest/x.css"},
               "controls": [{"id": "gap", "label": "사이", "type": "range", "min": 0, "max": 30, "value": 10, "unit": "px"},
                            {"id": "tone", "label": "바탕", "type": "gray", "value": "F4F4F4"},
                            {"id": "mode", "label": "꼴", "type": "select", "options": ["넓게", "좁게"], "value": "넓게"}]}, f)


def press(level):
    with open(PRESS, "w") as f:
        json.dump({"level": level, "free_pct": 50 if level == "ok" else 8, "ts": time.time()}, f)


press("ok")
ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        try:
            print(open(tmp + "/server.err").read()[-3000:])
        except OSError:
            pass
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None, raw=False):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            data = r.read()
            return r.status, (data.decode("utf-8") if raw else json.loads(data)), dict(r.headers)
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}"), {}


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def db():
    c = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    c.row_factory = sqlite3.Row
    return c


def tune(rid):
    return call("/tune/%d" % rid)[1]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/server.err", "w"))
srv.stdout.readline()
time.sleep(0.8)
try:
    print("1. 만져서 고치기: 판 목록과 화면")
    st, r, _ = call("/playground")
    names = [b["name"] for b in r.get("boards", [])]
    check("안에 든 plop 화면 판과 작업실 판이 보임: %s" % names, "plop-app" in names and "demo-board" in names)
    st, page, hd = call("/playground/b/plop-app", raw=True)
    check("판 화면이 열림", st == 200 and "맡기기" in page and "슬라이더" not in hd.get("Content-Security-Policy", "x"))
    check("화면에 보안 머리글(CSP)", "connect-src 'self'" in hd.get("Content-Security-Policy", ""))
    check("판 자료에 파일 경로 정규식은 화면에 안 나감", '"read"' not in page)
    st, b, _ = call("/playground/b/plop-app/json")
    v = {c["id"]: c["value"] for c in b["controls"]}
    check("지금 값을 실제 파일에서 읽음(side 22, 바탕 F0F0F0, 움직임 0.4/0.7): %s %s %s %s" % (v["side"], v["bg"], v["springR"], v["springD"]),
          v["side"] == 22 and v["bg"] == "F0F0F0" and v["springR"] == 0.4 and v["springD"] == 0.7)
    check("파일에 없는 값은 처음 값(radius 24)", v["radius"] == 24)
    st, page2, _ = call("/playground/page", raw=True)
    check("판 목록 화면", st == 200 and "판 만들기" in page2)

    print("2. 앱 원본 판은 고칠 거리로만")
    st, r, _ = call("/playground/b/plop-app/send", {"changes": {"side": 16, "gap": 28, "radius": 999, "bg": "e8e8e8"}, "note": "조금 더 촘촘하게"})
    check("보냄: %s" % r.get("say"), st == 200 and r["ok"] and r["n"] == 3 and r.get("draft"))
    t = open(LAB + "/" + r["draft"], encoding="utf-8").read()
    check("지시에 바뀐 값만(22 → 16, 둥글기는 범위 끝 40으로)", "22 pt → 16 pt" in t and "24 pt → 40 pt" in t and "묶음 사이" not in t)
    check("밝기와 덧붙인 말", "#F0F0F0 → #E8E8E8" in t and "덧붙인 말: 조금 더 촘촘하게" in t)
    check("앱 원본 파일은 그대로", "side: CGFloat = 22" in open(LAB + "/projects/hub-ios/AppShared/Native/Rebuild/PlopKit.swift").read())
    st, r, _ = call("/playground/b/plop-app/send", {"changes": {"side": 22}})
    check("바꾼 게 없으면 안 보냄", r.get("ok") is False)

    print("3. 다른 판은 plop 일로 맡김")
    st, r, _ = call("/playground/b/demo-board/send", {"changes": {"gap": 14, "tone": "dddddd", "mode": "좁게"}})
    check("일로 맡김: %s" % r.get("say"), r.get("ok") and r.get("jobs"))
    check("일 하나로(줄마다 갈라지지 않음): %d" % len(r["jobs"]), len(r["jobs"]) == 1)
    with db() as c:
        body = c.execute("SELECT * FROM jobs WHERE id=?", (r["jobs"][0],)).fetchone()
    body = dict(body) if body else {}
    check("일 글에 지시가 들어감", "[만져서 고치기]" in json.dumps(body, ensure_ascii=False) and "10 px → 14 px" in json.dumps(body, ensure_ascii=False))
    st, r, _ = call("/playground/b/nope/send", {"changes": {}})
    check("없는 판은 404", st == 404)

    print("4. AI 가 판 만들기(가짜 답)")
    st, r, _ = call("/playground/make", {"about": "시험 카드 여백을 만져 보고 싶어"})
    check("만드는 중", r.get("busy"))
    got = wait_for(lambda: [b for b in call("/playground")[1]["boards"] if b["title"] == "시험 카드 판"], 20)
    check("판이 생김", got)
    st, b, _ = call("/playground/b/%s/json" % got[0]["name"])
    check("잘못된 칸(이름·종류)은 버리고 한 칸만", [c["id"] for c in b["controls"]] == ["pad"])
    with db() as c:
        m = c.execute("SELECT * FROM msgs WHERE text LIKE '%판을 만들었어요%'").fetchone()
    check("알림이 감", m is not None)
    st, page3, _ = call("/playground/b/%s" % got[0]["name"], raw=True)
    check("AI 판 미리 보기는 스크립트 없는 틀(sandbox)", "sandbox" in page3)

    print("5. 저절로 다듬기: 주문서 확인")
    st, r, _ = call("/tune", {"spec": {"root": "../..", "files": ["x"], "measure": "true"}})
    check("작업실 밖은 거절", st == 400)
    open(LAB + "/tunetest/.env", "w").write("A=1")
    st, r, _ = call("/tune", {"spec": {"root": "tunetest", "files": [".env"], "measure": "true"}})
    check("비밀 파일은 거절", st == 400)
    st, r, _ = call("/tune", {"spec": {"root": "tunetest", "files": ["calc.txt"]}})
    check("재는 명령이 없으면 거절", st == 400)
    st, r, _ = call("/tune", {"preset": "nope"})
    check("없는 정해 둔 것은 404", st == 404)
    st, r, _ = call("/tune")
    check("정해 둔 다듬기(웹 물방울)가 목록에", any(p["name"] == "water-web" for p in r["presets"]))

    print("6. 고치고 재고 되돌리기")
    M = "{python} -c \"import re;print('score:', re.search(r'n = (\\d+)', open('calc.txt').read()).group(1))\""
    spec = {"title": "n 줄이기", "goal": "n 을 줄이기", "root": "tunetest", "files": ["calc.txt"], "measure": M, "better": "lower",
            "unit": "", "metric": "n", "rounds": 4, "repeat": 1, "margin": 0, "minutes": 5}
    st, r, _ = call("/tune", {"spec": spec})
    check("시작: %s" % r.get("say"), st == 200 and r["ok"])
    rid = r["id"]
    check("끝남", wait_for(lambda: tune(rid)["state"] in ("done", "failed", "stopped"), 60))
    d = tune(rid)
    check("처음 10 → 가장 좋은 4: %s → %s (%s)" % (d["base"], d["best"], d["why"]), d["base"] == 10 and d["best"] == 4)
    tr = d["tries"]
    check("1번 남김, 2번 되돌림, 3번 남김, 4번 못 고침: %s" % [(t["n"], t.get("score"), t["kept"]) for t in tr],
          [t["kept"] for t in tr] == [True, False, True, False] and tr[1]["score"] == 9 and tr[3]["score"] is None)
    check("되돌린 다음 수는 가장 좋은 판(7)에서 시작", "n = 4" in d["diff"] and "n = 10" in d["diff"])
    check("돌리는 동안 원본은 그대로", "n = 10" in open(LAB + "/tunetest/calc.txt").read())
    with db() as c:
        m = c.execute("SELECT * FROM msgs WHERE kind='ask' AND text LIKE '%n 줄이기%'").fetchone()
    check("넣을까요 카드", m is not None and "넣기" in (m["options"] or ""))
    st, r, _ = call("/msg/%d/reply" % m["id"], {"option": 0})
    check("카드에서 '넣기'", st == 200)
    check("원본에 들어감(n = 4)", wait_for(lambda: "n = 4" in open(LAB + "/tunetest/calc.txt").read(), 15))
    check("앞 판은 남겨 둠", os.path.exists(LAB + "/tunetest/calc.txt.bak-tune-%04d" % rid))
    with db() as c:
        leak = c.execute("SELECT COUNT(*) FROM jobs WHERE body LIKE '%넣기%' OR title LIKE '%넣기%'").fetchone()[0]
    check("답이 새 부탁으로 새지 않음", leak == 0)
    st, r, _ = call("/tune/%d/apply" % rid, {})
    check("두 번 넣지 않음", "이미" in r.get("say", ""))

    print("7. 램이 빠듯하면 기다렸다가, 풀리면 이어 감")
    with open(LAB + "/tunetest/calc.txt", "w") as f:
        f.write("설정\nn = 10\n끝\n")
    press("warn")
    st, r, _ = call("/tune", {"spec": dict(spec, title="램 시험", rounds=1)})
    rid2 = r["id"]
    check("빠듯해 기다리는 중으로 보임", wait_for(lambda: "램" in (tune(rid2).get("note") or ""), 20))
    check("기다리는 동안 재지 않음", tune(rid2)["base"] is None)
    press("ok")
    check("풀리자 끝까지 함", wait_for(lambda: tune(rid2)["state"] == "done", 60) and tune(rid2)["best"] == 7)

    print("8. 오래 빠듯하면 멈춤")
    press("critical")
    st, r, _ = call("/tune", {"spec": dict(spec, title="램 멈춤 시험", rounds=1)})
    rid3 = r["id"]

    def keep_press():
        press("critical")
        return tune(rid3)["state"] == "stopped"
    check("1분 넘게 빠듯해 멈춤", wait_for(keep_press, 90))
    check("까닭: %s" % tune(rid3)["why"], "램" in tune(rid3)["why"])
    press("ok")

    print("9. 멈추기와 일하는 AI 가 둔 주문서")
    os.makedirs(LAB + "/tune/inbox", exist_ok=True)
    with open(LAB + "/tune/inbox/n.json", "w") as f:
        json.dump(dict(spec, title="받은 주문서", rounds=3, goal="SLOWAI"), f, ensure_ascii=False)
    got = wait_for(lambda: [x for x in call("/tune")[1]["runs"] if x["title"] == "받은 주문서"], 90)
    check("주문서를 집어 감", got)
    rid4 = got[0]["id"]
    wait_for(lambda: tune(rid4)["state"] == "running", 20)
    st, r, _ = call("/tune/%d/stop" % rid4, {})
    check("멈추기", r.get("ok"))
    check("멈춤", wait_for(lambda: tune(rid4)["state"] in ("stopped", "done"), 30))
    check("주문서는 inbox-done 으로", not os.listdir(LAB + "/tune/inbox") and os.listdir(LAB + "/tune/inbox-done"))
    st, page4, _ = call("/tune/page", raw=True)
    check("다듬기 화면", st == 200 and "저절로 다듬기" in page4)
    st, s, _ = call("/state")
    check("state 에 tune 칸", "tune" in s)

    print("9-2. 같은 다듬기는 하나만(plopfix-538 '시작을 눌러도 카드가 남아 무한정 시작')")
    os.makedirs(LAB + "/projects/hub/web", exist_ok=True)
    with open(LAB + "/projects/hub/web/index.html", "w") as f:
        f.write("<!doctype html><p>물방울</p>\n")
    press("warn")     # 재기 전에 기다리게 해 두고 본다
    import threading
    outs = []
    ths = [threading.Thread(target=lambda: outs.append(call("/tune", {"preset": "water-web"}))) for _ in range(2)]
    [t.start() for t in ths]
    [t.join() for t in ths]
    ids = sorted({o[1].get("id") for o in outs})
    check("연달아 두 번 보내도 둘 다 받고 같은 번호: %s" % [o[1].get("say") for o in outs], all(o[0] == 200 for o in outs) and len(ids) == 1)
    st, r, _ = call("/tune", {"preset": "water-web"})
    check("세 번째도 새로 만들지 않음", r.get("dup") and r.get("id") == ids[0])
    live = [x for x in call("/tune")[1]["runs"] if x["title"] == "웹 물방울 끊김 줄이기" and x["state"] in ("queued", "running")]
    check("도는(기다리는) 같은 다듬기는 하나: %d" % len(live), len(live) == 1)
    wp = [p for p in call("/tune")[1]["presets"] if p["name"] == "water-web"][0]
    check("도는 동안 정해 둔 카드에 표시(live=%s)" % wp.get("live"), wp.get("live") == ids[0])
    st, page5, _ = call("/tune/page", raw=True)
    check("화면은 live 인 카드를 숨김", "!p.live" in page5)
    # 예전에 겹쳐 쌓인 것: 같은 주문서로 기다리는 기록을 하나 더 만들어 두면 목록을 열 때 하나로 합침
    src = json.load(open(LAB + "/tune/runs/%04d/state.json" % ids[0], encoding="utf-8"))
    dup_id = max(int(x) for x in os.listdir(LAB + "/tune/runs") if x.isdigit()) + 1
    os.makedirs(LAB + "/tune/runs/%04d" % dup_id)
    json.dump(dict(src, id=dup_id, state="queued", started=None), open(LAB + "/tune/runs/%04d/state.json" % dup_id, "w"), ensure_ascii=False)
    call("/tune")
    check("겹친 기록은 멈춤으로 합침: %s" % tune(dup_id)["why"], tune(dup_id)["state"] == "stopped" and "합쳤" in tune(dup_id)["why"])
    check("먼저 것은 그대로", tune(ids[0])["state"] in ("queued", "running"))
    call("/tune/%d/stop" % ids[0], {})
    check("멈춤", wait_for(lambda: tune(ids[0])["state"] in ("stopped", "done", "failed"), 40))
    wp = [p for p in call("/tune")[1]["presets"] if p["name"] == "water-web"][0]
    check("멈춘 뒤 시작 카드가 다시 보임(live 없음)", wp.get("live") is None)
    press("ok")

    print("10. 일 지시문에 두 기능 안내")
    import importlib
    sys.path.insert(0, HUB)
    _g = open(HUB + "/autotune.py", encoding="utf-8").read()
    check("autotune 안내 글", "[저절로 다듬기]" in _g)
    check("만져서 고치기 안내는 뺌(plopfix-539)", "작업실/playground/<영문-이름>" not in _g)
    print("모두 %d개 통과" % ok_n)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
    shutil.rmtree(tmp, ignore_errors=True)
