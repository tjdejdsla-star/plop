"""결과를 링크로 시험(238): 잠금·열쇠는 # 뒤에만·경로 빼기·거두기. 중계는 가짜. python3 tests/share238_1211_test.py"""
import json, os, sys, tempfile
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.environ["PLOP_DATA"] = tempfile.mkdtemp(prefix="share238-")
sys.path.insert(0, HERE)
import link  # noqa  vendor 길
import share  # noqa
import linkcrypto as lc  # noqa
from cryptography.hazmat.primitives.ciphers.aead import AESGCM  # noqa
OK, BAD = 0, []
def check(n, c, i=""):
    global OK
    if c: OK += 1
    else: BAD.append(n); print("실패:", n, i)
class St:
    def job(self, j): return {"id": 5, "title": "플롭 사진 정리", "summary": "", "result_text": "## 한 일\n- 사진 **12장** 옮김\n- [보고서](http://x) 만듦\n파일: /Users/someone/plop/a.md\n저장 위치 /Users/someone/Desktop/b.png\n```\nls ~/x\n```", "finished": 1796900000} if j == 5 else None
    def q(self, sql, a): return [{"title": "플롭 사진 정리", "summary": "사진 12장을 날짜별로 옮겼어요."}]
st = St()
c = share.content(st, 5)
check("제목 plop", c["title"] == "plop 사진 정리", c["title"])
txt = json.dumps(c, ensure_ascii=False)
check("집 경로 빠짐", "/Users/" not in txt and "someone" not in txt, txt)
check("파일 줄 빠짐", not any(b["s"].startswith("파일") for b in c["blocks"]))
check("마크다운 뗌", any(b == {"t": "li", "s": "사진 12장 옮김"} for b in c["blocks"]) and any(b == {"t": "li", "s": "보고서 만듦"} for b in c["blocks"]), c["blocks"])
check("머리·코드", any(b["t"] == "h" and b["s"] == "한 일" for b in c["blocks"]) and any(b["t"] == "code" for b in c["blocks"]))
SENT = []
def post(url, body, tok):
    SENT.append((url, body, tok))
    if url.endswith("/put"): return {"ok": True, "id": "A" * 22, "until": 1797000000000}
    return {"ok": True}
r = share.make(st, 5, days=40, post=post, relay=("https://relay.example", "room" * 6 + "ab", "TOK"))
check("맡김", SENT[0][0] == "https://relay.example/v1/share/put" and SENT[0][1]["days"] == 30 and SENT[0][2] == "TOK", SENT[0][1].keys())
check("링크 꼴", r["url"].startswith("https://relay.example/s/" + "A" * 22 + "#") and r["until"] == 1797000000, r)
key = lc.unb64u(r["url"].split("#", 1)[1])
raw = lc.unb64u(SENT[0][1]["c"])
plain = json.loads(AESGCM(key).decrypt(raw[:12], raw[12:], b"plop-share/1"))
check("링크 열쇠로 풀림", plain["title"] == "plop 사진 정리")
check("중계에는 열쇠 안 감", r["url"].split("#", 1)[1] not in json.dumps(SENT))
check("목록", share.listing()["items"][0]["id"] == "A" * 22)
share.stop("A" * 22, post=post, relay=("https://relay.example", "r", "TOK"))
check("거두기", SENT[-1][0].endswith("/v1/share/stop") and share.listing()["items"][0]["live"] is False)
check("파일 600", oct(os.stat(share._path()).st_mode & 0o777) == "0o600")
try:
    share.content(st, 9); check("없는 일", False)
except KeyError:
    check("없는 일", True)
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
