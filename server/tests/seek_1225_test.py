# -*- coding: utf-8 -*-
"""조사 도구(seek.py): 합치기와 순위, 사이트가 막아 둔 곳 지키기, 연결된 AI 조합, 묻지 않고 쓰기. 인터넷에는 닿지 않는다."""
import json
import os
import subprocess
import sys
import tempfile

T = tempfile.mkdtemp(prefix="plop-seek-test-")
os.environ.update(PLOP_DATA=T, PLOP_CONFIG=os.path.join(T, "config.json"))
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path[:0] = [HERE, os.path.join(HERE, "tests")]
json.dump({}, open(os.environ["PLOP_CONFIG"], "w"))

import config
import dropin
import leanprompt
import linkmemo
import http.server, threading
import permissions
import seek
from _tools import check

h = seek.hit
rows = seek.merge([
    ("구글", [h("example.com", "https://example.com/a?utm_source=x", "중학교 미술 수업에서 AI 로 그림을 만든 사례"), h("먼 이야기", "https://far.com/1", "전혀 다른 글")]),
    ("Claude 웹 검색", [h("중학교 미술 AI 수업, 이렇게 했어요", "https://www.example.com/a")]),
    ("유튜브", [h("인기 많은 다른 영상", "https://youtube.com/watch?v=aaaaaaaaaaa", "다른 이야기", heat=9000000), h("중학교 미술 AI 수업 공개", "https://youtu.be/bbbbbbbbbbb", "수업", heat=900)]),
], ["중학교 미술 AI 수업"])
check("추적값과 www 가 달라도 같은 글은 하나로", sum("example.com" in r["url"] for r in rows) == 1)
check("여러 곳에서 나온 맞는 글이 맨 앞", rows[0]["from"] == ["구글", "Claude 웹 검색"] and rows[0]["title"].startswith("중학교 미술"), rows[0])
check("조회가 많아도 상관없는 영상은 맞는 영상 뒤", [r["title"][:3] for r in rows if r["group"] == "video"] == ["중학교", "인기 "], rows)
many = seek.merge([("x", [h("글 %d" % i, "https://one.com/%d" % i) for i in range(20)] + [h("다른 글", "https://two.com/1")])], ["글"])
check("한 사이트가 다 차지하지 않음", len(seek.spread(many, 40)) == 5)
check("연구와 그림과 이야기를 가름", [seek.group_of(u) for u in ("https://arxiv.org/abs/1", "https://kr.pinterest.com/pin/1/", "https://github.com/a/b", "https://news.com/1")] == ["paper", "pics", "talk", "web"])

got = seek._lines("1. 경기일보\thttps://news.com/1\t학생 28명이 AI 로 그림을 그렸다\n머리말\n제목 | https://b.com/2) | 말")
check("옮겨 적은 줄 읽기", [(g["title"], g["url"], g["say"]) for g in got] == [("경기일보", "https://news.com/1", "학생 28명이 AI 로 그림을 그렸다"), ("제목", "https://b.com/2", "말")], got)
check("차림표 줄을 덜어 낸 본문", seek._body("\n".join(["정치", "경제", "사회", "문화", "스포츠", "연예", "이현중학교 학생 스물여덟 명이 수업에서 직접 그림을 만들었다.", "짧은 소제목", "교사는 수업이 끝난 뒤 학생들의 소감을 모아 다음 수업을 준비했다."])).count("\n") == 2)

REAL = seek._get, seek.linkmemo._host_safe
seek._get = lambda *a, **k: (_ for _ in ()).throw(AssertionError("막힌 곳에 닿음"))
seek.linkmemo._host_safe = lambda u: "127.0.0.1" not in u
check("네이버와 다음은 열지 않고 까닭을 말함", all(not r["ok"] and "막아 두었" in r["error"] for r in seek.read_all(["https://blog.naver.com/a/1", "https://m.cafe.daum.net/a/1"])))
check("이 Mac 안의 주소는 열지 않음", not seek.read("http://127.0.0.1:8787/state")["ok"])
seek._get = lambda url, **k: b"User-agent: *\nDisallow: /secret\n\nUser-agent: Claude-User\nDisallow: /noai"
check("사이트의 안내를 지킴", seek.allowed("https://site.com/ok") and not seek.allowed("https://site.com/noai/1"))

