#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-189 시험: 폰이 답을 못 받아 같은 보내기 번호(rid)로 다시 보내도 글·사진이 두 번 들어가지 않고 처음 답을 받는다.
임시 폴더와 임시 포트만 쓴다.  python3 tests/sentonce_test.py"""
import base64, json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub189-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
for d in (WORK, tmp + "/data", tmp + "/proj/hub-ios"):
    os.makedirs(d)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           PYTHONDONTWRITEBYTECODE="1", HUB_RAM_GATE="0")
env.pop("PLOP_INSIDE", None)
env.pop("HUB_PARALLEL", None)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def pics():
    out = []
    for root, _, names in os.walk(WORK):
        out += [n for n in names if n.endswith(".png")]
    return out


p = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(80):
        try:
            urllib.request.urlopen(BASE + "/state", timeout=1)
            break
        except Exception:
            time.sleep(0.2)
    png = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"0" * 64).decode()
    body = {"text": "여기 보면 글씨체 관련한 게 있는데?", "from": "hub", "rid": "ios-0189-AAAA",
            "files": [{"type": "image/png", "data": png}]}
    c1, a = call("/capture", body)
    assert c1 == 200 and a.get("talk"), (c1, a)
    c2, b = call("/capture", body)
    assert c2 == 200 and b == a, (c2, a, b)
    assert len(pics()) == 1, pics()
    talk = [t for t in call("/state")[1].get("talk", []) if t.get("role") == "me"]
    assert len(talk) == 1, talk
    # 번호가 다르면 따로 받는다. 번호가 없으면 예전처럼.
    c3, d = call("/capture", dict(body, rid="ios-0189-BBBB"))
    assert c3 == 200 and d["talk"]["id"] != a["talk"]["id"], d
    c4, e = call("/capture", {"text": "번호 없는 물음?", "from": "hub"})
    assert c4 == 200 and e.get("talk"), e
    # 이상한 번호는 무시하고 그냥 받는다.
    c5, f = call("/capture", {"text": "이상한 번호 물음?", "from": "hub", "rid": "../../x"})
    assert c5 == 200 and f.get("talk"), f
    assert len(pics()) == 2, pics()
    # 플롭이 거절한 보내기는 기억하지 않는다(고쳐서 같은 번호로 다시 보내면 받는다).
    c6, g = call("/capture", {"text": "", "from": "hub", "rid": "ios-0189-CCCC"})
    assert c6 == 400 and g.get("error"), (c6, g)
    c7, h = call("/capture", {"text": "다시 쓴 물음?", "from": "hub", "rid": "ios-0189-CCCC"})
    assert c7 == 200 and h.get("talk"), (c7, h)
    print("같은 보내기 한 번만 받기 시험 통과")
finally:
    p.terminate()
    p.wait()
