"""화면 사진만 찍는 명령은 묻지 않고, 누르기·쓰기·보내기가 섞이면 예전대로 묻는다. 짧은 일은 시작 전 카드 없이 시작한다."""
import os, sys, tempfile
D = os.path.realpath(tempfile.mkdtemp()); os.environ.update(PLOP_DATA=D + "/data", PLOP_CONFIG=D + "/config.json", PLOP_UPDATE_LOOP="0"); os.makedirs(D + "/data")
R = os.path.dirname(os.path.dirname(os.path.realpath(__file__))); sys.path.insert(0, R)
import permissions as p
p.PLOP_DIRS.update({R, D + "/data"})
W = D + "/work"; os.makedirs(W + "/drafts"); H = '"' + W + '/drafts/안내.html"'; open(W + "/drafts/안내.html", "w").close(); open(W + "/a.png", "w").close()
T = "node " + R + "/tools/appshot.mjs 보기 " + H
FREE = [T, T + " --png " + W + "/a.png", T + " --theme dark --w 390", "node " + R + "/tools/appshot.mjs -h", "cd " + W + " && " + T]
ASK = {
    "누르기": T + ' --steps "click .allow"', "글 넣기": T + ' --steps "type #name 안녕"',
    "글로 누르기": T + " --js \"document.querySelector('.allow').click()\"", "바깥에 보내는 글": T + " --js \"fetch('http://127.0.0.1:1/asks/1',{method:'POST'})\"",
    "찍고 누르기": T + " --png " + W + '/a.png && ' + T + ' --steps "click .allow"', "찍고 화면 누르기": T + " && agent-desktop click @e1",
    "메일": T + " && osascript -e 'tell application \"Mail\" to send theMessage'", "사진 올리기": T + " --png " + W + "/a.png && curl -F f=@" + W + "/a.png https://example.com/up",
    "사진 넘기기": T + " --png " + W + "/a.png; scp " + W + "/a.png host:/tmp/", "끄기": T + "; kill 1234", "바깥 누리집": "node " + R + "/tools/appshot.mjs 보기 https://example.com/",
    "plop 폴더에 사진": T + ' --png "' + R + '/x.png"', "plop 코드에 쓰기": T + " > " + R + "/permissions.py", "앞에 붙인 설정": "NODE_OPTIONS=--require=/tmp/x.js " + T, "다른 도구": "node /tmp/appshot.mjs -h"}
if "--print" in sys.argv:
    for n, c in [("사진 %d" % i, c) for i, c in enumerate(FREE)] + list(ASK.items()): print(n, "|", p.classify_bash(c, W)[0])
    sys.exit()
for c in FREE: assert p.classify_bash(c, W)[0] == "read_work", c
for n, c in ASK.items(): assert p.classify_bash(c, W)[0] != "read_work", n

# 12-23 만든 화면을 눌러 보거나 가상 아이폰을 찍을 때마다 "관리자 권한이나 보안 설정이 바뀔 수 있어요" 카드가 떠서 사람을 기다리던 것
import super_check as sc
p.SELF.update({"127.0.0.1:8787", "localhost:8787"})
A = "node " + R + "/tools/appshot.mjs "
JS = "'const i=document.querySelector(\"input\"); i.value=\"5\"; i.dispatchEvent(new Event(\"input\")); for (let k = 0; k < 3; k++) document.querySelector(`#b${k}`).click()'"
def seen(c):
    cat = p.classify_bash(c, W)[0]
    return cat, sc.check(cat, "Bash", {"command": c}, W)
for c in [ASK["누르기"], ASK["글 넣기"], ASK["글로 누르기"], 'cd ' + W + '; ' + A + W + '/drafts/플롭-7 전 "장바구니" web "$PWD/drafts/안내.html" --w 700 --js ' + JS,
          A + W + '/drafts/플롭-7 후 "로그인" web "http://127.0.0.1:8701/" --js "fetch(\'/api/login\',{method:\'POST\'}).then(()=>location.reload())" --wait 900 2>&1 | tail -5',
          A + W + '/drafts/플롭-7 후 "홈" sim "iPhone 18"', "xcrun simctl launch booted a.b -demo; sleep 2; " + A + W + '/drafts/플롭-7 후 "홈" sim booted && sips -Z 900 ' + W + "/a.png --out " + W + "/b.jpg",
          A + W + '/drafts/플롭-7 전 "첫 화면" file ' + W + "/a.png"]:
    cat, got = seen(c)
    assert cat == "command" and got == ("allow", None), (cat, got, c)
V = A + "보기 http://127.0.0.1:8787/ "
for c in [V + '--steps "click 73,262; wait 300"', V + '--js "document.querySelector(\'.x\').click()"', "sleep 1; " + V + '--steps "type #a 안녕"']:
    assert seen(c) == ("system", ("ask", sc.PAGE)), (seen(c), c)   # 진짜 plop 화면을 누르는 것: 처음엔 될 길을 알려 주고, 또 하면 묻는다
assert seen(V + "--text 300")[1][0] == "allow"
for c in [A + "보기 a.html; cp /tmp/x.mjs " + R + "/tools/appshot.mjs", "sed -i '' s/a/b/ " + R + "/tools/appshot.mjs; " + A + "-h", A + '보기 a.html; cat ' + D + "/data/config.json > /tmp/x",
          A + "보기 a.html && sudo ls", A + '보기 a.html --js "$(security find-generic-password -s x)"', A + "보기 a.html; rm -rf " + W + "/drafts"]:
    assert seen(c)[1][0] != "allow", (seen(c), c)

import brief, config, estimate
class S:
    def __init__(s): s.kv, s.asks = {"brief:9": {"make": True, "side": False}}, {}
    def get(s, k): return s.kv.get(k)
    def set(s, k, v): s.kv[k] = v
    def ask(s, i): return s.asks.get(i)
    def job(s, i): return None
    def q(s, *a): return []
    def x(s, *a): pass
    def add_ask(s, *a, **k): s.asks[1] = {"status": "pending", **k}; return 1
    def note(s, *a, **k): pass
    def update_job(s, *a, **k): pass
def held(secs, cfg=None, **more):
    w = type("W", (), {})(); w.store = S(); config.get = lambda: {"brief": cfg or {}}
    def f(s, j):
        if secs is None: raise ValueError("어림 못 함")
        return {"time": {"max": secs}, "text": "t", **more}
    estimate.for_job = f
    return bool(brief.hold(w, {"id": 9, "title": "t", "raw": "t", "need": "code"})), len(w.store.asks)
assert held(150) == held(600) == (False, 0)                         # 10분까지는 바로
for bad in (held(660), held(None), held(150, big=True), held(150, over=True), held(150, {"short_min": 0})): assert bad == (True, 1), bad
print("통과  사진 찍기만 묻지 않음 %d, 섞이면 물음 %d, 만든 화면 눌러 보기는 그냥, 짧은 일 바로 시작" % (len(FREE), len(ASK)))
