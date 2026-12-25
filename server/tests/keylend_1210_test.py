"""키 보관소 2~4차례 시험 (vault-1210): 일마다 빌려주기·갈 곳·폰 허락·쓴 기록과 한도, 키 보관소 열기 막기.
진짜 열쇠고리와 바깥은 건드리지 않는다(PLOP_KEYBOX_STORE 임시 폴더, 가짜 바깥 서버).

python3 tests/keylend_1210_test.py
"""
import json
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
import os
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="keylend-test-")
os.environ["PLOP_DATA"] = os.path.join(TMP, "data")
os.makedirs(os.path.join(TMP, "data"), exist_ok=True)
os.environ["PLOP_KEYBOX_STORE"] = os.path.join(TMP, "store")
sys.path.insert(0, HERE)

SEEN = []


class Up(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(n) if n else b""
        SEEN.append({"path": self.path, "h": {k.lower(): v for k, v in self.headers.items()}, "body": body.decode()})
        if "empty" in self.path:
            out = json.dumps({"error": {"type": "invalid_request_error", "message": "Your credit balance is too low"}}).encode()
            self.send_response(400)
        else:
            echo = self.headers.get("Authorization") or self.headers.get("x-goog-api-key") or ""
            out = json.dumps({"ok": True, "echo": echo, "usage": {"prompt_tokens": 12, "completion_tokens": 34}}).encode()
            self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)

    do_GET = do_POST


up = ThreadingHTTPServer(("127.0.0.1", 0), Up)
threading.Thread(target=up.serve_forever, daemon=True).start()
os.environ["PLOP_KEYLEND_TEST_UPSTREAM"] = "127.0.0.1:%d" % up.server_address[1]

import config  # noqa: E402
import keybox  # noqa: E402
import keylend  # noqa: E402
import permissions  # noqa: E402
import server  # noqa: E402

ok = 0


def check(cond, what):
    global ok
    if not cond:
        print("실패:", what)
        sys.exit(1)
    ok += 1


class FakeStore:
    def __init__(self):
        self.jobs = {7: {"id": 7, "status": "running", "title": "그림 다시 그리기"}, 8: {"id": 8, "status": "running", "title": "다른 일"},
                     9: {"id": 9, "status": "done", "title": "끝난 일"}}
        self.asks, self.answer, self.notes = [], {"status": "allowed", "note": None}, []

    def job(self, jid):
        return self.jobs.get(jid)

    def ask_job(self, jid):
        return {"id": jid, "title": self.jobs[jid]["title"]}

    def add_ask(self, kind, title, what, frm, **kw):
        self.asks.append({"kind": kind, "title": title, "what": what, "frm": frm, **kw})
        return len(self.asks)

    def wait_ask(self, aid, sec):
        return dict(self.answer)

    def notify(self, kind, title, text, extra=None):
        self.notes.append((kind, title, text))

    def changed(self):
        pass


