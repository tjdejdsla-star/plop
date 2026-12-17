#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""제안 조각 시험 (v1.16).  python3 tests/suggest_test.py
1은 서버 없이(주소 고르기·답 읽기), 2부터는 가짜 Claude 와 가짜 제안 답(HUB_SUGGEST_FAKE)으로 서버를 띄워 본다."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubsug-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
FAKE = tmp + "/answer.txt"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", FAKE_PLAN_DELAY="0.1", HUB_SCHED_TICK="0.3", HUB_SUGGEST_TICK="0.3", HUB_SUGGEST_FAKE=FAKE, HUB_SUGGEST_MORE_FAKE=tmp + "/more.txt",
           HUB_RAM_GATE="0", HUB_PROBE="0", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
os.makedirs(WORK)
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:   # memo-1210: 스스로 내는 적용 카드는 기본이 꺼짐(메모의 기준으로만 꺼냄). 여기서는 옛 카드 길도 살아 있는지 켜고 본다
    f.write('{"memo": {"offer": true}}')
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0

ANSWER = """찾아봤어요.
```json
{"items":[
 {"title":"음악 모임에 쓰는 생성형 AI 사례 <모음>","why":"글쓰기에 바로 쓸 만해요","url":"https://www.example.com/art-ai?utm_source=x","source":"예시 블로그","kind":"글","topic":"음악 모임"},
 {"title":"Claude Code 새 기능 정리 영상","why":"요즘 쓰시는 도구라서요","url":"https://youtu.be/abc123","source":"유튜브","kind":"영상","topic":"AI 도구"},
 {"title":"같은 글 다른 꼬리","why":"","url":"https://example.com/art-ai/","source":"예시","kind":"글","topic":"음악 모임"},
 {"title":"주소 없는 것","why":"","url":"javascript:alert(1)","kind":"글"},
 {"title":"SwiftUI 접근성 안내","why":"아이폰 앱을 다듬고 계셔서요","url":"https://developer.apple.com/a11y","source":"Apple","kind":"이상한종류","topic":"앱 만들기"}
]}
```"""


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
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


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def state():
    return call("/state")[1]


def idle():
    return wait_for(lambda: not call("/suggest")[1]["busy"], 20)


def talk_text(rid):
    return wait_for(lambda: next((x["text"] for x in state()["talk"] if x["id"] == rid and x["done"]), None))


sys.path.insert(0, HUB)
os.environ["HUB_DATA"], os.environ["HUB_WORK_DIR"] = tmp + "/data", WORK
import suggest  # noqa: E402

print("1. 주소 고르기와 답 읽기 (서버 없이)")
check("utm 꼬리·www·끝의 / 를 떼고 같은 주소로 본다", suggest.norm_url("https://www.example.com/art-ai/?utm_source=x") == suggest.norm_url("https://example.com/art-ai"))
check("youtu.be 는 youtube 주소로", suggest.norm_url("https://youtu.be/abc123") == "https://youtube.com/watch?v=abc123")
check("http(s) 가 아닌 주소는 버린다", suggest.norm_url("javascript:alert(1)") == "" and suggest.norm_url("file:///etc/passwd") == "")
items = suggest.parse(ANSWER)
check("글 사이에 낀 JSON 을 찾아 읽는다", len(items) == 5)
check("JSON 이 없으면 빈 목록", suggest.parse("못 찾았어요") == [] and suggest.parse("{깨진") == [])
got = suggest.clean(items, [], 5)
check("겹치는 주소와 잘못된 주소를 빼고 셋이 남는다", [g["title"].split()[0] for g in got] == ["음악", "Claude", "SwiftUI"])
check("모르는 종류는 '자료'로", got[2]["kind"] == "자료")
check("이미 내놓은 주소는 다시 내놓지 않는다", len(suggest.clean(items, [got[0]["key"]], 5)) == 2)
check("개수를 넘지 않는다", len(suggest.clean(items, [], 1)) == 1)

