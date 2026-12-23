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
    return bool(brief.hold(w, {"id": 9, "title": "t", "raw": "t"})), len(w.store.asks)
assert held(150) == held(600) == (False, 0)                         # 10분까지는 바로
for bad in (held(660), held(None), held(150, big=True), held(150, over=True), held(150, {"short_min": 0})): assert bad == (True, 1), bad
print("통과  사진 찍기만 묻지 않음 %d, 섞이면 물음 %d, 짧은 일 바로 시작" % (len(FREE), len(ASK)))