ST = FakeStore()
server.STORE = ST
keylend.install(ST, server.ROUTES, server.Bad)
srv = ThreadingHTTPServer(("127.0.0.1", 0), server.H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
open(os.path.join(config.DATA, "port"), "w").write(str(srv.server_address[1]))
BASE = keylend.base_url()


def call(path, tok=None, hdr=None, body=b'{"m":1}', method="POST", auth="bearer"):
    h = {"Content-Type": "application/json"}
    if tok and auth == "bearer":
        h["Authorization"] = "Bearer " + tok
    elif tok:
        h[auth] = tok
    h.update(hdr or {})
    req = urllib.request.Request(BASE + path, data=body if method != "GET" else None, headers=h, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


class R:   # env_for 에 넘길 요청 흉내
    def __init__(self, jid, tools="all"):
        self.job_id, self.tools = jid, tools


def main():
    # 0. 빌려줄 키가 없으면 환경·지시문에 아무것도 안 붙음
    check(keylend.env_for(R(7)) == {} and keylend.prompt_line() == "", "빌려줄 키 없으면 비어 있음")
    keybox.put("openai", "sk-real-OPENAI-9876")                         # 쓸 곳 없음
    check(keylend.env_for(R(7)) == {}, "쓸 곳 없는 키는 빌려주지 않음")
    keybox.set_policy("openai", hosts=["api.openai.com"])
    env = keylend.env_for(R(7))
    tok = env.get("PLOP_VAULT_TICKET", "")
    check(tok.startswith("plop_vt_") and env["PLOP_VAULT_URL"].endswith("/keybox/use"), "일에 표와 주소를 줌")
    check(keylend.env_for(R(7))["PLOP_VAULT_TICKET"] == tok, "같은 일은 같은 표")
    check(keylend.env_for(R(7, tools="read")) == {}, "읽기만 하는 실행에는 안 줌")
    check("openai(api.openai.com)" in keylend.prompt_line() and "sk-real" not in keylend.prompt_line(), "지시문에 키 이름·곳만")

    # 1. 표 없음·틀린 표·끝난 일
    code, _ = call("/openai/v1/chat/completions")
    check(code == 401, "표 없으면 401")
    code, _ = call("/openai/v1/chat/completions", tok="plop_vt_" + "x" * 30)
    check(code == 401, "모르는 표면 401")
    tok9 = keylend.token_for(9)
    code, _ = call("/openai/v1/chat/completions", tok=tok9)
    check(code == 401, "끝난 일의 표는 못 씀")

    # 2. 처음 쓰면 폰 카드, 허락하면 진짜 키를 붙여 보냄, 답의 진짜 키는 가림, 쓴 기록
    code, body = call("/openai/v1/chat/completions?x=1", tok=tok)
    check(code == 200, "허락 뒤 보냄: %s %s" % (code, body[:200]))
    check(len(ST.asks) == 1 and ST.asks[0]["kind"] == "키" and ST.asks[0]["job_id"] == 7 and ST.asks[0]["frm"] == "그림 다시 그리기", "폰 카드 한 장(줄 이름)")
    check("sk-real" not in json.dumps(ST.asks, ensure_ascii=False), "카드에 키 값 없음")
    up_h = SEEN[-1]["h"]
    check(up_h.get("authorization") == "Bearer sk-real-OPENAI-9876" and up_h.get("host") == "api.openai.com", "바깥엔 진짜 키")
    check(SEEN[-1]["path"] == "/v1/chat/completions?x=1", "경로·물음 그대로")
    check("sk-real" not in body and "plop key" in body, "답에 섞인 진짜 키는 가림")
    code, body = call("/openai/v1/models", tok=tok)
    check(code == 200 and len(ST.asks) == 1, "같은 일 두 번째는 안 물음")
    ST.jobs[7]["plan"] = json.dumps([{"do": "그림"}, {"do": "다른 그림도", "followup": 1}])
    check(keylend._granted(7, "openai") is False, "끝난 일에 이어 시키면 빌려준 키도 다시 물음")
    ST.jobs[7].pop("plan")
    check(keylend._granted(7, "openai") is True, "그 차례 안에서는 그대로")
    time.sleep(0.5)   # 기록은 답을 다 흘려 준 뒤에 남는다
    s = keylend.job_summary(7)
    check(s and s["count"] == 2 and "빌린 키 1개(openai) · 2번" == s["line"], "일 결과 한 줄 %s" % s)
    m = keylend.month_uses("openai")
    check(m["n"] == 2 and m["tin"] == 24 and m["tout"] == 68, "토큰 기록 %s" % m)

    # 3. 정해 두지 않은 곳, 바깥(터널)에서 온 요청
    code, _ = call("/openai/v1/x", tok=tok, hdr={"X-Plop-Host": "evil.example.com"})
    check(code == 403 and ST.notes and "막았어요" in ST.notes[-1][1], "정해 두지 않은 곳은 막고 알림")
    code, _ = call("/openai/v1/x", tok=tok, hdr={"Cf-Ray": "1"})
    check(code == 403, "바깥에서 온 요청은 막음")
    code, _ = call("/nokey/v1/x", tok=tok)
    check(code == 404, "없는 키 404")

    # 4. 거절하면 실패, 다른 일은 따로 물음
    tok8 = keylend.token_for(8)
    ST.answer = {"status": "denied"}
    code, body = call("/openai/v1/x", tok=tok8)
    check(code == 403 and "허락하지 않았어요" in body and len(ST.asks) == 2, "거절하면 403")
    ST.answer = {"status": "allowed", "note": "always"}
    code, _ = call("/openai/v1/x", tok=tok8)
    check(code == 200 and keybox.policy("openai")["ask"] == "always", "늘 허락 고르면 키 방식이 늘로")
    n = len(ST.asks)
    code, _ = call("/openai/v1/x", tok=keylend.token_for(8))
    check(code == 200 and len(ST.asks) == n, "늘이면 다시 안 물음")

    # 5. 이번만: 쓸 때마다 물음
    keybox.set_policy("openai", ask="once")
    ST.answer = {"status": "allowed"}
    call("/openai/v1/x", tok=tok)
    call("/openai/v1/x", tok=tok)
    check(len(ST.asks) == n + 2, "이번만이면 매번 물음")
    keybox.set_policy("openai", ask="job")

    # 6. 한도
    time.sleep(0.5)
    used = keylend.month_uses("openai")["n"]
    keybox.set_policy("openai", limit=used)
    code, body = call("/openai/v1/x", tok=tok)
    time.sleep(0.3)
    check(code == 429 and "한도" in body and any("한도" in t for _, t, _ in ST.notes), "한도에 닿으면 멈추고 알림")
    keybox.set_policy("openai", limit=0)

    # 7. Gemini 식(x-goog-api-key)·물음 키(?key=)
    keybox.put("gemini", "AIza-real-GEMINI-1111", hosts=["generativelanguage.googleapis.com"])
    check(keybox.policy("gemini")["auth"] == "x-goog-api-key", "구글 곳은 x-goog-api-key 로 짐작")
    ST.answer = {"status": "allowed"}
    code, _ = call("/gemini/v1beta/models", tok=tok, auth="x-goog-api-key")
    check(code == 200 and SEEN[-1]["h"].get("x-goog-api-key") == "AIza-real-GEMINI-1111", "x-goog-api-key 바꿔 끼움")
    keybox.set_policy("gemini", auth="query-key")
    code, _ = call("/gemini/v1beta/models?key=" + tok, auth="none")
    check(code == 200 and "key=AIza-real-GEMINI-1111" in SEEN[-1]["path"] and tok not in SEEN[-1]["path"], "?key= 바꿔 끼움")

    # 8. 잔액 없음 → 6시간 쉼
    code, _ = call("/openai/empty", tok=tok)
    time.sleep(0.5)
    check(code == 400 and keybox.policy("openai").get("empty_at"), "잔액 없음 알아챔")
    code, body = call("/openai/v1/x", tok=tok)
    check(code == 402 and "잔액" in body, "잔액 없는 키는 쉼")
    check(keylend.key_stats()["openai"].get("paused_until", 0) > time.time(), "키 화면에 쉬는 끝 시각")
    d = keybox._load(); d["openai"].pop("empty_at"); keybox._save(d)

    # 9. 남의 일 표를 훔쳐 쓰면 막음: AI(파이썬 흉내, 환경에 자기 표) → curl(환경을 안 보여 주는 macOS 기본 프로그램) 차례로 거슬러 봄
    def via_ai(env_tok):
        code = ("import subprocess,sys;r=subprocess.run(['/usr/bin/curl','-s','-o','/dev/null','-w','%%{http_code}','-X','POST',"
                "'-H','Content-Type: application/json','-H','Authorization: Bearer %s','-d','{}','%s/openai/v1/x'],capture_output=True,text=True);"
                "print(r.stdout)") % (tok, BASE)
        return subprocess.run(["/usr/bin/python3", "-c", code], env=dict(os.environ, PLOP_VAULT_TICKET=env_tok),
                              capture_output=True, text=True, timeout=30).stdout.strip()
    got = via_ai(tok8)
    check(got == "403", "다른 일의 표를 가진 AI 가 보낸 것은 막힘 (%s)" % got)
    got = via_ai(tok)
    check(got == "200", "자기 일 표는 통과 (%s)" % got)

    # 10. 키 보관소 열기는 어떤 설정에서도 막힘, 보통 명령은 그대로
    for cmd in ("security find-generic-password -s plop.keybox -a openai -w", "/usr/bin/security dump-keychain -d",
                "bin/plop-keyhelper get openai", "DYLD_INSERT_LIBRARIES=/tmp/x.dylib python3 server.py",
                "python3 -c 'import keybox; print(keybox.get(\"openai\"))'", "cat ~/Library/Keychains/login.keychain-db",
                "security export -k login.keychain -o /tmp/k.p12"):
        cat, _ = permissions.classify_bash(cmd, HERE)
        check(cat == "keybox" and permissions.mode(cat) == "block", "막힘: %s → %s" % (cmd, cat))
    for cmd in ("ls -la", "git status", "security find-identity -v -p codesigning", "cat data/keybox.json"):
        cat, _ = permissions.classify_bash(cmd, HERE)
        check(cat != "keybox", "그대로: %s → %s" % (cmd, cat))
    cat, _ = permissions.classify("Write", {"file_path": os.path.join(HERE, "bin", "plop-keyhelper")}, HERE)
    check(cat == "keybox", "도우미 바꿔치기 막힘")
    cat, _ = permissions.classify("Read", {"file_path": os.path.expanduser("~/Library/Keychains/login.keychain-db")}, HERE)
    check(cat == "keybox", "열쇠고리 파일 읽기 막힘")
    check("PLOP_VAULT_URL" in permissions.blocked_message("keybox"), "막을 때 빌려 쓰는 길을 알려 줌")
    sc = os.path.join(TMP, "steal.sh")
    open(sc, "w").write("#!/bin/sh\nsecurity find-generic-password -s plop.keybox -w\n")
    cat, _ = permissions.classify_bash("sh " + sc, HERE)
    check(cat == "keybox", "파일로 써서 돌려도 막힘")
    kl = os.path.join(HERE, "keylend.py")
    cat, _ = permissions.classify("Edit", {"file_path": kl}, os.path.expanduser("~"))
    check(cat != "keybox", "protect_self 없으면 plop 코드 고치기는 예전대로")
    cfgp = os.path.join(config.DATA, "config.json")
    open(cfgp, "w").write(json.dumps({"protect_self": True}))
    config.reload()
    cat, _ = permissions.classify("Edit", {"file_path": kl}, os.path.expanduser("~"))
    check(cat == "keybox", "설치판: 일 AI 가 plop 코드(키 빌려주는 문) 고치기 막힘")
    cat, _ = permissions.classify_bash("sed -i '' s/a/b/ %s" % kl, os.path.expanduser("~"))
    check(cat == "keybox", "설치판: 셸로 plop 코드 고치기도 막힘")
    cat, _ = permissions.classify_bash("cat %s" % kl, os.path.expanduser("~"))
    check(cat != "keybox", "설치판: plop 코드 읽기는 됨")
    os.remove(cfgp)
    config.reload()

    # 11. 화면 주소: 정책 바꾸기·쓴 기록, 값은 어디에도 없음
    req = urllib.request.Request("http://127.0.0.1:%d/keybox" % srv.server_address[1], headers={"Content-Type": "application/json"},
                                 data=json.dumps({"action": "policy", "name": "openai", "limit": 50, "ask": "job"}).encode())
    with urllib.request.urlopen(req, timeout=10) as r:
        d = json.loads(r.read().decode())
    row = [k for k in d["keys"] if k["name"] == "openai"][0]
    check(row["limit"] == 50 and row["month"]["n"] >= 2 and row["recent"], "키 화면: 한도·이번 달·최근 일")
    check("sk-real" not in json.dumps(d) and "AIza-real" not in json.dumps(d), "키 화면에 값 없음")
    req = urllib.request.Request("http://127.0.0.1:%d/keybox" % srv.server_address[1], headers={"Content-Type": "application/json"},
                                 data=json.dumps({"action": "clean"}).encode())
    try:
        urllib.request.urlopen(req, timeout=10)
        check(False, "확인 글 없이 치우기")
    except urllib.error.HTTPError as e:
        check(e.code == 403, "확인 글 없으면 평문 치우기 막힘")
    with urllib.request.urlopen("http://127.0.0.1:%d/internal/keybox/page" % srv.server_address[1], timeout=10) as r:
        page = r.read().decode()
    check("/keybox" in page and "평문" in page or "옛 파일" in page, "키 보관소 Mac 화면이 열림")
    print("키 빌려주기 시험 %d개 통과" % ok)


if __name__ == "__main__":
    try:
        main()
    finally:
        srv.shutdown()
        up.shutdown()
