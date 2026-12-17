#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""memo-1210 서버 통합: 진짜 서버를 임시 폴더에 띄우고 가짜 AI 답(HUB_MEMO_FAKE)으로 담기 → 읽기 → 꺼내 묻기 → 더 두기·적용을 끝까지 본다.
  python3 tests/memo_1210_server_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="memosrv-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
FAKE = tmp + "/memo.json"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_RAM_GATE="0", HUB_PROBE="0", PYTHONDONTWRITEBYTECODE="1", HUB_SUGGEST_CLOCK="0", HUB_SIGNALS="0", HUB_LINK_OFFLINE="1",
           HUB_MEMO_FAKE=FAKE, HUB_MEMO_WAIT="0.3", HUB_MEMO_TICK="0.5")
env.pop("HUB_PARALLEL", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    f.write('{"notify": {"quiet": ""}, "memo": {"rest_hours": 0}}')
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode("utf-8") if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def think(**kw):
    d = {"title": "한도 끝난 날 무료 대안", "gist": "무료 도구를 견준 글이에요.", "line": "한도가 찼을 때 이어받을 길로 쓸 만해요.", "project": "plop",
         "thread": None, "where": "plop · 한도 넘겨받기", "cost": "20분쯤, 되돌릴 수 있어요", "block": "없어요", "step": "이어받는 차례에 하나를 더하기",
         "small": True, "safe": True, "needs": [], "fit": 88, "topic": "한도", "same": [], "date": None, "read": "all",
         "ask": "이어받는 차례에 도구 하나를 더해 볼까요?", "why": "한도로 받아 둔 말이 쌓였어요."}
    d.update(kw)
    with open(FAKE, "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False)


think()
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
srv.stdout.readline()
try:
    wait_for(lambda: call("/state")[0] == 200, 20)
    db = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    now = time.time()
    db.execute("INSERT OR REPLACE INTO projects(name,about,state,created,updated) VALUES('plop','한 줄로 맡기는 앱','on',?,?)", (now, now))
    db.execute("INSERT INTO threads(project,title,state,created,updated) VALUES('plop','한도 넘겨받기','open',?,?)", (now - 86400, now - 600))
    db.commit()

    print("1. 링크만 보내면 조용히 담고, 뒤에서 읽어 생각을 적는다")
    c, d = call("/capture", {"text": "https://www.instagram.com/reel/FreeFive123/"})
    check("바로 '담아 뒀어요'", c == 200 and d.get("memo") == "keep" and d["parts"] == [], d)
    mid = d["memo_ids"][0]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == d["talk"]["reply_id"]), None))
    check("말풍선은 한 줄, 메모로 가는 고리", t and t["text"] == "담아 뒀어요." and (t.get("extra") or {}).get("memo", {}).get("id") == mid, t)
    m = wait_for(lambda: (lambda x: x if x["state"] != "reading" else None)(call("/memos/%d" % mid)[1]["item"]), 20)
    check("읽고 나면 생각이 적힘", m and m["title"] == "한도 끝난 날 무료 대안" and m["line"].startswith("한도가 찼을 때") and m["where"] == "plop · 한도 넘겨받기"
          and [x["text"] for x in m["log"]][:2] == ["담았어요.", "한도가 찼을 때 이어받을 길로 쓸 만해요."], m)

    print("2. 기준을 넘으면 꺼내 내 차례로 묻는다")
    m = wait_for(lambda: (lambda x: x if x["state"] == "out" else None)(call("/memos/%d" % mid)[1]["item"]), 20)
    check("꺼냄(state=out), 묻는 말과 까닭", m and "더해 볼까요" in m["ask"] and "쌓였어요" in m["why"] and m.get("thread_id"), m)
    ib = call("/inbox")[1]
    me = next((x for x in ib["me"] if (x.get("need") or {}).get("kind") == "memo"), None)
    check("받은 편지함 내 차례에 메모 카드", me and me["need"]["memo"] == mid and [a["id"] for a in me["need"]["acts"]] == ["apply", "later", "remind"], ib)
    st = call("/state")[1]
    check("state.memos.out", st["memos"]["out"] == mid and st["memos"]["n"] == 1, st["memos"])
    ls = call("/memos?state=all")[1]
    check("목록 맨 위가 꺼낸 것", ls["out"] == mid and ls["items"][0]["id"] == mid and ls["seg"]["out"] == 1, ls["seg"])

    print("3. 나중에")
    c, r = call(next(x for x in me["need"]["acts"] if x["id"] == "later")["call"]["path"], {})
    check("나중에 → 다시 담아 둠", c == 200 and r["item"]["state"] == "kept" and "나중에 보기로 하셨어요" in r["item"]["log"][-1]["text"], r)
    check("내 차례에서 내려가고 줄도 거둠", not [x for x in call("/inbox")[1]["me"] if (x.get("need") or {}).get("kind") == "memo"]
          and db.execute("SELECT state FROM threads WHERE id=?", (m["thread_id"],)).fetchone()[0] == "hidden")
    time.sleep(1.5)
    check("오늘은 다시 꺼내지 않음", call("/memos/%d" % mid)[1]["item"]["state"] == "kept" and call("/state")[1]["memos"]["out"] is None)

    print("4. 직접 적은 메모와 적용하기")
    think(title="뒷면 날짜", line="인쇄 질감 작업이 끝난 뒤가 좋아요.", project=None, where="아직 없어요", fit=30, small=False,
          step="뒷면에 날짜 한 줄을 찍는 시안 만들기", ask="", why="")
    c, d2 = call("/capture", {"text": "메모: 식물 카드 뒷면에 물 준 날짜가 손글씨처럼 찍히면 좋겠다"})
    mid2 = d2["memo_ids"][0]
    m2 = wait_for(lambda: (lambda x: x if x["state"] == "kept" else None)(call("/memos/%d" % mid2)[1]["item"]), 20)
    check("직접 적은 메모도 읽고 생각이 달림(제목은 내 말 그대로)", m2 and m2["title"].startswith("식물 카드 뒷면") and m2["fresh"] is True
          and m2["line"].startswith("인쇄 질감"), m2)
    c, r = call("/memos/%d/seen" % mid2, {})
    check("열어 보면 새 생각 고리가 꺼짐", c == 200 and r["item"]["fresh"] is False)
    c, r = call("/memos/%d/apply" % mid2, {"note": "봄 카드부터"})
    check("담아 둔 것을 열어 바로 맡김", c == 200 and r["ok"] and len(r["jobs"]) == 1 and r["item"]["state"] == "applied", r)
    sent = db.execute("SELECT text FROM entries ORDER BY id DESC LIMIT 1").fetchone()[0]
    check("맡긴 일에 첫걸음·덧붙인 말·참고 메모가 들어감", "뒷면에 날짜 한 줄을 찍는 시안" in sent and "봄 카드부터" in sent and "[참고 메모 #%d" % mid2 in sent, sent)
    j = wait_for(lambda: (lambda x: x if x["status"] in ("done", "failed") else None)(call("/jobs/%d" % r["jobs"][0])[1]["job"]), 40)
    check("맡긴 일이 끝까지 돎", j and j["status"] == "done", j)
    c, r = call("/memos/%d/note" % mid, {"text": "설치 없이 되는 것만"})
    check("생각 덧붙이기", c == 200 and r["item"]["log"][-1]["text"].startswith("덧붙이셨어요"))
    c, r = call("/memos", {"text": "https://www.instagram.com/reel/FreeFive123/"})
    check("같은 링크를 또 담으면 again", c == 200 and r["again"] is True and r["item"]["id"] == mid)
    check("꺼낸 것이 아닌데 더 두기는 409, 없는 메모는 404", call("/memos/%d/later" % mid, {})[0] == 409 and call("/memos/9999/fold", {})[0] == 404)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
print("\n모두 통과 %d" % ok_n)