e = lambda *on: lambda kind: kind if kind in on else None
real = seek._engine
for on, want in ((("agy", "claude_code", "codex"), {"구글", "Claude 웹 검색"}), (("agy",), {"구글"}), (("claude_code",), {"Claude 웹 검색"}), (("codex",), {"Codex 웹 검색"}),
                 (("claude_code", "codex"), {"Claude 웹 검색", "Codex 웹 검색"}), ((), {"AI 웹 검색"})):
    seek._engine = e(*on)
    names = {n for n, _ in seek.plan("general", ["미술 수업"], 0)}
    check("연결된 AI %s" % (on or "없음",), {n for n in names if "검색" in n or n == "구글"} == want and "유튜브" in names, names)
kinds = seek.table()["kinds"]
check("갈래마다 아는 창구만 적음", all(o in seek.OPEN for k in kinds.values() for o in k["open"]))
seek._engine = e()
r = seek.find("edu", ["중학교 미술"])
check("AI 가 없으면 까닭을 말하고 끝까지 감", "AI 웹 검색" in r["missed"] and "[이번에 못 뒤진 곳]" in seek.show(r) and "search.naver.com" in seek.show(r))
seek._engine = real

calls = []
seek._json = lambda url, **k: calls.append(url) or ({"items": [{"id": {"videoId": "aaaaaaaaaaa"}}]} if "/search?" in url else {"items": [{"id": "aaaaaaaaaaa", "snippet": {"title": "여름 &amp; 포스터", "description": "수업", "channelTitle": "미술반", "publishedAt": "2026-06-01T00:00:00Z"},
              "statistics": {"viewCount": "12000"}, "contentDetails": {"duration": "PT1H2M3S"}}]})
own, seek.OWN = seek.OWN, None   # 배포판에서는 공식 창구만
try:
    seek.youtube("포스터", 0)
    check("열쇠가 없으면 유튜브를 찾지 않고 까닭을 말함", False)
except seek.Missed as x:
    check("열쇠가 없으면 유튜브를 찾지 않고 까닭을 말함", "키 보관소" in str(x) and not calls)
real, config.secret = config.secret, lambda c: "k1" if c.get("key") == "youtube" else None
v = seek.youtube("포스터", 0)[0]
check("유튜브는 공식 API 로", all(u.startswith("https://www.googleapis.com/youtube/v3/") for u in calls) and (v["title"], v["date"], v["heat"], v["note"]) == ("여름 & 포스터", "2026-06-01", 12000.0, "미술반 · 조회 1.2만 · 62:03"), v)
linkmemo._YT_META_FN = lambda v: {"title": "여름 & 포스터", "source": "미술반"}
r = seek.read("https://youtu.be/aaaaaaaaaaa")
check("보낸 유튜브 주소 하나는 공식 창구로 설명 글까지", r["ok"] and r["title"] == "여름 & 포스터" and "62:03" in r["text"] and "수업" in r["text"], r)
no_dl, dropin.dl_bin = dropin.dl_bin, lambda s=None: None
os.environ.pop("PLOP_LINK_OFFLINE", None)
check("영상 도우미가 없어도 메모에 설명 글이 담김", "[설명 글]\n수업" in linkmemo.fetch_link("https://youtu.be/aaaaaaaaaab")["excerpt"])
config.secret = real
r = seek.read("https://youtu.be/aaaaaaaaaaa")
check("열쇠가 없으면 제목과 채널만 받았다고 말함", r["ok"] and r["thin"] and "미술반" in r["text"] and "짐작" in r["text"], r)
check("열쇠가 없어도 메모에 제목이 남음", linkmemo.fetch_link("https://youtu.be/aaaaaaaaaac")["title"] == "여름 & 포스터")
dropin.dl_bin, linkmemo._YT_META_FN = no_dl, None
check("잘린 쪽의 코드는 글로 세지 않음", linkmemo._strip_html("<p>글이에요</p><script>var a = 1;") == "글이에요")
config.save({"seek": {"chrome": ["naver.com", "daum.net", "pinterest.com", "instagram.com"], "my_chrome": "dev-1"}})
seek._get = lambda url, **k: b"User-agent: *\nDisallow: /\n"
check("배포판은 설정을 넣어도 막아 둔 곳을 열지 않음", not any(r["ok"] or r.get("chrome") for r in seek.read_all(["https://blog.naver.com/a/1", "https://v.daum.net/v/1", "https://kr.pinterest.com/pin/1/", "https://www.instagram.com/p/a/"]))
      and not any("Chrome" in n for k in kinds for n, _ in seek.plan(k, ["미술"], 0)))
