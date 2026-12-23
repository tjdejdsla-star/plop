#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-341 시험: 고친 앱의 전후 실제 화면을 끝난 일에 붙인다 (진짜 서버를 임시 폴더로 켜서 본다).
python3 tests/shots_test.py"""
import json, os, sys, tempfile, threading, time, unicodedata, urllib.error, urllib.request
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop341-"))
WORK = tmp + "/Work"
os.makedirs(WORK + "/_AI작업실/drafts")
os.makedirs(tmp + "/data")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=WORK, PLOP_RAM_GATE="0", PYTHONDONTWRITEBYTECODE="1")
open(tmp + "/data/config.json", "w").write("{}")
sys.path.insert(0, os.path.dirname(HERE))
import server, store as store_mod, worker as worker_mod  # noqa: E402
from http.server import ThreadingHTTPServer  # noqa: E402

bad = 0
def check(name, ok):
    global bad
    print(("통과 " if ok else "실패 ") + name)
    bad += 0 if ok else 1

H, ST = server.H, store_mod.Store(tmp + "/data/plop.db")
server.STORE, server.WORKER = ST, worker_mod.Worker(ST, "http://127.0.0.1:9")
D = WORK + "/_AI작업실/drafts/"

def bmp(path, w, h):   # 표준 라이브러리로 만드는 한 색 PNG
    import struct, zlib
    raw = b"".join(b"\0" + b"\xff\x80\x40" * w for _ in range(h))
    def ch(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + ch(b"IDAT", zlib.compress(raw)) + ch(b"IEND", b""))

def job(**kw):
    return ST.add_job(None, "r", kw.get("title", "일"), "작업실", [], status="running", parent=kw.get("parent"))

a, b, proj = job(title="화면 고침"), job(title="글만"), job(title="프로젝트")
kid = job(title="미션", parent=proj)
for j, side, name, w, h in ((a, "전", "홈", 43, 93), (a, "후", "홈", 43, 93), (a, "후", "새 창", 43, 93), (a, "전", "짝 없음", 43, 93),
                            (kid, "전", "맥", 120, 80), (kid, "후", "맥", 120, 80)):
    bmp(D + unicodedata.normalize("NFD" if name == "맥" else "NFC", "플롭-%d-%s-%s.png" % (j, side, name)), w, h)
for n, f in enumerate(("전-홈", "후-홈", "후-새 창")):   # 찍은 차례
    os.utime(D + "플롭-%d-%s.png" % (a, f), (1000 + n, 1000 + n))
open(D + "플롭-%d-전-아님.txt" % a, "w").write("x")
open(D + "플롭-%d-보고.md" % a, "w").write("# 보고\n")
ST.finish_job(a, "고침", "_AI작업실/drafts/플롭-%d-보고.md" % a, "끝")
ST.finish_job(b, "글", None, "끝")
ST.finish_job(proj, "프로젝트", None, "끝")

done = {d["id"]: d for d in server.full_state()["done"]}
s = done[a].get("shots") or []
check("짝을 짓고(홈), 전이 없으면 새 화면(새 창), 후가 없는 것은 뺀다", [(x["name"], bool(x["before"])) for x in s] == [("홈", True), ("새 창", False)])
check("explain 자리에 전후 한 장, thumb 도 생긴다", done[a]["explain"] == "/done/%d/shots" % a and done[a]["thumb"] == "/done/%d/thumb" % a)
check("글 결과 이름에서 .md 를 뗀다", done[a]["file"]["name"] == "플롭-%d-보고" % a)
check("화면을 고치지 않은 일에는 없다", "shots" not in done[b] and "explain" not in done[b])
check("프로젝트에는 미션이 찍은 것이 붙는다(이름이 풀어 적혀 있어도)", [x["name"] for x in done[proj].get("shots") or []] == ["맥"])
open(D + "플롭-%d-보고-설명.svg" % a, "w").write("<svg/>")
server._LOOKED.clear()   # 없던 파일은 2초 뒤 다시 본다. 시험에서는 바로
check("설명 그림이 따로 있으면 diagram 으로", {d["id"]: d for d in server.full_state()["done"]}[a].get("diagram") == "/done/%d/explain" % a)

srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
def get(p):
    try:
        with urllib.request.urlopen("http://127.0.0.1:%d%s" % (srv.server_port, p), timeout=30) as r:
            return r.status, r.headers.get("Content-Type"), r.read()
    except urllib.error.HTTPError as e:
        return e.code, "", b""
c, t, body = get(s[0]["after"])
check("후 사진이 온다", c == 200 and t == "image/png" and body[:4] == b"\x89PNG")
check("전 사진이 온다", get(s[0]["before"])[0] == 200)
check("없는 쪽은 404", get("/done/%d/shot/1b" % a)[0] == 404 and get("/done/%d/shot/7a" % a)[0] == 404 and get("/done/%d/shots" % b)[0] == 404)
check("일 하나를 물어도 온다", len(json.loads(get("/jobs/%d" % a)[2])["job"].get("shots") or []) == 2)
c, t, body = get("/done/%d/shots" % a)
check("전후 한 장에 세 사진과 이름", c == 200 and t == "image/svg+xml" and body.count(b"<image ") == 3 and "새로 생긴 화면".encode() in body and "홈".encode() in body)
check("가로 화면도 한 장으로", get("/done/%d/shots" % proj)[2].count(b"<image ") == 2)
c, t, body = get("/done/%d/thumb" % a)
check("작은 그림은 고친 뒤 화면", c == 200 and t == "image/jpeg")
srv.shutdown()

W = worker_mod
E = W.edits_ui
check("화면 코드를 고치면 안다", E("Edit", {"file_path": "/x/App/Home.swift"}) and E("MultiEdit", {"file_path": "/x/web/index.html"}) and E("replace", {"path": "/x/a.tsx"}))
check("결과물·시험·서버 코드·새로 쓰기·읽기는 세지 않는다", not (E("Edit", {"file_path": "/x/drafts/a.html"}) or E("Edit", {"file_path": "/x/tests/a.html"})
      or E("Edit", {"file_path": "/x/server.py"}) or E("Write", {"file_path": "/x/a.html"}) or E("Read", {"file_path": "/x/a.swift"}) or E("Edit", None)))
w, j = server.WORKER, ST.job(a)
now = time.time()
check("화면을 고쳤고 사진이 있으면 묻지 않는다", w._shot_missing(a, j, True, 1001) is False)
check("앞 차례에 찍은 옛 사진은 치지 않는다", w._shot_missing(a, j, True, now + 60) is True)
check("화면을 고쳤는데 사진이 없으면 찍게 한다", w._shot_missing(b, ST.job(b), True, now) is True)
check("화면을 고치지 않았으면 묻지 않는다", w._shot_missing(b, ST.job(b), False, now) is False)
g = W.read_prompt("work.md")
check("지시문에 앱 화면 전후가 있고 빈칸이 남지 않는다", ("앱 화면 전후" in g or "화면 찍기(전후 사진·영상" in g) and  # capture-1210
      "tools/appshot.mjs" in g and "{here}" not in g and "{drafts}" not in g)

# ---- 가짜 AI 로 끝까지: 화면을 고치고 사진 없이 끝내면 같은 대화에서 한 번만 더 찍게 하고, 끝맺는 말은 앞서 받은 것을 쓴다
fake = tmp + "/fake.py"
open(fake, "w").write("""#!/usr/bin/env python3
import json, os, sys
p = sys.stdin.read(); ask = "[전후 화면]" in p; D = os.environ["PLOP_WORK_DIR"]
open(D + "/calls.log", "a").write("ask\\n" if ask else "work\\n")
def out(o): print(json.dumps(o, ensure_ascii=False), flush=True)
out({"type": "system", "subtype": "init", "session_id": "s1"})
f = "/x/app/Home.swift" if "화면일" in p else "/x/app/server.py"
if not ask: out({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Edit", "input": {"file_path": f}}]}})
t = "못 한 것: 전후 화면 (앱을 켜지 못함)" if ask else "요약: 화면을 고쳤어요\\n바뀐 것: 작은 단추 → 큰 단추\\n파일: 없음"
out({"type": "result", "subtype": "success", "is_error": False, "session_id": "s1", "result": t, "usage": {"input_tokens": 1, "output_tokens": 1}})
""")
os.chmod(fake, 0o755)
os.environ.update(PLOP_CLAUDE=fake, PLOP_REPORT_GATE="0", PLOP_VERIFY="0")   # tests-1210 검토 AI 도 같은 가짜를 불러 차례가 하나 늘던 것
ST.set("paused", True)

def run(raw):
    open(WORK + "/calls.log", "w").close()
    jid = ST.add_job(ST.add_entry(raw, "test"), raw, raw, "작업실", [{"t": "하기", "who": "AI", "s": "w"}], status="queued", need="code", lvl="normal", want="claude")
    w.active[jid] = {"run": None, "cancel": False, "engine": None, "quick": False, "thread": None, "code": None}
    try:
        w._run(jid)
    finally:
        w.active.pop(jid, None)
    return ST.job(jid), open(WORK + "/calls.log").read().split()

got, calls = run("화면일 고쳐 줘")
check("사진 없이 끝내면 한 번 더 부른다", got["status"] == "done" and calls == ["work", "ask"])
check("요약은 앞서 받은 것, 못 찍은 까닭은 남는다", (got["summary"] or "").startswith("화면을 고쳤어요") and "앱을 켜지 못함" in (got["result_text"] or ""))
got, calls = run("서버만 고쳐 줘")
check("화면을 고치지 않은 일은 다시 부르지 않는다", got["status"] == "done" and calls == ["work"])
print("모두 통과" if not bad else "실패 %d개" % bad)
sys.exit(1 if bad else 0)