def _h():
    try:
        return call("/health")[0] == 200
    except Exception:
        return False


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
check("서버가 켜진다", wait_for(_h, 15))
try:
    print("2. 처음 모습")
    c, d, _ = call("/suggest")
    check("GET /suggest: 켜져 있고 07:30, 비어 있음", c == 200 and d["on"] and d["at"] == "07:30" and d["new"] == [] and d["kept"] == [] and d["next"])
    st = state()
    check("state.suggest 가 있다", st.get("suggest") == {"n": 0, "busy": False, "on": True})
    check("예약 목록에는 줄을 만들지 않는다", all(x["kind"] != "suggest" for x in st.get("schedule") or []))

    print("3. 관심사를 모를 때")
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write(ANSWER)
    c, d, _ = call("/suggest/run", {})
    check("POST /suggest/run 은 바로 답한다", c == 200 and d["ok"] and "찾기 시작" in d["say"])
    idle()
    last = call("/suggest")[1].get("last") or {}
    check("아는 것이 없으면 AI 를 부르지 않고 까닭을 남긴다", last.get("n") == 0 and "관심사를 몰라" in (last.get("fail") or ""))

    print("4. 기억과 최근 말을 보고 찾는다")
    call("/me", {"text": "나는 디자이너고 AI 도구에 관심이 많아"})
    c, d, _ = call("/capture", {"text": "제안 찾아 줘"})
    t = talk_text(d["talk"]["reply_id"])
    check("'제안 찾아 줘'는 AI 없이 바로 알아듣는다: " + (t or "")[:30], t and "찾기 시작" in t and d["parts"] == [])
    idle()
    d = call("/suggest")[1]
    check("새 제안 셋이 올라온다", len(d["new"]) == 3 and d["last"]["n"] == 3 and d["last"]["by"] == "시험")
    check("제안 모양: 제목·까닭·주소·출처·종류·주제", all(k in d["new"][0] for k in ("id", "title", "why", "url", "source", "kind", "topic", "day")))
    check("state.suggest.n 은 안 본 새 제안 수", state()["suggest"]["n"] == 3)
    pm = [m for m in state()["msgs"] if m["agent"] == "plop" and "새로 찾아 왔어요" in (m.get("text") or "")]
    check("플롭이 조용히 한 줄 알린다(카드, 보기 → /suggest/page)", len(pm) == 1 and pm[0].get("quiet") and (pm[0].get("card") or {}).get("open", {}).get("path") == "/suggest/page")
    p = os.path.join(tmp, "data", "hub.db")
    import sqlite3
    con = sqlite3.connect(p)
    ent = con.execute("SELECT text FROM entries WHERE text LIKE '%제안 찾아%'").fetchall()
    con.close()

    print("5. 손짓")
    a, b, c3 = d["new"]
    c, r, _ = call("/suggest/%d/open" % a["id"], {})
    check("열면 본 것으로", c == 200 and r["item"]["seen"] and state()["suggest"]["n"] == 2)
    c, r, _ = call("/suggest/%d/keep" % b["id"], {})
    d = call("/suggest")[1]
    check("보관하면 보관 칸으로 옮겨진다", r["item"]["status"] == "kept" and [x["id"] for x in d["kept"]] == [b["id"]] and b["id"] not in [x["id"] for x in d["new"]])
    c, r, _ = call("/suggest/%d/hide" % c3["id"], {})
    d = call("/suggest")[1]
    check("관심 없음은 목록에서 빠진다", r["item"]["status"] == "hidden" and c3["id"] not in [x["id"] for x in d["new"] + d["kept"]])
    info = suggest.interests(type("S", (), {"get": lambda self, k, dflt=None: json.loads(sqlite3.connect(p).execute("SELECT v FROM kv WHERE k=?", (k,)).fetchone()[0]) if sqlite3.connect(p).execute("SELECT v FROM kv WHERE k=?", (k,)).fetchone() else dflt,
                                            "q": lambda self, sql, args=(): [dict(zip([c[0] for c in cur.description], row)) for cur in [sqlite3.connect(p).execute(sql, args)] for row in cur.fetchall()]})())
    check("다음 찾기에 넘길 손짓: 보관한 주제는 더, 숨긴 주제는 덜", "AI 도구" in info["more"] and "앱 만들기" in info["less"] and info["liked"] and info["disliked"])
    check("기억과 최근 말이 관심사로 들어간다", any("디자이너" in x for x in info["me"]))
    c, r, _ = call("/suggest/%d/unkeep" % b["id"], {})
    check("보관을 풀면 새로 칸으로 돌아간다", r["item"]["status"] == "new" and b["id"] in [x["id"] for x in call("/suggest")[1]["new"]])
    with open(tmp + "/more.txt", "w", encoding="utf-8") as f:
        f.write("## 요약: **SwiftUI** 로 물방울 같은 셰이더를 쉽게 쓰게 해 주는 모음이에요.\n\n\n무엇인가: 셰이더 20여 개.\n* 하나\n이렇게 쓸 수 있어요:\n- 물방울 질감\n함께 볼 것:\n- 예시 - https://example.com/x\n적용 제안:\n- 플롭 물방울에 이 셰이더를 붙인 시안 만들기\n- **손글씨** 작업 화면에 견줘 보기\n1. 셋째 제안\n- 넷째는 버린다")
    c, r, _ = call("/suggest/%d/more" % a["id"], {})
    check("더 알아봐 줘는 바로 답하고 보관 칸에 '알아보는 중'으로 둔다", c == 200 and "알아보기 시작" in r["say"] and r["item"]["status"] == "kept" and r["item"]["more"]["state"] in ("busy", "done"))
    got = wait_for(lambda: next((x for x in call("/suggest")[1]["kept"] if x["id"] == a["id"] and (x.get("more") or {}).get("state") == "done"), None), 10)
    check("알아본 것이 그 제안에 붙는다", got and got["more"]["text"].startswith("요약: SwiftUI 로") and got["more"]["by"] == "시험")
    check("굵은 글씨·머리말·빈 줄 셋을 걷어 낸다", "**" not in got["more"]["text"] and "##" not in got["more"]["text"] and "\n\n\n" not in got["more"]["text"] and "\n- 하나" in got["more"]["text"])
    check("적용 제안은 따로 떼어 세 개까지", got["more"]["apply"] == ["플롭 물방울에 이 셰이더를 붙인 시안 만들기", "손글씨 작업 화면에 견줘 보기", "셋째 제안"] and "적용 제안" not in got["more"]["text"] and got["more"]["text"].endswith("https://example.com/x"))
    pm = [m for m in state()["msgs"] if m["agent"] == "plop" and "더 알아봤어요" in (m.get("text") or "")]
    check("다 되면 적용할 것과 함께 묻는다(카드 '이렇게 적용해 볼까요?', 적용하기·나중에)", len(pm) == 1 and pm[0].get("waiting") and pm[0].get("options") == ["적용하기", "나중에"]
          and (pm[0].get("card") or {}).get("title") == "이렇게 적용해 볼까요?" and "플롭 물방울에 이 셰이더" in (pm[0].get("card") or {}).get("note", "")
          and "알아본 것: SwiftUI 로" in (pm[0].get("card") or {}).get("note", ""))
    MORE_ASK = pm[0]["id"]
    got = next(x for x in call("/suggest")[1]["kept"] if x["id"] == a["id"])
    check("제안에 묻는 중이라고 적힌다", (got.get("offer") or {}).get("state") == "asked" and got["offer"]["line"].startswith("플롭 물방울"))
    c, h, _ = call("/suggest/page", raw=True)
    check("한 장짜리 화면에도 알아본 것이 보인다", 'id="s%d"' % a["id"] in h and "셰이더 20여 개" in h and "이렇게 적용해 볼까요" in h)
    check("GET /suggest 의 more_busy 는 끝나면 거짓", call("/suggest")[1]["more_busy"] is False)
    os.remove(tmp + "/more.txt")
    c, r, _ = call("/suggest/%d/more" % a["id"], {})
    got = wait_for(lambda: next((x for x in call("/suggest")[1]["kept"] if x["id"] == a["id"] and (x.get("more") or {}).get("state") == "failed"), None), 10)
    check("못 알아보면 까닭과 '다시 눌러 주세요'를 남긴다", got and "다시 눌러" in got["more"]["fail"])
    c, r, _ = call("/suggest/9999/keep", {})
    check("없는 제안은 404", c == 404)

    check("적용 제안 칸이 없으면 빈 목록", suggest.split_apply("요약: 하나") == ("요약: 하나", []))
    check("적용 제안 뒤에 다른 칸이 오면 그 칸은 글에 남긴다", suggest.split_apply("요약: a\n적용 제안:\n- 해 보기\n함께 볼 것:\n- b") == ("요약: a\n함께 볼 것:\n- b", ["해 보기"]))

    print("6. 같은 답이면 다시 올리지 않는다")
    call("/suggest/run", {})
    idle()
    d = call("/suggest")[1]
    check("새로 찾은 것이 없다고 남긴다", d["last"]["n"] == 0 and "새로 찾은 것이 없어요" in d["last"]["fail"] and len(d["new"]) == 1)

    print("7. 한 장짜리 화면과 설정")
    c, h, hd = call("/suggest/page", raw=True)
    check("GET /suggest/page: 제목을 escape 하고 스크립트를 막는다", c == 200 and "&lt;모음&gt;" in h and "<script" not in h and "default-src 'none'" in hd.get("Content-Security-Policy", ""))
    c, d, _ = call("/suggest/settings", {"at": "08:15", "n": 3})
    check("때와 개수를 바꾼다", c == 200 and d["at"] == "08:15" and d["n_pick"] == 3)
    c, d, _ = call("/suggest/settings", {"at": "25:00"})
    check("이상한 때는 400", c == 400)
    c, d, _ = call("/capture", {"text": "제안 꺼 줘"})
    t = talk_text(d["talk"]["reply_id"])
    check("말로 끈다", "멈출게요" in t and call("/suggest")[1]["on"] is False and state()["suggest"]["on"] is False)
    c, d, _ = call("/capture", {"text": "제안 아침 7시로 바꿔 줘"})
    t = talk_text(d["talk"]["reply_id"])
    s = call("/suggest")[1]
    check("말로 때를 바꾸면 다시 켜진다: " + t, s["at"] == "07:00" and s["on"] is True)
    c, d, _ = call("/capture", {"text": "제안 보여 줘"})
    t = talk_text(d["talk"]["reply_id"])
    check("말로 목록을 본다", "새로 찾아 온 것이에요" in t)

    print("8. 정한 때가 되면 혼자 찾는다")
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write('{"items":[{"title":"새 소식 하나","why":"","url":"https://news.example.org/1","kind":"소식","topic":"AI 도구"}]}')
    con = sqlite3.connect(p)
    con.execute("UPDATE kv SET v=? WHERE k='suggest_next'", (json.dumps(time.time() - 5),))
    con.commit()
    con.close()
    check("때가 지나면 찾아서 올린다", wait_for(lambda: any(x["title"] == "새 소식 하나" for x in call("/suggest")[1]["new"]), 10))
    nxt = call("/suggest")[1]["next"]
    check("다음 때를 내일로 적는다", nxt and nxt > time.time() + 3600)
    con = sqlite3.connect(p)
    con.execute("UPDATE kv SET v=? WHERE k='suggest_next'", (json.dumps(time.time() - 4 * 3600),))
    con.commit()
    con.close()
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write('{"items":[{"title":"늦은 것","url":"https://late.example.org/1","kind":"소식"}]}')
    time.sleep(1.5)
    idle()
    check("3시간 넘게 놓친 때는 건너뛴다", not any(x["title"] == "늦은 것" for x in call("/suggest")[1]["new"]) and call("/suggest")[1]["next"] > time.time())

    print("9. 적용할까요? 묻고, 답에 따라 맡기기")
    c, r, _ = call("/msg/%d/reply" % MORE_ASK, {"option": 1})
    got = wait_for(lambda: (next(x for x in call("/suggest")[1]["kept"] if x["id"] == a["id"]).get("offer") or {}).get("state") == "later", 5)
    check("'나중에'를 누르면 미루고 일은 만들지 않는다", got and not next(x for x in call("/suggest")[1]["kept"] if x["id"] == a["id"]).get("applied"))
    check("'나중에' 답은 부탁으로 새지 않는다", wait_for(lambda: any("찾아 온 것에 그대로" in (m.get("text") or "") for m in state()["msgs"]), 5)
          and not sqlite3.connect(p).execute("SELECT 1 FROM entries WHERE text LIKE '나중에%'").fetchall())
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write('{"items":[{"title":"퀴즈 만드는 AI","why":"모임에","url":"https://quiz.example.org/a","kind":"도구","topic":"음악 모임","apply":"다음 주 음악 모자격증 퀴즈 초안 5문항 만들어 보기"},'
                '{"title":"없음 적힌 것","url":"https://none.example.org/b","kind":"글","apply":"없음"},'
                '{"title":"둘째 적용","url":"https://two.example.org/c","kind":"글","apply":"이 글의 방법으로 모임 계획표 고쳐 보기"}]}')
    call("/suggest/run", {})
    idle()
    d = call("/suggest")[1]
    q = next(x for x in d["new"] if x["title"] == "퀴즈 만드는 AI")
    check("찾을 때 바로 해 볼 일 한 줄(apply)을 같이 받는다", q.get("apply") == "다음 주 음악 모자격증 퀴즈 초안 5문항 만들어 보기"
          and not next(x for x in d["new"] if x["title"] == "없음 적힌 것").get("apply"))
    asks = [m for m in state()["msgs"] if m["agent"] == "plop" and m.get("waiting") and (m.get("card") or {}).get("title") == "이렇게 적용해 볼까요?"]
    check("하루 하나만 묻는다(첫째 것)", len(asks) == 1 and "퀴즈 초안" in asks[0]["text"] and (q.get("offer") or {}).get("state") == "asked")
    ASK = asks[0]["id"]
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write('{"items":[{"title":"셋째 도구","url":"https://three.example.org/d","kind":"도구","apply":"이 도구로 학급 안내문 시안 만들어 보기"}]}')
    call("/suggest/run", {})
    idle()
    check("기다리는 카드가 있으면 더 묻지 않는다", len([m for m in state()["msgs"] if m["agent"] == "plop" and m.get("waiting") and (m.get("card") or {}).get("title") == "이렇게 적용해 볼까요?"]) == 1)
    n_jobs = sqlite3.connect(p).execute("SELECT COUNT(*) FROM jobs").fetchone()[0]
    c, r, _ = call("/msg/%d/reply" % ASK, {"option": 0})
    got = wait_for(lambda: (next((x for x in call("/suggest")[1]["kept"] if x["id"] == q["id"]), {}).get("applied") or {}).get("jobs"), 8)
    check("'적용하기'를 누르면 그 줄을 일로 맡기고 보관 칸에 남긴다", got and len(got) == 1)
    row = sqlite3.connect(p).execute("SELECT raw FROM jobs WHERE id=?", (got[0],)).fetchone()
    check("맡긴 일에는 자료 주소가 함께 간다", row and "퀴즈 초안 5문항" in row[0] and "https://quiz.example.org/a" in row[0])
    check("'적용하기' 답 자체는 새 부탁이 되지 않는다(일은 하나만)", sqlite3.connect(p).execute("SELECT COUNT(*) FROM jobs").fetchone()[0] == n_jobs + 1)
    check("맡겼다고 조용히 답한다", wait_for(lambda: any("맡겼어요" in (m.get("text") or "") and m.get("level") == 5 for m in state()["msgs"]), 5))
    it = next(x for x in call("/suggest")[1]["kept"] if x["id"] == q["id"])
    check("제안에 맡긴 일과 진행이 보인다", it["offer"]["state"] == "applied" and it["applied"]["state"] in ("running", "done") and it["applied"]["line"].startswith("다음 주"))
    check("맡긴 일이 끝나면 '끝남'", wait_for(lambda: (next(x for x in call("/suggest")[1]["kept"] if x["id"] == q["id"])["applied"]["state"] == "done"), 30))
    c, h, _ = call("/suggest/page", raw=True)
    check("한 장짜리 화면에 '맡김 · 끝남'", "맡김 · 끝남" in h)

    print("10. 화면에서 바로 적용하기")
    two = next(x for x in call("/suggest")[1]["new"] if x["title"] == "둘째 적용")
    c, r, _ = call("/suggest/settings", {"ask_max": 3})
    check("하루 묻는 수를 바꾼다", c == 200 and r["ask_max"] == 3)
    c, r, _ = call("/suggest/settings", {"ask_max": "많이"})
    check("이상한 수는 400", c == 400)
    c, r, _ = call("/suggest/%d/apply" % two["id"], {"line": "모임 계획표를 이 방법으로 고친 시안 만들기"})
    check("POST /suggest/:id/apply 는 고친 줄로 맡긴다", c == 200 and r["item"]["applied"]["line"].startswith("모임 계획표") and "맡겼어요" in r["say"] and r["item"]["status"] == "kept")
    c, r, _ = call("/suggest/%d/apply" % two["id"], {"line": " "})
    check("빈 줄이면 원래 적용 줄로", c == 200 and r["item"]["applied"]["line"] == "이 글의 방법으로 모임 계획표 고쳐 보기")
    c, r, _ = call("/suggest/9999/apply", {})
    check("없는 제안은 404", c == 404)
    c, r, _ = call("/suggest/%d/apply" % two["id"], {"line": "", "note": "3팀 모임에 맞춰서"})
    row = sqlite3.connect(p).execute("SELECT raw FROM jobs ORDER BY id DESC LIMIT 1").fetchone()
    check("의견을 덧붙여 적용하면 일 지시에 함께 들어간다", c == 200 and r["item"]["applied"].get("note") == "3팀 모임에 맞춰서" and "3팀 모임에 맞춰서" in row[0] and "모임 계획표" in row[0])
    def ask_of(title):
        return next((m for m in state()["msgs"] if m["agent"] == "plop" and (m.get("card") or {}).get("sub") == title and (m.get("card") or {}).get("title") == "이렇게 적용해 볼까요?"), None)
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write('{"items":[{"title":"넷째 도구","url":"https://four.example.org/e","kind":"도구","apply":"이 도구로 모임 안내 슬라이드 시안 만들어 보기"}]}')
    call("/suggest/run", {})
    idle()
    m4 = wait_for(lambda: ask_of("넷째 도구"), 5)
    four = next(x for x in call("/suggest")[1]["new"] if x["title"] == "넷째 도구")
    n_jobs = sqlite3.connect(p).execute("SELECT COUNT(*) FROM jobs").fetchone()[0]
    c, r, _ = call("/suggest/%d/apply" % four["id"], {})
    check("화면에서 적용하면 확인 칸의 같은 카드도 내려간다(일은 하나)", m4 and m4.get("waiting") and c == 200 and not ask_of("넷째 도구").get("waiting")
          and wait_for(lambda: sqlite3.connect(p).execute("SELECT COUNT(*) FROM jobs").fetchone()[0] == n_jobs + 1, 5) and (time.sleep(1.5) or sqlite3.connect(p).execute("SELECT COUNT(*) FROM jobs").fetchone()[0] == n_jobs + 1))
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write('{"items":[{"title":"다섯째 글","url":"https://five.example.org/f","kind":"글","topic":"잡담","apply":"이 글을 바탕으로 학급 소식지 초안 쓰기"}]}')
    call("/suggest/run", {})
    idle()
    m5 = wait_for(lambda: ask_of("다섯째 글"), 5)
    five = next(x for x in call("/suggest")[1]["new"] if x["title"] == "다섯째 글")
    call("/suggest/%d/hide" % five["id"], {})
    check("관심 없음을 누르면 묻던 카드도 내려간다", m5 and wait_for(lambda: not ask_of("다섯째 글").get("waiting"), 5)
          and (time.sleep(1.5) or sqlite3.connect(p).execute("SELECT COUNT(*) FROM jobs").fetchone()[0] == n_jobs + 1))
    with open(FAKE, "w", encoding="utf-8") as f:
        f.write('{"items":[{"title":"여섯째","url":"https://six.example.org/g","kind":"글","apply":"이 방법으로 주간 계획 정리해 보기"}]}')
    call("/suggest/run", {})
    idle()
    check("하루 묻는 수(3)를 넘으면 더 묻지 않는다", wait_for(lambda: any(x["title"] == "여섯째" for x in call("/suggest")[1]["new"]), 5) and ask_of("여섯째") is None)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
check("한 사이트에서 둘까지만", [g["title"] for g in suggest.clean([{"title": "깃%d" % i, "url": "https://github.com/x/%d" % i} for i in range(4)] + [{"title": "영상", "url": "https://youtu.be/q"}], [], 5)] == ["깃0", "깃1", "영상"])
print("모두 %d개 통과" % ok_n)
