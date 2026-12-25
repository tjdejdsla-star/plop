# -*- coding: utf-8 -*-
"""맡긴 일이 사람인 척 답하거나 폰을 짝짓지 못하는지, 다른 웹 페이지가 화면을 끼워 넣지 못하는지, 검토하는 AI 의 카드가 결과를 붙잡지 않는지."""
import http.client
import json
import os
import sys
import tempfile
import threading
import types

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
T = tempfile.mkdtemp(prefix="plop-safety-")
os.environ.update(PLOP_DATA=T + "/data", PLOP_WORK_DIR=T + "/work", PLOP_NO_SERVER="1", HOME=T)
os.makedirs(T + "/data")
os.makedirs(T + "/work")
with open(T + "/data/config.json", "w") as f:
    json.dump({"perm_level": "super", "ask_wait_min": 170}, f)
from _tools import Check  # noqa: E402
import config, localpeer, request_scope, server, store, worker  # noqa: E402

check = Check(stop=False)
st = server.STORE = store.Store(T + "/data/plop.db")
H = server.H

# ------------------------------------------------------------ 안쪽 통로
no = lambda m, p: localpeer.sensitive(m, p)
check("폰 짝짓기·계정·화면 보기·사용량은 맡긴 일이 못 바꾼다", all(no("POST", "/internal/" + p) for p in (
    "link/pair", "link/forget", "link/relay", "account/pair", "account/unlink", "macview/allow", "macview/relay", "direct", "usage", "macask", "jobs/3", "jobs/3/finish")))
check("짝짓기 글과 붙은 기기는 보지도 못한다", all(no("GET", "/internal/" + p) for p in ("link", "link/page", "account", "macview", "keybox/page")))
check("일이 쓰는 통로는 그대로", not any(no("POST", "/internal/" + p) for p in ("asks", "asks/12/gone", "choice", "plop/plop_delegate", "term/t1234abcd/ai", "jobs", "done"))
      and not any(no("GET", "/internal/" + p) for p in ("asks/3", "choice/3", "super", "hooks")))


# ------------------------------------------------------------ 말로 답하기
def capture(d, job):
    """r_capture 까지만. 맡긴 일이 보냈는지는 job 으로 정한다. → (막힌 번호 또는 None, 안에서 본 것)"""
    seen = {}

    def inner(body, text, src):
        seen.update(ai=request_scope.from_ai())
        return {"parts": []}
    h = types.SimpleNamespace(body=lambda *a: dict(d), headers={}, via_tunnel=lambda: False, _fj=job, _capture=inner)
    try:
        H.r_capture(h, {})
        return None, seen
    except server.Bad as e:
        return e.code, seen


for key, v in (("thread", 3), ("about", 3), ("to", "school"), ("room", "앱"), ("mac", "auto")):
    check("맡긴 일은 사람인 척 %s 에 말하지 못한다" % key, capture({"text": "올려 줘", key: v}, True)[0] == 403)
check("맡긴 일의 새 부탁은 된다", capture({"text": "표 하나 만들어 줘"}, True) == (None, {"ai": True}))
check("사람이 한 말은 사람의 말", capture({"text": "올려 줘", "thread": 3}, False) == (None, {"ai": False}))
check("plop 도구가 대신 보낸 말은 AI 의 말", capture({"text": "하위 일", "thread": 3, "ai": True}, False) == (None, {"ai": True}))

# ------------------------------------------------------------ 검토하는 AI 의 카드
jid = st.x("INSERT INTO jobs(title,status,created) VALUES('내 일','running',1)")
w = worker.Worker.__new__(worker.Worker)
w.lock = threading.RLock()
run = types.SimpleNamespace(req=types.SimpleNamespace(verify=True))
w.active = {jid: {"run": run, "live": True}}
server.WORKER = w
wait = lambda: H._ask_wait(types.SimpleNamespace(), jid)
check("검토하는 동안의 카드는 2분만 기다린다", wait() == 2, wait())
w.active[jid]["live"] = False
check("검토가 끝나면 원래대로", wait() == 170, wait())
w.active[jid] = {"run": types.SimpleNamespace(req=types.SimpleNamespace()), "live": True}
check("일하는 AI 의 카드는 원래대로", wait() == 170, wait())

# ------------------------------------------------------------ 진짜로 켜서
srv = server.Server(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
port = srv.server_address[1]

def ask(method, path, body=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=20)
    c.request(method, path, None if body is None else json.dumps(body), {"Content-Type": "application/json", "Host": "127.0.0.1:8787"})
    r = c.getresponse()
    out = r.status, r.getheader("X-Frame-Options"), r.read()
    c.close()
    return out
code, frame, _ = ask("GET", "/permissions")
check("다른 웹 페이지가 화면을 끼워 넣지 못한다", frame == "SAMEORIGIN", (code, frame))
for bad in ({"modes": 3}, {"preset": {}}, {"level": []}):
    code, _, body = ask("POST", "/permissions", bad)
    check("꼴이 다른 권한 값은 400 %s" % bad, code == 400, (code, body[:200]))
srv.shutdown()
print("통과 %d · 실패 %d" % (check.n, len(check.bad)))
sys.exit(1 if check.bad else 0)
