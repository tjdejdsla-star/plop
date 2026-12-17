#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-526 메모에 사진·파일 붙이기: 진짜 서버를 임시 폴더에 띄워 담기(글+사진+문서) → 다시 열기 → 덧붙이기 → 서버를 다시 켜도 남는지 본다.
  HUB_RAM_GATE=0 python3 tests/memo_files_test.py"""
import base64, json, os, sqlite3, subprocess, sys, tempfile, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="memofiles-"))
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
with open(FAKE, "w", encoding="utf-8") as f:
    json.dump({"title": "참고 사진", "gist": "붙인 사진을 봤어요.", "line": "나중에 꺼내 쓸 참고 사진이에요.", "project": None, "thread": None,
               "where": "아직 없어요", "cost": "", "block": "", "step": "", "small": True, "safe": True, "needs": [], "fit": 20,
               "topic": "사진", "same": [], "date": None, "read": "all", "ask": "", "why": ""}, f, ensure_ascii=False)
PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")
DOC = "식물 카드 뒷면 날짜 시안 메모\n물 준 날을 손글씨로.".encode("utf-8")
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


def raw(path):
    try:
        with urllib.request.urlopen(BASE + path, timeout=30) as r:
            return r.status, r.headers.get("Content-Type"), r.read()
    except urllib.error.HTTPError as e:
        return e.code, None, b""


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        try:
            v = fn()
        except Exception:
            v = None
        if v:
            return v
        time.sleep(0.2)
    return None


def start():
    p = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    p.stdout.readline()
    wait_for(lambda: call("/state")[0] == 200, 20)
    return p


def stop(p):
    p.terminate()
    try:
        p.wait(5)
    except Exception:
        p.kill()


srv = start()
try:
    print("1. 메모 입력창에서 글과 사진·문서를 함께 담는다")
    c, d = call("/memos", {"text": "카드 뒷면 참고", "files": [
        {"type": "image/png", "data": base64.b64encode(PNG).decode()},
        {"type": "text/plain", "name": "뒷면-시안.txt", "data": base64.b64encode(DOC).decode()}]})
    check("담김(200), 붙인 것 둘", c == 200 and len(d["item"].get("files") or []) == 2, d)
    mid = d["item"]["id"]
    f0, f1 = d["item"]["files"]
    check("사진은 image 로 열고 문서는 이름을 그대로", f0["kind"] == "사진" and f0["view"] == "image" and f1["kind"] == "문서" and f1["name"] == "뒷면-시안.txt"
          and f1["view"] == "text" and f0["url"] == "/memos/%d/files/0" % mid, d["item"]["files"])
    check("기록에 '사진 1장 · 파일 1개 붙였어요.'", any("사진 1장" in x["text"] and "파일 1개" in x["text"] for x in d["item"]["log"]), d["item"]["log"])
    s, ct, body = raw(f0["url"])
    check("사진을 다시 열면 같은 바이트", s == 200 and body == PNG and ct == "image/png", (s, ct, len(body)))
    s, ct, body = raw(f1["url"])
    check("문서도 다시 열림", s == 200 and body == DOC, (s, ct))
    saved = os.path.join(tmp, "Work", "_AI작업실", "첨부")
    check("대화창과 같은 첨부 폴더에 저장", os.path.isdir(saved) and sum(len(fs) for _, _, fs in os.walk(saved)) >= 2, saved)

    print("2. 글 없이 사진만 붙여도 메모 하나")
    c, d2 = call("/memos", {"text": "", "files": [{"type": "image/png", "data": base64.b64encode(PNG).decode()}]})
    check("사진만 담김, 제목은 '사진 1장'", c == 200 and d2["item"]["title"] == "사진 1장" and len(d2["item"]["files"]) == 1, d2)
    check("글도 사진도 없으면 400", call("/memos", {"text": ""})[0] == 400)
    check("받지 않는 형식은 415", call("/memos", {"text": "x 파일", "files": [{"type": "application/x-msdownload", "name": "a.exe", "data": "AAAA"}]})[0] == 415)

    print("3. 메모 하나에서 생각 덧붙이기에도 사진을 붙인다")
    c, r = call("/memos/%d/note" % mid, {"text": "", "files": [{"type": "image/png", "data": base64.b64encode(PNG).decode()}]})
    check("사진만 덧붙임 → 셋", c == 200 and len(r["item"]["files"]) == 3, r)
    c, r = call("/memos/%d/note" % mid, {"text": "봄 카드부터", "files": [{"type": "image/png", "data": base64.b64encode(PNG).decode()}]})
    check("글과 사진 함께 → 넷, 글은 기록에", c == 200 and len(r["item"]["files"]) == 4 and any(x["text"].startswith("덧붙이셨어요") for x in r["item"]["log"]), r)
    check("없는 메모에 덧붙이면 404", call("/memos/9999/note", {"text": "x", "files": []})[0] == 404)
    check("없는 번호의 파일은 404", raw("/memos/%d/files/9" % mid)[0] == 404)

    print("4. 첨부 폴더 밖의 자리는 내주지 않는다")
    db = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    db.execute("UPDATE memos SET files=? WHERE id=?", (json.dumps([{"kind": "문서", "path": tmp + "/data/config.json"}]), d2["item"]["id"]))
    db.commit()
    check("표에 밖의 자리가 적혀 있어도 404", raw("/memos/%d/files/0" % d2["item"]["id"])[0] == 404)
    db.close()

    print("5. AI 가 읽을 때 붙인 것을 안다")
    sys.path.insert(0, HUB)
    import memo
    m = sqlite3.connect(tmp + "/data/hub.db")
    m.row_factory = sqlite3.Row
    r0 = dict(m.execute("SELECT * FROM memos WHERE id=?", (mid,)).fetchone())
    m.close()
    check("붙인 것 목록이 생각하기 안내에 들어갈 꼴", len(memo._files(r0)) == 4 and memo.files_label(memo._files(r0)[:2]) == "사진 1장 · 파일 1개")
finally:
    stop(srv)

print("6. 서버를 다시 켜도(앱을 다시 열어도) 붙인 것이 남는다")
srv = start()
try:
    c, d = call("/memos/%d" % mid)
    check("다시 켠 뒤에도 넷", c == 200 and len(d["item"]["files"]) == 4, d)
    check("목록에도 붙은 것", next(x for x in call("/memos?state=all")[1]["items"] if x["id"] == mid)["files"][0]["url"] == "/memos/%d/files/0" % mid)
    check("다시 열림", raw("/memos/%d/files/0" % mid)[2] == PNG)
finally:
    stop(srv)
print("\n모두 통과 %d" % ok_n)
