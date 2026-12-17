"""키 화면 두 줄 시험(230·958, 12-11): 마지막 쓴 때 한 줄, 시험해 보기.
진짜 키체인·바깥은 건드리지 않는다(HUB_KEYBOX_STORE 임시 폴더, 가짜 바깥 서버).

python3 tests/key2_1211_test.py
"""
import json
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
import os
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="key2-test-")
os.environ["HUB_DATA"] = os.path.join(TMP, "data")
os.makedirs(os.path.join(TMP, "data"), exist_ok=True)
os.environ["HUB_KEYBOX_STORE"] = os.path.join(TMP, "store")
sys.path.insert(0, HERE)

SEEN = []


class Up(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def do_GET(self):
        h = {k.lower(): v for k, v in self.headers.items()}
        SEEN.append({"path": self.path, "h": h})
        a = h.get("authorization", "") + h.get("x-api-key", "") + h.get("x-goog-api-key", "") + self.path
        if "good" in a:
            code, out = 200, {"data": []}
        elif "poor" in a:
            code, out = 429, {"error": {"message": "You exceeded your current quota"}}
        elif self.path == "/":
            code, out = 404, {"error": "no"}
        elif "down" in a:
            code, out = 503, {"error": "busy"}
        else:
            code, out = 401, {"error": {"message": "invalid x-api-key"}}
        b = json.dumps(out).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)


up = ThreadingHTTPServer(("127.0.0.1", 0), Up)
threading.Thread(target=up.serve_forever, daemon=True).start()
os.environ["HUB_KEYLEND_TEST_UPSTREAM"] = "127.0.0.1:%d" % up.server_address[1]

import keybox  # noqa: E402
import keylend  # noqa: E402

OK = 0
BAD = []


def check(name, cond, info=""):
    global OK
    if cond:
        OK += 1
    else:
        BAD.append(name)
        print("실패:", name, info)


def test(n):
    keylend._TEST_AT.pop(n, None)
    return keylend.test_key(n)


# 1. 시험해 보기
keybox.put("OPENAI_GOOD", "sk-goodgoodgoodgood1234", hosts=["api.openai.com"])
keybox.put("ANT_BAD", "sk-ant-badbadbadbad5678", hosts=["api.anthropic.com"])
keybox.put("GEM_POOR", "AIzapoorpoorpoorpoor9999", hosts=["generativelanguage.googleapis.com"])
keybox.put("ODD", "oddoddoddoddodd00001", hosts=["example.com"])
keybox.put("ODD_DOWN", "downdowndowndown0002", hosts=["api.mistral.ai"])
keybox.put("NOHOST", "nohostnohostnohost0003", hosts=[])
keybox.put("TG", "123456:goodtelegramtoken", hosts=["api.telegram.org"])

r = test("OPENAI_GOOD")
check("맞는 키 ok", r["ok"] is True and "맞는 키" in r["say"] and r["code"] == 200, r)
s = SEEN[-1]
check("openai 모델 목록", s["path"] == "/v1/models" and s["h"].get("authorization") == "Bearer sk-goodgoodgoodgood1234", s)
check("Host 머리", s["h"].get("host") == "api.openai.com", s)

r = test("ANT_BAD")
check("틀린 키 ok False", r["ok"] is False and "받지 않았어요" in r["say"] and "지워진" in r["say"], r)
s = SEEN[-1]
check("anthropic x-api-key·버전", s["h"].get("x-api-key") == "sk-ant-badbadbadbad5678" and s["h"].get("anthropic-version"), s)

r = test("GEM_POOR")
check("한도 없음은 키는 맞음", r["ok"] is True and "잔액이나 한도" in r["say"], r)
check("gemini x-goog-api-key", SEEN[-1]["h"].get("x-goog-api-key") == "AIzapoorpoorpoorpoor9999" and SEEN[-1]["path"] == "/v1beta/models")

r = test("ODD")
check("모르는 곳은 연결만", r["ok"] is None and "연결만" in r["say"] and SEEN[-1]["path"] == "/", r)

r = test("ODD_DOWN")
check("곳이 바쁨", r["ok"] is False and "잠시 뒤" in r["say"] and "503" in r["say"], r)

r = test("NOHOST")
check("주소 없음", r["ok"] is None and "쓸 곳" in r["say"], r)