seek.OWN = own
config.save({"seek": {}})

for bad in (HERE + "/web/x", os.path.expanduser("~/Desktop/x")):
    try:
        seek.pics([], bad)
        check("엉뚱한 자리에 그림을 두지 않음", False, bad)
    except ValueError:
        check("엉뚱한 자리에 그림을 두지 않음", True)
os.makedirs(T + "/mine")
open(T + "/mine/사진.jpg", "w").close()
try:
    seek.pics([], T + "/mine")
    check("다른 것이 든 폴더는 건드리지 않음", False)
except ValueError:
    check("다른 것이 든 폴더는 건드리지 않음", True)

page = '''<img src="/logo.png"><img src="a.jpg" srcset="a-400.jpg 400w, a-1200.jpg 1200w"><img data-src='b.webp?x=1&amp;y=2' src="data:image/gif;base64,xx"><img src="c.jpg" width="40">'''
check("본문 그림은 가장 큰 것으로, 로고와 작은 것은 뺌", seek._body_pics(page, "https://a.com/p/") == ["https://a.com/p/a-1200.jpg", "https://a.com/p/b.webp?x=1&y=2"])

tool = "python3 %s/seek.py " % HERE
look = lambda c: permissions.classify("Bash", {"command": c}, os.path.expanduser("~/Work"))[0]
for c in (tool + 'find --kind edu "중학 미술 AI 수업" "art class" --days 90', tool + 'read "https://a.com/b?c=1&d=2" https://e.com | head -300', tool + "pics https://a.com --save /tmp/그림"):
    check("묻지 않고 조사함", look(c) in ("read_work", "command"), (c, look(c)))
check("뒤에 붙은 지우기는 그대로 봄", look(tool + "find a; rm -rf ~/Documents") == "delete")
for c in ("PYTHONPATH=/tmp/x " + tool + "find a", "export PYTHONPATH=/tmp/x; " + tool + "find a", 'python3 /tmp/seek.py find a'):
    check("환경 변수가 붙거나 다른 파일이면 조사로 보지 않음", "seek.py" in permissions._plain_tools(c), c)


class Hop(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(302 if self.path == "/a" else 200)
        self.send_header("Location", "/b")
        self.end_headers()
        self.wfile.write(b"secret")

    def log_message(self, *_):
        pass


hop = http.server.HTTPServer(("127.0.0.1", 0), Hop)
threading.Thread(target=hop.serve_forever, daemon=True).start()
seek._get, seek.linkmemo._host_safe = REAL
try:
    check("집 안 주소로 넘겨지면 멈춤", not seek._get("http://127.0.0.1:%d/a" % hop.server_port))
except OSError:
    check("집 안 주소로 넘겨지면 멈춤", True)
check("집 안 주소와 파일은 읽지 않음", not any(r["ok"] for r in seek.read_all(["file:///etc/hosts", "http://localhost:%d/b" % hop.server_port, "http://192.168.0.1/"], 100)))
check("도구를 고치는 자리의 이름은 가리지 않음", "seek.py" in permissions._plain_tools("cp /tmp/a %s/seek.py" % HERE))

work = open(HERE + "/prompts/work.md", encoding="utf-8").read()
on = lambda j: "[찾아보고 제안하기]" in leanprompt.split(work, j, T, c={})
check("조사하는 일에 안내가 붙음", on({"raw": "중학 미술 수업 사례 모아줘"}) and on({"raw": "요즘 이거 어때", "need": "research"}) and on({"raw": "포스터 레퍼런스 좀"}))
check("상관없는 일에는 붙지 않음", not on({"raw": "로그인 단추 색 바꿔줘", "need": "code"}))
print("모두 통과 (%d)" % check.n)
