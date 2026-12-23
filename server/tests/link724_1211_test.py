"""바깥 알림 'plop 에서 보기' 주소 시험(724, 12-11). python3 tests/link724_1211_test.py"""
import json
import os
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="link724-")
os.environ["PLOP_DATA"] = TMP
sys.path.insert(0, HERE)
import config  # noqa: E402
import channels  # noqa: E402
from channels.telegram import Telegram  # noqa: E402
from channels.webhook import Webhook  # noqa: E402

OK, BAD = 0, []


def check(n, c, info=""):
    global OK
    if c:
        OK += 1
    else:
        BAD.append(n)
        print("실패:", n, info)


CFG = {}
config.get = lambda: CFG

check("주소 모르면 빈 글", channels.open_url("done:12") == "")
open(os.path.join(TMP, "hosts.txt"), "w").write("# 바깥\nlocalhost\nplop.example.com\n")
check("hosts.txt 첫 바깥 이름", channels.open_url("done:12") == "https://plop.example.com/#open=done:12", channels.open_url("done:12"))
CFG["links"] = {"web": "https://my.plop.app/"}
check("config links.web 먼저", channels.open_url("ask:3") == "https://my.plop.app/#open=ask:3")
CFG["links"] = {"web": "javascript:alert(1)"}
check("이상한 주소는 무시", channels.open_url("ask:3") == "https://plop.example.com/#open=ask:3")
check("이상한 갈 곳은 빈 글", channels.open_url("done:1;rm") == "" and channels.open_url("") == "" and channels.open_url(None) == "")
check("today 같은 이름만", channels.open_url("today").endswith("/#open=today"))

# 텔레그램
sent = []
tg = Telegram("tg", {"chat_id": 1})
tg.api = lambda method, **kw: sent.append(kw)
tg.send("done", "사진 정리", "12장 옮겼어요", {"open": "done:7"})
check("텔레그램 끝 줄", sent[-1]["text"].endswith("\nplop 에서 보기 https://plop.example.com/#open=done:7"), sent[-1])
tg2 = Telegram("tg", {"chat_id": 1, "link": False})
tg2.api = lambda method, **kw: sent.append(kw)
tg2.send("done", "사진 정리", "", {"open": "done:7"})
check("link false 면 끔", "plop 에서 보기" not in sent[-1]["text"], sent[-1])
tg.send("msg", "말", "", {})
check("갈 곳 없으면 안 붙임", "plop 에서 보기" not in sent[-1]["text"])

# 웹훅
GOT = []


class W(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        GOT.append({"h": dict(self.headers), "b": self.rfile.read(n).decode()})
        self.send_response(200)
        self.send_header("Content-Length", "0")
        self.end_headers()


srv = ThreadingHTTPServer(("127.0.0.1", 0), W)
threading.Thread(target=srv.serve_forever, daemon=True).start()
url = "http://127.0.0.1:%d/" % srv.server_address[1]
Webhook("n", {"url": url, "format": "text"}).send("ask", "확인", "허락해 주세요", {"open": "ask:4"})
check("ntfy 글 끝·Click", GOT[-1]["b"].endswith("plop 에서 보기 https://plop.example.com/#open=ask:4") and GOT[-1]["h"].get("Click") == "https://plop.example.com/#open=ask:4", GOT[-1])
Webhook("j", {"url": url}).send("done", "끝", "", {"open": "done:9", "id": 9})
b = json.loads(GOT[-1]["b"])
check("json link 칸", b.get("link") == "https://plop.example.com/#open=done:9" and b.get("id") == 9, b)
Webhook("s", {"url": url, "format": "slack"}).send("done", "끝", "", {"open": "done:9"})
check("slack 글 끝", json.loads(GOT[-1]["b"])["text"].endswith("#open=done:9"))
Webhook("j2", {"url": url}).send("done", "끝", "", {})
check("json 갈 곳 없으면 link 없음", "link" not in json.loads(GOT[-1]["b"]))
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