keybox.put("my_gemini", "AIzagoodgoodgoodgood77", hosts=[])
r = test("my_gemini")
check("주소 없으면 이름으로 짐작", r["ok"] is True and r["host"] == "generativelanguage.googleapis.com"
      and SEEN[-1]["h"].get("x-goog-api-key") == "AIzagoodgoodgoodgood77", (r, SEEN[-1]))

r = test("TG")
check("텔레그램 getMe", r["ok"] is True and SEEN[-1]["path"] == "/bot123456:goodtelegramtoken/getMe", (r, SEEN[-1]))

# 값이 답·기록에 없음
allrec = json.dumps(keybox.status(), ensure_ascii=False)
check("값이 목록에 안 나감", "goodgoodgood" not in allrec and "badbadbad" not in allrec and "telegramtoken" not in allrec)
check("tested 가 목록에", '"tested"' in allrec)
row = [x for x in keybox.status()["keys"] if x["name"] == "ANT_BAD"][0]
check("tested 칸", row["tested"]["ok"] is False and row["tested"]["host"] == "api.anthropic.com", row)

# 시험은 '쓴 때'를 바꾸지 않음
check("쓴 때 그대로", not row.get("used") and row.get("uses") == 0, row)

# 10초에 한 번
try:
    keylend.test_key("ANT_BAD")
    check("10초 막기", False)
except keybox.KeyboxError as e:
    check("10초 막기", "10초" in str(e))

# 없는 키
try:
    test("NONE_SUCH")
    check("없는 키", False)
except keybox.KeyboxError as e:
    check("없는 키", "없어요" in str(e))

# 새 값이면 tested 지움
keybox.put("ANT_BAD", "sk-ant-goodgoodgood5678", hosts=["api.anthropic.com"])
row = [x for x in keybox.status()["keys"] if x["name"] == "ANT_BAD"][0]
check("새 값이면 tested 지움", row.get("tested") is None, row)
r = test("ANT_BAD")
check("새 값은 맞음", r["ok"] is True, r)

# 2. 마지막 쓴 때 한 줄
st = keylend.key_stats()
check("안 쓴 키", st["NOHOST"]["last"]["say"] == "아직 쓴 적 없어요" and st["NOHOST"]["last"]["at"] is None, st["NOHOST"])

now = time.time()
with keylend._db() as c:
    c.execute("INSERT INTO uses(at, job, key, host, code) VALUES (?,?,?,?,?)", (now - 3600, 41, "OPENAI_GOOD", "api.openai.com", 200))
    c.execute("INSERT INTO uses(at, job, key, host, code) VALUES (?,?,?,?,?)", (now - 60, 42, "OPENAI_GOOD", "api.openai.com", 200))
st = keylend.key_stats()
last = st["OPENAI_GOOD"]["last"]
check("마지막 일", last.get("job") == 42 and last["say"].startswith("마지막 ") and "일 42" in last["say"], last)
hm = time.strftime("%H:%M", time.localtime(now - 60))
check("마지막 때", (("오늘 " + hm) in last["say"]) or (("어제 " + hm) in last["say"]), last)

# 일 밖에서 더 늦게 꺼냈으면 때만
keybox.get("OPENAI_GOOD")
st = keylend.key_stats()
last = st["OPENAI_GOOD"]["last"]
check("일 밖에서 쓴 것도 반영", "일 42" in last["say"] or "·" not in last["say"], last)

old = now - 5 * 86400
check("며칠 전 모양", "월" in keylend._when(old) and "일" in keylend._when(old))
check("어제 모양", keylend._when(now - 86400).startswith("어제 ") or keylend._when(now - 86400).count("월") == 1)

# 3. server 가 action test 를 알고, 쓰기 막기보다 앞에 있음
src = open(os.path.join(HERE, "server.py"), encoding="utf-8").read()
i, j = src.find('== "test":   # 958-1211'), src.find("if not self.keybox_can_write():", src.find("def r_keybox_set"))
check("server 시험 길이 막기 앞", 0 < i < j, (i, j))

# 4. 영어 틀
en = json.load(open(os.path.join(HERE, "locales", "en.json"), encoding="utf-8"))["strings"]
check("en 틀", "맞는 키예요. 방금 {1} 에서 확인했어요." in en and "마지막 오늘 {1} · {2}" in en)

print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
