"""키 보관소 1차례 시험 (플롭-511). 진짜 열쇠고리는 건드리지 않는다(HUB_KEYBOX_STORE 임시 폴더).

python3 tests/keybox_test.py
LIVE=1 python3 tests/keybox_test.py   # 진짜 Mac 열쇠고리에 가짜 값 하나를 넣고 꺼낸 뒤 빼 본다(서비스 이름 plop.keybox.check)
"""
import json
import os
import sys
import tempfile
import threading
import urllib.request

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="keybox-test-", dir=os.path.join(HERE, "data-verify") if os.path.isdir(os.path.join(HERE, "data-verify")) else None)
LIVE = os.environ.get("LIVE") == "1"
os.environ["HUB_DATA"] = os.path.join(TMP, "data")
os.makedirs(os.path.join(TMP, "data"), exist_ok=True)
if not LIVE:
    os.environ["HUB_KEYBOX_STORE"] = os.path.join(TMP, "store")
sys.path.insert(0, HERE)

import config  # noqa: E402
import keybox  # noqa: E402

OLD = os.path.join(config.DATA, "secrets")
ok = 0


def check(cond, what):
    global ok
    if not cond:
        print("실패:", what)
        sys.exit(1)
    ok += 1


def live():
    # vault-1210: 진짜 열쇠고리 확인은 도우미 끝까지 시험으로 옮김(bash tests/keyhelper_e2e.sh)
    print("진짜 열쇠고리 확인은 bash tests/keyhelper_e2e.sh 로 해요.")
    return
    row = keybox.put("livecheck", "plop-live-check-1234")
    check(row["last4"] == "1234", "열쇠고리 넣기")
    keybox._cache.clear()
    check(keybox.get("livecheck") == "plop-live-check-1234", "열쇠고리에서 꺼내기")
    keybox.remove("livecheck")
    keybox._cache.clear()
    check(keybox._store_get("livecheck") is None, "열쇠고리에서 빼기")
    print("진짜 열쇠고리 확인 %d개 통과" % ok)


