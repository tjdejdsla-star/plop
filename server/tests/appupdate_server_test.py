#!/usr/bin/env python3
"""plopfix-199: 진짜 서버에 '새 판' 조각이 붙는지. 임시 자리·다른 포트로 띄운다.  python3 tests/appupdate_server_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request
os.environ.setdefault("PLOP_RAM_GATE", "0")
PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
tmp = tempfile.mkdtemp(prefix="plopupd-")
os.makedirs(tmp + "/Work/_AI작업실"); os.makedirs(tmp + "/data")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_SERVER_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1")
srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
srv.stdout.readline()
try:
    def get(path, ua="test"):
        req = urllib.request.Request("http://127.0.0.1:%d%s" % (PORT, path), headers={"User-Agent": ua})
        with urllib.request.urlopen(req, timeout=20) as r:
            return json.loads(r.read())
    st = get("/state")
    assert st.get("webver") == int(os.path.getmtime(PLOP + "/web/index.html")), st.get("webver")
    assert get("/state", ua="Hub/202611301200 CFNetwork/1 Darwin/25")["webver"]   # 아이폰 앱 요청도 그대로 지나감
    html = urllib.request.urlopen("http://127.0.0.1:%d/" % PORT, timeout=20).read().decode()
    assert "function webNew()" in html and "st.webver" in html
finally:
    srv.terminate()
    err = srv.communicate(timeout=10)[1].decode(errors="replace")
assert "새 판 조각을 붙이지 못함" not in err and "appupdate:" not in err, err[-500:]
print("appupdate_server_test ok")
