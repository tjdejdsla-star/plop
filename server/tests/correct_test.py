#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""1.16.12 바로잡는 말·붙은 사진 시험. 가짜 Claude(tests/fake_dispatch.py) 로 돈다. python3 tests/correct_test.py
- 앞 일을 잘못 알아들었다고 바로잡아 프로젝트가 달라지면: 앞 일은 멈추고 새 일이 이어받는다. 새 일 원문에 앞서 맡긴 말과 붙은 것,
  두 일은 한 줄에, 그 줄은 바로잡은 프로젝트로, 옮긴 예시가 남는다.
- 같은 프로젝트 안에서 내용을 바꾸는 말은 예전처럼 앞 일을 고쳐 진행한다.
- 앞 일 목록에 프로젝트 이름이 보인다. 세로로 긴 사진은 화면 캡처로 알린다."""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubcorr-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0", FAKE_SLOW="1")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 2, "sian": {"auto": False},
               "dispatch": {"sweep_sec": 2, "oneoff": "keep"}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\ntee -a "%s/args.log" | "%s" "%s/fake_dispatch.py" "$@"\n' % (tmp, sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False, default=str)[:2000])
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def q(sql, args=()):
    c = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(sql, args).fetchall()]
    except sqlite3.OperationalError:
        return []
    finally:
        c.close()


def job(jid):
    r = q("SELECT * FROM jobs WHERE id=?", (jid,))
    return r[0] if r else {}


def task(text):
    c, d = call("/capture", {"text": text, "mode": "task"})
    assert c == 200 and d.get("parts"), d
    return d["parts"][0]["id"]


def thread_of(jid):
    r = q("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", (jid,))
    return r[0]["thread"] if r else None


# ---- 화면 캡처 알아보기 (서버 없이)
os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK)
sys.path.insert(0, HUB)
import worker as W
shot, photo = tmp + "/shot.png", tmp + "/photo.jpg"
with open(shot, "wb") as f:
    f.write(b"\x89PNG\r\n\x1a\n" + b"\x00\x00\x00\x0dIHDR" + (1206).to_bytes(4, "big") + (2622).to_bytes(4, "big") + b"\x08\x06\x00\x00\x00")
with open(photo, "wb") as f:   # 4032x3024 사진기 사진 (APP0 다음 SOF0)
    f.write(b"\xff\xd8" + b"\xff\xe0\x00\x10JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00" + b"\xff\xc0\x00\x11\x08" + (3024).to_bytes(2, "big") + (4032).to_bytes(2, "big") + b"\x03" + b"\x00" * 9)
check("세로로 긴 PNG 는 화면 캡처", W.Worker._is_screenshot(shot))
check("4:3 JPEG 사진은 화면 캡처 아님", not W.Worker._is_screenshot(photo))
h = W.Worker._att_hint("고쳐줘" + W.ATT_MARK + "- 사진: %s\n- 사진: %s\n" % (shot, photo))
check("붙은 것 알림에 화면 캡처가 몇 개인지", "사진 2개" in h and "그중 1개는 화면 캡처" in h, h)
check("화면 캡처만 붙었으면 그냥 (화면 캡처)", "(화면 캡처)" in W.Worker._att_hint("이거" + W.ATT_MARK + "- 사진: %s\n" % shot))

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    call("/worker", {"action": "pause"})
    # ---- 1) 바로잡는 말: 다른 프로젝트로
    a = task("주제=전시 목적=회원작품전시사이트 점 표기를 더 보기 좋게 바꿔줘")
    check("앞 일이 줄에 선다", wait_for(lambda: job(a).get("status") == "queued"), job(a))
    ta = thread_of(a)
    check("앞 일은 전시 프로젝트 줄에", ta and q("SELECT project FROM threads WHERE id=?", (ta,))[0]["project"] == "전시")
    # 사진이 붙은 앞 일이었던 것처럼: 앞 일의 글에 첨부를 붙여 둔다(바로잡은 새 일이 그 사진을 받는지)
    ea = job(a)["entry_id"]
    c = sqlite3.connect(tmp + "/data/hub.db")
    c.execute("UPDATE entries SET text=text||? WHERE id=?", (W.ATT_MARK + "- 사진: %s\n" % shot, ea))
    c.commit()
    c.close()
    b = task("앞일=%d 주제=앱 줄=%d 바로잡음 전시가 아니라 앱 수정이야" % (a, ta))
    jb = wait_for(lambda: (lambda j: j if j.get("status") == "queued" and "바로잡" in str(j.get("raw")) else None)(job(b)))
    check("바로잡은 새 일은 남아서 줄에 선다", jb, job(b))
    log = open(tmp + "/args.log", encoding="utf-8").read()
    check("앞 일 목록에 그 일의 프로젝트가 보인다", "#%d [기다림 · 전시]" % a in log)
    ja = job(a)
    check("앞 일은 멈추고 새 일이 이어 한다고 적힘", ja["status"] == "canceled" and "#%d" % b in (ja.get("error") or ""), ja)
    check("새 일의 원문에 앞서 맡긴 말과 사진이 함께", "점 표기를 더 보기 좋게" in jb["raw"] and shot in jb["raw"] and jb["raw"].startswith("앞일="), jb["raw"])
    tb = thread_of(b)
    check("두 일은 한 줄에", tb and thread_of(a) == tb)
    t = q("SELECT * FROM threads WHERE id=?", (tb,))[0]
    check("그 줄은 바로잡은 프로젝트로, 제목은 새 일로", t["project"] == "앱" and t["title"] == jb["title"][:40] and t["state"] == "open", t)
    check("일의 topic 도 함께 옮겨짐", job(a)["topic"] == "앱" and job(b)["topic"] == "앱")
    check("빈 줄은 남기지 않음", not q("SELECT t.id FROM threads t WHERE t.state='open' AND NOT EXISTS (SELECT 1 FROM thread_items i WHERE i.thread=t.id)"))
    mv = json.loads((q("SELECT v FROM kv WHERE k='dispatch_moves'") or [{"v": "[]"}])[0]["v"])
    check("바로잡은 것은 이 사람의 기준 예시로 남음", mv and mv[-1]["from"] == "전시" and mv[-1]["to"] == "앱" and mv[-1].get("by") == "correct", mv)
    talk = q("SELECT text FROM talk ORDER BY id DESC LIMIT 3")
    check("대화 기록에 한 줄", any("바로잡는 말로 알아들었어요" in r["text"] for r in talk), talk)
    c, d = call("/threads/%d" % tb)
    check("줄 화면에서 일이 하나로 보임(멈춘 앞 일은 빠짐)", c == 200 and [i["id"] for i in d["items"] if i["kind"] == "job"] == [b], d)

    # ---- 2) 같은 프로젝트 안에서 내용만 바꾸는 말은 예전처럼
    c1 = task("주제=전시 안내문 초안 쓰기")
    check("두 번째 앞 일도 줄에", wait_for(lambda: job(c1).get("status") == "queued"))
    d1 = task("앞일=%d 주제=전시 날짜를 12일로 바꿔줘" % c1)
    jd = wait_for(lambda: (lambda j: j if j.get("status") == "canceled" else None)(job(d1)))
    check("내용만 바꾸는 말은 앞 일에 반영", jd and "앞 일 #%d" % c1 in (jd.get("error") or ""), job(d1))
    check("앞 일은 그대로 기다리며 바뀐 점이 붙음", job(c1)["status"] == "queued" and "날짜를 12일로" in job(c1)["body"], job(c1))

    # ---- 2-2) 다른 프로젝트 이름을 댔어도 바로잡는 말이 아니면(앞 일에 더하는 말) 앞 일을 멈추지 않는다
    g1 = task("앞일=%d 주제=앱 그 안내문 앱 공지에도 올려줘" % c1)
    jg = wait_for(lambda: (lambda j: j if j.get("status") in ("canceled", "queued") and j.get("topic") else None)(job(g1)))
    check("더하는 말은 앞 일을 멈추지 않음", job(c1)["status"] == "queued" and "바로잡" not in str((jg or {}).get("raw")), [job(c1), jg])

    # ---- 3) 다른 프로젝트로 본 일은 남의 줄에 잇지 않는다
    e1 = task("주제=앱 줄=%d 설정 화면 글씨 키우기" % tb)
    check("앱 줄에 이어짐", wait_for(lambda: thread_of(e1) == tb))
    tc = thread_of(c1)
    f1 = task("주제=앱 줄=%d 알림 소리 바꾸기" % tc)
    check("전시 줄을 골랐어도 앱 일이면 앱 쪽 새 줄", wait_for(lambda: thread_of(f1)) and thread_of(f1) != tc
          and q("SELECT project FROM threads WHERE id=?", (thread_of(f1),))[0]["project"] == "앱")

    # ---- 4) 사진이 붙은 글은 나누기 AI 가 사진을 직접 보게(읽기 도구와 사진 경로)
    import base64
    c, d = call("/capture", {"text": "주제=앱 이 표시 좀 바꿔줘", "mode": "task",
                             "files": [{"type": "image/png", "data": base64.b64encode(open(shot, "rb").read()).decode()}]})
    check("사진 붙은 글 받음", c == 200 and d.get("parts"), d)
    h1 = d["parts"][0]["id"]
    check("사진 붙은 글도 나누기가 끝남", wait_for(lambda: job(h1).get("status") == "queued" and job(h1).get("topic") == "앱"), job(h1))
    tl = open(WORK + "/plan-tools.log", encoding="utf-8").read() if os.path.exists(WORK + "/plan-tools.log") else ""
    check("나누기 AI 가 읽기 도구와 사진 경로를 받음", "Read" in tl and "사진" in tl, tl)
    ent = q("SELECT text FROM entries ORDER BY id DESC LIMIT 1")[0]["text"]
    check("붙은 것 알림에 화면 캡처, 그 아래 사진 경로", "이 표시 좀 바꿔줘\n\n[붙은 것] 사진 1개 (화면 캡처)\n[사진]\n- " in open(tmp + "/args.log", encoding="utf-8").read() and "[첨부]" in ent)

    def talk_thread(text):
        r = q("SELECT i.thread FROM talk t JOIN thread_items i ON i.kind='talk' AND i.ref=t.id WHERE t.role='me' AND t.text LIKE ?", (text + "%",))
        return r[0]["thread"] if r else None
    check("일로 넘긴 말(앞 말·바로잡은 말)도 AI 에게 묻지 않고 그 일의 줄에", wait_for(lambda: talk_thread("주제=전시 목적=") == tb and talk_thread("앞일=%d 주제=앱" % a) == tb, 20),
          [talk_thread("주제=전시 목적="), talk_thread("앞일=%d 주제=앱" % a), tb])

    call("/worker", {"action": "resume"})
    check("바로잡은 새 일이 끝까지", wait_for(lambda: job(b).get("status") == "done", 60), job(b))
finally:
    srv.terminate()
    srv.wait(5)
print("\n%d개 통과" % ok_n)