def main():
    # 1. 맡기기: 목록에는 값이 없고 끝 네 글자만
    row = keybox.put("openai", "sk-test-abcdefgh9876", hosts=["API.openai.com", "bad host"])
    check(row["last4"] == "9876" and row["hosts"] == ["api.openai.com"], "맡기기 목록 한 줄")
    raw = open(os.path.join(config.DATA, "keybox.json"), encoding="utf-8").read()
    check("sk-test-abcdefgh9876" not in raw, "목록 파일에 값이 없음")
    check("sk-test" not in json.dumps(keybox.status()), "화면용 목록에 값이 없음")
    check(keybox.get("openai") == "sk-test-abcdefgh9876", "꺼내기")
    check(config.secret({"key": "openai"}) == "sk-test-abcdefgh9876", "설정의 key 로 꺼내기")

    # 2. 잘못된 이름·값은 막기
    for bad_name, bad_val in (("../x", "v"), ("ok", ""), ("ok", "a\nb"), ("ok", "x" * 5000)):
        try:
            keybox.put(bad_name, bad_val)
            check(False, "잘못된 것 막기 %r" % bad_name)
        except keybox.KeyboxError:
            ok_ = True
    check(ok_, "잘못된 이름·값 막기")

    # 3. 옛 파일 옮기기: 한 줄짜리만, 계정·인증서·여러 줄은 건너뜀
    os.makedirs(os.path.join(OLD, "profiles"), exist_ok=True)
    files = {"gemini": "gm-key-1111\n", "telegram.token": "123:tg-2222", "account.json": '{"hub_id":"x"}',
             "AuthKey_X.p8": "-----BEGIN-----", "multi": "line one\nline two"}
    for n, v in files.items():
        with open(os.path.join(OLD, n), "w", encoding="utf-8") as f:
            f.write(v)
    st = keybox.status()
    check(sorted(st["old_waiting"]) == ["gemini", "multi", "telegram.token"], "옮길 후보: %s" % st["old_waiting"])
    r = keybox.migrate()
    check(sorted(r["moved"]) == ["gemini", "telegram.token"], "옮김: %s" % r)
    check([s["name"] for s in r["skipped"]] == ["multi"], "여러 줄은 건너뜀")
    check(keybox.migrate()["same"] == ["gemini", "telegram.token"], "두 번 옮겨도 겹치지 않음")
    check(all(os.path.exists(os.path.join(OLD, n)) for n in files), "옛 파일은 지우지 않음")

    # 4. 끝 기준: 옛 파일이 없어도 key_file 설정이 그대로 돈다
    conf = {"key_file": "gemini"}
    keybox._cache.clear()
    check(config.secret(conf) == "gm-key-1111", "옮긴 뒤 key_file 그대로")
    gone = os.path.join(TMP, "gone")
    os.makedirs(gone, exist_ok=True)
    os.replace(os.path.join(OLD, "gemini"), os.path.join(gone, "gemini"))
    keybox._cache.clear()
    check(config.secret(conf) == "gm-key-1111", "옛 파일 없이도 key_file 그대로")
    check(not keybox.status()["keys"][0]["old_file"] or keybox.status()["keys"][0]["name"] != "gemini", "옛 파일 남음 표시")
    # 환경 변수가 있으면 그것이 먼저
    os.environ["KB_TEST_ENV"] = "env-wins"
    check(config.secret({"key_env": "KB_TEST_ENV", "key_file": "gemini"}) == "env-wins", "환경 변수 먼저")
    # 보관소에 없는 옛 파일은 예전처럼 파일에서
    with open(os.path.join(OLD, "later"), "w") as f:
        f.write("later-3333")
    check(config.secret({"key_file": "later"}) == "later-3333", "옮기기 전 옛 파일 그대로")

    # 5. 빼기
    keybox.remove("openai")
    check(not keybox.has("openai") and config.secret({"key": "openai"}) is None, "빼기")

    # 6. 주소: 값은 어디로도 나가지 않고, 바깥에서는 쓰기 막힘
    import server

    class _Store:
        def changed(self):
            pass
    server.STORE = server.STORE or _Store()
    srv =server.ThreadingHTTPServer(("127.0.0.1", 0), server.H) if hasattr(server, "ThreadingHTTPServer") else None
    if srv:
        port = srv.server_address[1]
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        base = "http://127.0.0.1:%d" % port

        def call(path, body=None, headers=None):
            h = {"Content-Type": "application/json"}
            h.update(headers or {})
            req = urllib.request.Request(base + path, data=json.dumps(body).encode() if body is not None else None, headers=h)
            try:
                with urllib.request.urlopen(req, timeout=10) as res:
                    return res.status, json.loads(res.read().decode())
            except urllib.error.HTTPError as e:
                return e.code, json.loads(e.read().decode())

        code, d = call("/keybox", {"action": "put", "name": "stripe", "value": "rk_live_zzzz5555"})
        check(code == 200 and d["key"]["last4"] == "5555", "주소로 맡기기")
        code, d = call("/keybox")
        check(code == 200 and "rk_live" not in json.dumps(d) and d["can_write"], "주소 목록에 값 없음")
        code, d = call("/keybox", {"action": "put", "name": "x", "value": "y"}, {"Cf-Ray": "1"})
        check(code == 403, "바깥에서 맡기기 막힘")
        code, d = call("/keybox", {"action": "migrate"})
        check(code == 200 and "later" in d["moved"], "주소로 옛 파일 옮기기")
        srv.shutdown()
    else:
        print("(주소 시험은 건너뜀: 서버 틀을 못 찾음)")
    print("키 보관소 시험 %d개 통과" % ok)


if __name__ == "__main__":
    live() if LIVE else main()
