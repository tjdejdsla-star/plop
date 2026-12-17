#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""'나를 기억하기'(aboutme.py)와 '링크·파일 던지면 알아서'(dropin.py) 시험. 가짜 AI 로 돈다.  python3 tests/medrop_test.py"""
import base64, io, json, os, re, subprocess, sys, tempfile, time, urllib.request, urllib.error, zipfile
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubmd-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
LOG = tmp + "/ai.log"
ok_n = 0


def shim(name):
    with open("%s/%s" % (tmp, name), "w") as f:
        f.write('#!/bin/sh\nexec "%s" "%s/fake_md.py" "$@"\n' % (sys.executable, HERE))
    os.chmod("%s/%s" % (tmp, name), 0o755)
    return "%s/%s" % (tmp, name)


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


CFG = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "engines": {"claude": {"type": "claude_code", "bin": shim("claude")}, "gemini": {"type": "agy", "bin": shim("agy"), "warm": False}},   # tests1-1210 켜 둔 Gemini(표준 입력)는 가짜가 못 읽음
    "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet", "gemini"], "work": ["claude"]},
    "permissions": {"write_shop": "allow", "write_work": "allow"},
    "drop": {"dl": {"bin": "/nonexistent/yt-dlp"}},   # 진짜 yt-dlp 가 깔린 Mac 에서도 앞 구역은 내려받지 않게
    "memo": {"quiet": False},   # tests1-1210 링크만 던지면 메모로 담는 길(memo-1210)은 memo 시험이 본다. 여기선 바로 답하는 예전 길
}


def write_cfg(cfg):
    json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)


write_cfg(CFG)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1", FAKE_MD_LOG=LOG,
           HUB_CARDS=HERE + "/cards-test.json")
env.pop("HUB_PARALLEL", None)
for _k in ("GEMINI_API_KEY", "GOOGLE_API_KEY"):   # 진짜 열쇠가 있는 Mac 에서도 시험이 진짜 API 를 부르지 않게
    env.pop(_k, None)
    os.environ.pop(_k, None)
TEST_KEY = "test-key-Zq81"
env["HUB_TEST_GEMINI_KEY"] = TEST_KEY
os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_CARDS=HERE + "/cards-test.json")
sys.path.insert(0, HUB)
import aboutme as A   # noqa: E402
import dropin as D    # noqa: E402
import route          # noqa: E402

# ================================================================ 1. 서버 없이: 기억을 다루는 말 알아듣기
print("1. 기억을 다루는 말")
ADD = {"기억해 줘: 날씨는 서울 기준": "날씨는 서울 기준", "기억: 내 생일은 3월 2일": "내 생일은 3월 2일", "날씨는 서울 기준이라고 기억해 줘": "날씨는 서울 기준",
       "날씨는 서울 기준으로 기억해 줘": "날씨는 서울 기준", "내 생일은 3월 2일이야. 기억해 줘": "내 생일은 3월 2일이야", "앞으로 답은 짧게 해 줘": "답은 짧게 해 줘",
       "앞으로는 존댓말로 답해 줘": "존댓말로 답해 줘", "다음부터는 표로 정리해 줘": "표로 정리해 줘", "항상 출처를 붙여 줘": "항상 출처를 붙여 줘",
       "모임 자료는 ~/Work/모임 폴더에 있어 기억해 둬": "모임 자료는 ~/Work/모임 폴더에 있어"}
for t, want in ADD.items():
    check("넣기: " + t, A.command(t) == {"op": "add", "text": want})
for t in ("이제부터 보고서 써 줘", "앞으로 3일 날씨 알려 줘", "앞으로 일주일 식단 짜 줘", "앞으로 어떻게 하면 좋을까?", "늘 고마워", "내일 열쇠 반납 잊지 말기",
          "모임 안내서 만들어 줘", "기억해 줘", "이 영상 기억나?", "그거 기억해?", "지난번 회의 내용 기억해서 정리해 줘", "앞으로의 계획 세워 줘", "응 기억해 줘"):
    check("기억을 다루는 말이 아님: " + t, A.command(t) is None)
check("날짜가 붙은 것은 일정으로", A.command("내일 3시 치과 기억해 줘") == {"op": "mine", "text": "내일 3시 치과"} and A.command("12월 3일 회의 기억해 줘")["op"] == "mine")
check("잊기", A.command("날씨 기준 잊어 줘") == {"op": "forget", "text": "날씨 기준"} and A.command("서울 기준이라는 거 잊어 줘") == {"op": "forget", "text": "서울 기준"}
      and A.command("내 생일은 기억하지 마") == {"op": "forget", "text": "내 생일"} and A.command("3번 잊어 줘") == {"op": "forget", "text": "3번"})
check("방금 것 잊기, 모두 잊기", A.command("방금 거 잊어 줘") == {"op": "forget_last"} and A.command("전부 잊어 줘") == {"op": "forget_all"}
      and A.command("기억한 거 다 지워 줘") == {"op": "forget_all"})
check("보기와 되돌리기", all(A.command(t) == {"op": "list"} for t in ("뭘 기억하고 있어?", "나에 대해 뭐 기억해?", "기억한 거 보여 줘", "기억 목록"))
      and A.command("기억 되돌려 줘") == {"op": "undo"})
check("물어 둔 것이 있을 때만 예·아니오를 받는다", A.command("응 기억해 줘", True) == {"op": "keep"} and A.command("아니", True) == {"op": "drop"} and A.command("아니") is None)
check("비밀번호·열쇠·주민번호·학번은 적지 않는다", all(A.refuse(t) for t in ("현관 비밀번호는 1234", "api key 는 sk-abc", "주민번호 900101-" + "1234567", "30215 김민수는 음악을 잘해",
                                                         "카드 1234 5678 9012 3456")) and A.refuse("날씨는 서울 기준") is None)
check("종류를 짐작한다", [A.kind_of(t) for t in ("날씨는 서울 기준", "답은 짧게", "모임 자료는 ~/Work/모임 에 있어", "나는 디자이너야", "고양이 이름은 두부")] == ["base", "tone", "place", "me", "etc"])
check("글자가 늘어나며 오는 답에서 표시 줄을 가린다", A.hide("답\n[") == "답" and A.hide("답\n[기") == "답" and A.hide("답\n[기억] 하") == "답" and A.hide("답 [기억] 가운데") == "답 [기억] 가운데")


class Mem:
    def __init__(self):
        self.d = {}

    def get(self, k, default=None):
        return json.loads(json.dumps(self.d[k])) if k in self.d else default

    def set(self, k, v):
        self.d[k] = json.loads(json.dumps(v))

    def changed(self):
        pass


print("2. 넣고 바꾸고 빼기")
m = Mem()
check("넣는다", A.add(m, "날씨는 서울 기준")["item"]["kind"] == "base")
check("같은 말은 다시 넣지 않는다", A.add(m, "날씨는  서울 기준.").get("same") is True and len(A.listing(m)["items"]) == 1)
r = A.add(m, "날씨는 부산 기준")
check("한 낱말만 다른 말은 앞의 것을 바꾼다", r.get("replaced", {}).get("text") == "날씨는 서울 기준" and [i["text"] for i in A.listing(m)["items"]] == ["날씨는 부산 기준"])
A.add(m, "답은 짧게")
check("두 낱말짜리는 바꾸지 않고 함께 둔다", A.add(m, "답은 존댓말로").get("replaced") is None and len(A.listing(m)["items"]) == 3)
check("말로 짚어 뺀다", [g["text"] for g in A.forget(m, query="날씨")] == ["날씨는 부산 기준"])
check("여럿이 걸리면 빼지 않는다", A.forget(m, query="답은") == [] and len(A.listing(m)["items"]) == 2)
check("뺀 것만 되돌린다 (바꾸며 밀려난 것은 아님)", [b["text"] for b in A.undo(m)] == ["날씨는 부산 기준"] and A.undo(m) == [])
n = len(A.forget(m, all=True))
check("모두 빼고 한꺼번에 되돌린다", n == 3 and A.listing(m)["items"] == [] and len(A.undo(m)) == 3)
ctx = A.context(m, "오늘 날씨 어때", "talk")
check("이번 말과 겹치는 기억이 맨 위에 온다", ctx.split("\n- ")[1].endswith("날씨는 부산 기준") and "[기억 남기기]" in ctx)
check("일에는 기억만 주고 적는 법은 주지 않는다", "[기억해 둔 것]" in A.context(m, "보고서", "work", learn=False) and "[기억 남기기]" not in A.context(m, "보고서", "work", learn=False))
shown, notes = A.learn(m, "답입니다.\n\n[기억] 고양이 이름은 두부\n[기억] 현관 비밀번호는 1234")
check("답에서 표시 줄을 떼어 적고, 비밀번호는 버린다", shown == "답입니다." and len(notes) == 1 and "고양이 이름은 두부" in notes[0]
      and not any("1234" in i["text"] for i in A.listing(m)["items"]))
for k in range(70):
    A.add(m, "시험%d 기억" % k)
check("정해 둔 수(60)를 넘지 않는다", len(A.listing(m)["items"]) == 60)
check("건네는 양은 정해져 있다", len(A.context(m, "", "talk")) < 2600)

# ================================================================ 3. 던진 것 알아보기
print("3. 던진 것 알아보기")
YT = "https://youtu.be/dQw4w9WgXcQ"
check("유튜브 주소의 여러 모양", all(D.classify(u)["type"] == "youtube" and D.classify(u)["id"] == "dQw4w9WgXcQ" for u in (
    YT, "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=90s", "https://m.youtube.com/watch?feature=share&v=dQw4w9WgXcQ", "https://youtube.com/shorts/dQw4w9WgXcQ",
    "https://www.youtube.com/live/dQw4w9WgXcQ?si=abc")) and D.classify("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=90s")["at"] == 90)
check("그 밖의 주소", [D.classify(u)["type"] for u in ("https://a.kr/x.pdf?dl=1", "https://a.kr/p.PNG", "https://docs.google.com/document/d/1", "https://news.kr/a/1", "https://a.kr/v.mp4")]
      == ["pdf", "image", "gdoc", "web", "media"])
for t in (YT, YT + " 이거 봐줘", "이 영상 요약해줘 " + YT, YT + "\n" + "https://news.kr/a/1", "이 글 좀 읽어 줘 https://news.kr/a/1.", "(https://news.kr/a/1)"):
    d = D.look(t)
    check("던진 것으로 본다: " + t.replace("\n", " "), d is not None and d["bare"])
check("주소 끝의 마침표와 괄호는 뗀다", D.look("(https://news.kr/a/1).")["items"][0]["url"] == "https://news.kr/a/1")
for t in (YT + " 이 영상 보고 안내서 만들어 줘", YT + " 여기서 말하는 세 가지가 뭐야?", "이 기사랑 지난주 회의록 비교해서 표로 정리해 줘 https://news.kr/a/1", YT + " 왜 이렇게 인기가 많아?"):
    d = D.look(t)
    check("던진 것이 아니다(말이 따로 있다): " + t, d is not None and not d["bare"])
check("주소도 파일도 없으면 아무것도 아니다", D.look("오늘 날씨 어때") is None)
att = D.ATT_MARK + "- 사진: /w/첨부/1.png\n- 음성: /w/첨부/2.m4a\n  받아쓴 글: 없음 (…)\n- 문서: /w/첨부/3.docx\n  뽑은 글: /w/첨부/3.docx.txt (약 120자)\n(사진은 …)"
d = D.look(D.DEFAULT_TEXT, att)
check("글 없이 첨부만 보낸 것", d["bare"] and [i["type"] for i in d["items"]] == ["photo", "audio", "doc"] and d["items"][1]["heard"] is False and d["items"][2]["text"] == "/w/첨부/3.docx.txt")
r = D.req(D.look(YT), YT)
check("유튜브는 소리와 화면을 받을 수 있는 AI 가 필요하다", r["hear"] and r["see"] and r["web"] and r["kind"] == "longread")
r = D.req(D.look("https://news.kr/a/1"), "x")
check("웹 글은 인터넷만 필요하다", r["web"] and not r["hear"] and not r["see"])
check("보통 물음에도 유튜브가 있으면 영상을 받을 AI 로", D.need(YT + " 왜 인기야?", route.request("x", role="talk"))["hear"] is True
      and D.need("왜 인기야?", route.request("x", role="talk"))["hear"] is False)
tpl = open(HUB + "/prompts/drop.md", encoding="utf-8").read()
s1, s2 = D.system(D.look(YT), tpl, {"hear": True}), D.system(D.look(YT + "&t=75"), tpl, {"hear": False})
check("볼 수 있는 AI 에게는 직접 보라고, 못 보는 AI 에게는 못 봤다고 밝히라고 한다", "영상을 직접 보고" in s1 and "직접 받을 수 없다" not in s1 and "직접 받을 수 없다" in s2 and "{" not in s1)
check("주소가 가리키는 시각을 알려 준다", "1:15 부터" in s2)
check("영상은 더 오래 기다린다", D.timeout(D.look(YT), 180) == 420 and D.timeout(D.look("https://news.kr/a"), 180) == 240 and D.timeout(None, 180) == 180)

print("4. 문서에서 글 뽑기")


def zipped(files):
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w") as z:
        for k, v in files.items():
            z.writestr(k, v)
    return b.getvalue()


DOCX = zipped({"word/document.xml": "<w:document><w:body><w:p><w:r><w:t>안내문</w:t></w:r></w:p><w:p><w:r><w:t>12월 5일까지 &amp; 회신</w:t></w:r></w:p></w:body></w:document>"})
PPTX = zipped({"ppt/slides/slide2.xml": "<p:sld><a:t>둘째 장</a:t></p:sld>", "ppt/slides/slide1.xml": "<p:sld><a:t>첫째 장</a:t><a:t>부제</a:t></p:sld>"})
XLSX = zipped({"xl/sharedStrings.xml": "<sst><si><t>이름</t></si><si><t>점수</t></si></sst>",
               "xl/worksheets/sheet1.xml": '<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>가</t></is></c><c r="B2"><v>95</v></c></row></sheetData></worksheet>'})
HWPX = zipped({"Contents/section0.xml": '<hs:sec><hp:p><hp:run><hp:t>공문 제목</hp:t></hp:run></hp:p><hp:p><hp:run><hp:t charPrIDRef="1">본문 한 줄</hp:t></hp:run></hp:p></hs:sec>'})
docs = tmp + "/docs"
os.makedirs(docs)
for name, raw in (("a.docx", DOCX), ("b.pptx", PPTX), ("c.xlsx", XLSX), ("d.hwpx", HWPX), ("e.txt", "한글 글".encode("cp949")), ("f.docx", "zip 이 아님".encode()), ("g.pdf", b"%PDF-1.4")):
    open(docs + "/" + name, "wb").write(raw)
check("워드", D.extract(docs + "/a.docx") == "안내문\n12월 5일까지 & 회신")
check("파워포인트는 장 순서대로", D.extract(docs + "/b.pptx") == "[슬라이드 1]\n첫째 장\n부제\n\n[슬라이드 2]\n둘째 장")
check("엑셀", D.extract(docs + "/c.xlsx") == "[시트 1]\n이름\t점수\n가\t95")
check("한글(hwpx)", D.extract(docs + "/d.hwpx") == "공문 제목\n본문 한 줄")
check("옛 방식으로 적힌 글 파일", D.extract(docs + "/e.txt") == "한글 글")
check("깨진 파일과 pdf 는 빈 글", D.extract(docs + "/f.docx") == "" and D.extract(docs + "/g.pdf") == "")
line = D.doc_line(docs + "/a.docx")
check("뽑은 글을 옆에 두고 자리를 알려 준다", (docs + "/a.docx.txt") in line and open(docs + "/a.docx.txt", encoding="utf-8").read().startswith("안내문"))
check("못 뽑으면 못 뽑았다고 적는다", "뽑은 글: 없음" in D.doc_line(docs + "/f.docx") and "직접 열어 읽는다" in D.doc_line(docs + "/g.pdf"))
check("받는 문서 종류", D.doc_kind({"type": "application/pdf"}) == ("문서", ".pdf") and D.doc_kind({"type": "application/octet-stream", "name": "공문.HWPX"}) == ("문서", ".hwpx")
      and D.doc_kind({"type": "text/html", "name": "a.txt"}) is None and D.doc_kind({"type": "application/octet-stream", "name": "a.exe"}) is None)


# ================================================================ 서버에서
def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.15)
    return None


def cap(text, **kw):
    c, d = call("/capture", dict({"text": text}, **kw))
    assert c == 200, d
    return d


def talk(rid, sec=25):
    """답 하나가 다 올 때까지 기다려 돌려준다."""
    return wait_for(lambda: next((t for t in call("/state")[1]["talk"] if t["id"] == rid and t["done"]), None), sec)


def said(text, **kw):
    d = cap(text, **kw)
    return d, talk(d["talk"]["reply_id"])


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def done(jid, sec=60):
    return wait_for(lambda: (lambda j: j if j["status"] in ("done", "failed", "canceled") else None)(job(jid)), sec)


def logs(role=None, who=None):
    try:
        rows = [json.loads(l) for l in open(LOG, encoding="utf-8")]
    except OSError:
        rows = []
    rows = [r for r in rows if "--max-turns" not in r["args"]]   # 다른 기능이 AI 가 살아 있는지 한 줄로 떠보는 것은 세지 않는다
    rows = [r for r in rows if str(r.get("prompt") or "").strip() != "/usage"]   # tests1-1210 사용량 받기(5분마다 /usage)도 세지 않는다
    return [r for r in rows if (role is None or r["role"] == role) and (who is None or r["who"] == who)]


def me():
    return call("/me")[1]


import shutil  # noqa: E402
shutil.rmtree(tmp + "/data/memory", ignore_errors=True)   # memsheet-1210 서버 없이 쓴 나.md 가 서버 시험의 새 DB 에 섞이지 않게
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("5. 말로 기억시키기 (AI 를 거치지 않는다)")
    d, t = said("기억해 줘: 날씨는 서울 기준")
    check("바로 적고 대화에 알린다", d.get("me") == "add" and d["parts"] == [] and t["text"] == "기억해 둘게요: 날씨는 서울 기준")
    check("AI 를 부르지 않았다", logs() == [])
    check("목록과 상태에 보인다", [i["text"] for i in me()["items"]] == ["날씨는 서울 기준"] and me()["items"][0]["src"] == "said" and call("/state")[1]["me"]["n"] == 1)
    d, t = said("뭘 기억하고 있어?")
    check("무엇을 기억하는지 바로 답한다", "1. 날씨는 서울 기준" in t["text"] and logs() == [])
    d, t = said("내일 3시 치과 기억해 줘")
    check("날짜가 붙은 것은 일정에 적는다", d["schedule"][0]["event"]["title"] == "치과" and "일정에 적었어요" in t["text"] and len(me()["items"]) == 1
          and any("치과" in x["title"] for x in call("/state")[1]["schedule"]))

    print("6. 답하고 일할 때 기억을 함께 건넨다")
    d, t = said("오늘 날씨 어때?")
    got = logs("talk")[-1]
    check("답하는 AI 가 기억을 받는다", t["text"].endswith(("답: 기억 있음", "답: 기억 있어요")) and "- (1) 날씨는 서울 기준" in got["system"] and "[기억 남기기]" in got["system"])
    d, t = said("나는 디자이너야")
    check("대화에서 알아챈 사정을 적고, 표시 줄은 답에 보이지 않는다", "[기억]" not in t["text"] and t["text"].startswith("반갑습니다, 선생님.")
          and "기억해 둘게요: 디자이너다" in t["text"])
    check("알아챈 것으로 적힌다", [(i["text"], i["src"]) for i in me()["items"]][0] == ("디자이너다", "noticed"))
    d, t = said("부산으로 이사했어")
    check("AI 가 번호를 짚어 앞의 기억을 바꾼다", "기억을 바꿨어요: 날씨는 부산 기준" in t["text"] and sorted(i["text"] for i in me()["items"]) == ["날씨는 부산 기준", "디자이너다"])
    d, t = said("우리 집 비번 알려 줄게")
    check("AI 가 비밀번호를 적으려 해도 적지 않는다", "1234" not in t["text"] and len(me()["items"]) == 2)
    d = cap("보고서 초안 써 줘")
    j = done(d["parts"][0]["id"])
    w = logs("work")[-1]
    check("일을 맡은 AI 도 기억을 받는다 (적는 법은 받지 않는다)", j["status"] == "done" and "기억 2줄 받음" in j["result_text"] and "[기억 남기기]" not in w["prompt"]
          and w["prompt"].index("[기억해 둔 것]") < (w["prompt"].index("[지금 함께") if "[지금 함께" in w["prompt"] else len(w["prompt"])))
    d = cap("회의록 정리해 줘\n앞으로 보고서는 표로 정리해 줘")
    check("일 사이에 섞인 기억할 말은 일로 돌리지 않는다", len(d["parts"]) == 1 and "회의록" in d["parts"][0]["raw"] and "보고서는 표로 정리해 줘" in [i["text"] for i in me()["items"]])
    done(d["parts"][0]["id"])
    check("나누는 AI 에게는 일만 간다", "표로" not in logs("plan")[-1]["prompt"])

    print("7. 잊기와 되돌리기, 설정 화면용 주소")
    d, t = said("방금 거 잊어 줘")
    check("방금 것을 잊는다", t["text"] == "잊었어요: 보고서는 표로 정리해 줘" and len(me()["items"]) == 2 and me()["undo"] == 1)
    d, t = said("기억 되돌려 줘")
    check("되돌린다", t["text"].startswith("되돌렸어요") and len(me()["items"]) == 3)
    c, r = call("/me", {"text": "현관 비밀번호는 1234"})
    check("화면에서도 비밀번호는 못 적는다", c == 400 and "기억하지 않아요" in r["error"])
    c, r = call("/me", {"text": "모임 자료는 ~/Work/모임 폴더에 있어"})
    iid = r["item"]["id"]
    check("화면에서 넣는다", c == 200 and r["item"]["src"] == "screen" and r["item"]["kind"] == "place")
    c, r = call("/me/%d" % iid, {"pin": True, "text": "모임 자료는 ~/Work/모임자료 폴더에 있어"})
    check("고치고 고정한다 (고정한 것이 맨 위)", c == 200 and r["item"].get("pin") is True and me()["items"][0]["id"] == iid)
    check("없는 번호는 404", call("/me/9999", {"pin": True})[0] == 404 and call("/me/9999/forget", {})[0] == 404)
    c, r = call("/me/%d/forget" % iid, {})
    check("하나 지우고 되돌린다", c == 200 and len(me()["items"]) == 3 and len(call("/me/undo", {})[1]["back"]) == 1 and len(me()["items"]) == 4)
    check("모두 지우기는 all:true 가 있어야", call("/me/forget", {})[0] == 400)
    c, r = call("/me/settings", {"learn": "ask"})
    check("알아챈 것을 먼저 물어보게 바꾼다", c == 200 and r["learn"] == "ask" and call("/me/settings", {"learn": "x"})[0] == 400)
    time.sleep(2.2)
    d, t = said("나 고양이 키워")
    mb = me()["maybe"]
    check("적지 않고 물어본다", "기억해 둘까요: 고양이를 키운다" in t["text"] and len(mb) == 1 and len(me()["items"]) == 4 and call("/state")[1]["me"]["maybe"] == 1)
    d, t = said("응 기억해 줘")
    check("그러라고 하면 적는다", "기억해 둘게요: 고양이를 키운다" in t["text"] and me()["maybe"] == [] and len(me()["items"]) == 5)
    said("나 고양이 키워 2")
    c, r = call("/me/maybe/%d" % me()["maybe"][0]["id"], {"keep": False}) if me()["maybe"] else (200, {})
    check("이미 기억한 것은 다시 묻지 않는다", me()["maybe"] == [] and len(me()["items"]) == 5)
    call("/me/settings", {"learn": "off"})
    time.sleep(2.2)
    A.forget  # (서버 쪽 기억은 주소로만 다룬다)
    gone = [i for i in me()["items"] if i["text"] == "고양이를 키운다"][0]["id"]
    call("/me/%d/forget" % gone, {})
    d, t = said("나 고양이 키워 3")
    check("알아채기를 끄면 표시 줄만 떼고 적지 않는다", t["text"] == "귀엽겠네요." and len(me()["items"]) == 4 and "[기억 남기기]" not in logs("talk")[-1]["system"])
    call("/me/settings", {"on": False, "learn": "auto"})
    time.sleep(2.2)
    d, t = said("오늘 날씨 어때? 2")
    d2, t2 = said("기억해 줘: 커피는 아메리카노")
    check("기억하기를 끄면 건네지도 적지도 않는다", t["text"].endswith(("답: 기억 없음", "답: 기억 없어요")) and "꺼져 있어요" in t2["text"] and len(me()["items"]) == 4)
    call("/me/settings", {"on": True})
    time.sleep(2.2)

    print("8. 주소를 던지면 알아서")
    n_jobs = len(call("/state")[1]["jobs"]) + len(call("/state")[1]["done"])
    d, t = said(YT)
    got = logs("talk")[-1]
    check("유튜브는 영상을 볼 수 있는 AI 가 답한다", d.get("drop") == ["youtube"] and d["parts"] == [] and t.get("engine") == "gemini" and "제미나이가 직접 열어 봄: 유튜브 영상 " + YT in t["text"])
    check("직접 보라는 안내와 기억을 함께 받는다", got["who"] == "gemini" and "[던진 것 처리 안내]" in got["system"] and "영상을 직접 보고" in got["system"] and "[기억해 둔 것]" in got["system"]
          and "[일로 넘김]` 을 쓰지 말고 답한다" in got["system"])
    check("왜 이 AI 인지 남는다", "음성" in (t.get("why") or "") or "Gemini" in (t.get("why") or ""))
    d, t = said("https://news.kr/a/1 요약해줘")
    check("웹 글도 일로 올리지 않고 바로 답한다", d.get("drop") == ["web"] and "직접 열어 봄: 웹 글 https://news.kr/a/1" in t["text"]
          and len(call("/state")[1]["jobs"]) + len(call("/state")[1]["done"]) == n_jobs)
    d, t = said(YT + " 여기서 말하는 세 가지가 뭐야?")
    check("말이 붙은 물음도 유튜브면 영상을 볼 수 있는 AI 가 답한다", "drop" not in d and t.get("engine") == "gemini")
    d = cap(YT, mode="task")
    check("일로 하라고 정해 보내면 일로 간다", "drop" not in d and len(d["parts"]) == 1)
    done(d["parts"][0]["id"])

    print("9. 영상을 못 보는 AI 가 일을 맡으면, 볼 수 있는 AI 가 먼저 본다")
    for p in os.listdir(tmp + "/data/drops") if os.path.isdir(tmp + "/data/drops") else []:
        os.remove(tmp + "/data/drops/" + p)
    n_watch = len(logs("watch"))
    d = cap(YT + " 이 영상 보고 안내서 만들어 줘")
    j = done(d["parts"][0]["id"])
    w = logs("work")[-1]
    check("영상 내용이 주문에 붙는다", j["status"] == "done" and "영상 내용 받음" in j["result_text"] and "[영상 내용 - Gemini 이(가) 직접 보고 적은 것] " + YT in w["prompt"]
          and "빨강과 파랑을 섞는다" in w["prompt"])
    check("본 것이 기록에 남는다", len(logs("watch")) == n_watch + 1 and any(r["kind"] == "watch" and r["engine"] == "gemini" for r in j["runs"])
          and os.path.isfile(tmp + "/data/drops/yt-dQw4w9WgXcQ.md"))
    d = cap("https://www.youtube.com/watch?v=dQw4w9WgXcQ 이 영상으로 퀴즈 만들어 줘")
    j = done(d["parts"][0]["id"])
    check("같은 영상은 다시 보지 않는다", "영상 내용 받음" in j["result_text"] and len(logs("watch")) == n_watch + 1 and "앞서 다른 AI 이(가) 직접 보고 적은 것" in logs("work")[-1]["prompt"])
    d = cap("https://youtu.be/nowatch0000 이 영상 보고 안내서 만들어 줘")
    j = done(d["parts"][0]["id"])
    check("못 본 영상은 못 봤다고 밝히게 한다", "영상은 못 봄" in j["result_text"] and not os.path.isfile(tmp + "/data/drops/yt-nowatch0000.md"))

    print("10. 파일을 던지면 알아서")
    b64 = lambda raw: base64.b64encode(raw).decode()
    c, d = call("/capture", {"files": [{"type": "application/vnd.openxmlformats-officedocument.wordprocessingml.document", "data": b64(DOCX)}]})
    t = talk(d["talk"]["reply_id"])
    got = logs("talk")[-1]
    side = [w for w in got["system"].split() if w.endswith(".docx.txt")]
    check("문서만 보내도 열어 보고 답한다", c == 200 and d.get("drop") == ["doc"] and d.get("files") == 1 and "직접 열어 봄: 문서 " in t["text"])
    check("뽑은 글의 자리가 AI 에게 간다", len(side) >= 1 and open(side[0], encoding="utf-8").read().startswith("안내문") and "글만 뽑아 둔 파일이 있다" in got["system"])
    c, d = call("/capture", {"files": [{"type": "application/octet-stream", "name": "공문.hwpx", "data": b64(HWPX)}, {"type": "image/png", "data": b64(b"\x89PNG\r\n\x1a\n" + b"0" * 64)}]})
    t = talk(d["talk"]["reply_id"])
    check("한글 파일과 사진을 함께 던진다", c == 200 and d.get("drop") == ["doc", "photo"] and "여러 개를 던졌으니" in logs("talk")[-1]["system"])
    check("받지 않는 종류는 그대로 막는다", call("/capture", {"files": [{"type": "text/html", "data": b64(b"<html>")}]})[0] == 415
          and call("/capture", {"files": [{"type": "application/octet-stream", "name": "a.exe", "data": b64(b"MZ")}]})[0] == 415)
    c, d = call("/capture", {"text": "이 공문 보고 회신 초안 써 줘", "files": [{"type": "application/octet-stream", "name": "공문.hwpx", "data": b64(HWPX)}]})
    j = done(d["parts"][0]["id"])
    check("말이 붙은 문서는 일로 가고, 뽑은 글의 자리가 일에 붙는다", "drop" not in d and j["status"] == "done" and ".hwpx.txt" in logs("work")[-1]["prompt"])

    print("11. 영상을 볼 수 있는 AI 가 없을 때")
    cfg = json.loads(json.dumps(CFG))
    cfg["roles"]["talk"] = ["claude:sonnet"]
    cfg["me"] = {"on": True, "learn": "auto"}
    write_cfg(cfg)
    time.sleep(2.5)
    call("/talk/new", {})
    for p in os.listdir(tmp + "/data/drops"):   # 9 에서 보관한 것이 있으면 그것으로 답하므로, 보관 없이 시험한다
        os.remove(tmp + "/data/drops/" + p)
    d, t = said(YT + " 이거 뭐야")
    check("못 봤다고 밝히고 답한다", d.get("drop") == ["youtube"] and t.get("engine") == "claude" and t["text"].startswith("영상을 직접 보지는 못했고")
          and "직접 받을 수 없다" in logs("talk")[-1]["system"])
    cfg["drop"] = {"on": False, "dl": {"bin": "/nonexistent/yt-dlp"}}
    write_cfg(cfg)
    time.sleep(2.5)
    d = cap("https://news.kr/a/2")
    check("던지기를 끄면 예전 길로 간다", "drop" not in d)

    print("12. 유튜브를 Gemini API 로 직접 보기 (가짜 API)")
    import http.server, threading
    API_HITS = []

    class FakeGemini(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
            API_HITS.append({"path": self.path, "key": self.headers.get("x-goog-api-key"), "body": body})
            fd = body["contents"][0]["parts"][0]["file_data"]
            if "/v1beta/" in self.path and self.headers.get("x-goog-api-key", "").startswith("AQ."):
                out, code = {"error": {"message": "API key not valid. Please pass a valid API key."}}, 400
            elif "/publishers/google/" in self.path and fd.get("mime_type") != "video/*":
                out, code = {"error": {"message": "mime type needed"}}, 400
            elif "gemini-flash-latest" in self.path:
                out, code = {"error": {"message": "not found"}}, 404
            else:
                uri = body["contents"][0]["parts"][0]["file_data"]["file_uri"]
                text = "못 봄: 비공개 영상" if "blocked0000" in uri else ("제목 · 시험 채널 · 0:19\n요지: 코끼리 앞에서 말한다\n흐름:\n0:05 코끼리 코가 길다고 말함\n"
                                                                     "화면에만 나오는 것: 코끼리 우리\n숫자·이름·인용: 없음\n못 본 부분: 없음")
                out, code = {"candidates": [{"content": {"parts": [{"text": text}]}}], "usageMetadata": {"promptTokenCount": 5000, "candidatesTokenCount": 80}}, 200
            raw = json.dumps(out).encode()
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

    api_srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT + 1), FakeGemini)
    threading.Thread(target=api_srv.serve_forever, daemon=True).start()
    cfg["drop"] = {"on": True, "youtube": "api", "dl": {"bin": "/nonexistent/yt-dlp"}, "api": {"key_env": "HUB_TEST_GEMINI_KEY", "base_url": "http://127.0.0.1:%d/v1beta" % (PORT + 1)}}
    write_cfg(cfg)
    time.sleep(2.5)
    call("/talk/new", {})
    n_cli_watch = len(logs("watch"))
    YT3 = "https://www.youtube.com/watch?v=jNQXAC9IVRw&list=PLsecret"
    d, t = said(YT3 + " 이거 뭐야")
    sysm = logs("talk")[-1]["system"]
    check("영상을 못 보는 AI 가 답해도, API 가 본 내용이 답하는 AI 에게 간다", d.get("drop") == ["youtube"] and t.get("engine") == "claude"
          and "[영상 내용 시작]" in sysm and "0:05 코끼리 코가 길다고 말함" in sysm and "Gemini(API) 가 직접 보고 적은" in sysm and "직접 받을 수 없다. 그 주소의" not in sysm)
    hit = API_HITS[-1]
    sent = json.dumps(hit["body"], ensure_ascii=False)
    check("이름이 없는 모델은 다음 모델로 넘어간다", len(API_HITS) == 2 and "gemini-flash-latest" in API_HITS[0]["path"] and "/models/gemini-2.5-flash:generateContent" in hit["path"])
    check("보내는 것은 유튜브 주소와 보는 방법뿐이다", hit["key"] == TEST_KEY and hit["body"]["contents"][0]["parts"][0]["file_data"]["file_uri"] == "https://www.youtube.com/watch?v=jNQXAC9IVRw"
          and "이거 뭐야" not in sent and "PLsecret" not in sent and "시험 사용자" not in sent and "날씨" not in sent and "화면에만 나오는 것" in sent)
    check("본 것은 보관되고 AI 프로그램은 부르지 않았다", os.path.isfile(tmp + "/data/drops/yt-jNQXAC9IVRw.md") and len(logs("watch")) == n_cli_watch)
    d, t = said("https://youtu.be/jNQXAC9IVRw 요약")
    check("같은 영상은 다시 보내지 않는다", len(API_HITS) == 2 and "앞서 다른 AI" in logs("talk")[-1]["system"])
    d = cap("https://youtu.be/jNQXAC9IVRx 이 영상 보고 안내서 만들어 줘")
    j = done(d["parts"][0]["id"])
    w = logs("work")[-1]
    check("일을 맡은 AI 에게도 API 가 본 내용이 붙고 기록에 남는다", j["status"] == "done" and "[영상 내용 - Gemini(API) 이(가) 직접 보고 적은 것]" in w["prompt"]
          and any(r["kind"] == "watch" and r["engine"] == "gemini_api" for r in j["runs"]) and len(logs("watch")) == n_cli_watch)
    d = cap("https://youtu.be/blocked0000 이 영상 보고 안내서 만들어 줘")
    j = done(d["parts"][0]["id"])
    check("API 가 못 본 영상은 못 봤다고 밝히게 한다", "직접 볼 수 있는 AI 가 없거나 보지 못했다" in logs("work")[-1]["prompt"] and not os.path.isfile(tmp + "/data/drops/yt-blocked0000.md"))
    leaked = []
    for root, _, files in os.walk(tmp + "/data"):
        for f in files:
            try:
                if TEST_KEY in open(os.path.join(root, f), encoding="utf-8", errors="ignore").read():
                    leaked.append(f)
            except OSError:
                pass
    check("열쇠는 어디에도 적히지 않는다", leaked == [] and TEST_KEY not in open(LOG, encoding="utf-8").read())
    n = len(API_HITS)
    cfg["drop"] = {"on": True, "youtube": "engine", "api": cfg["drop"]["api"], "dl": {"bin": "/nonexistent/yt-dlp"}}
    write_cfg(cfg)
    time.sleep(2.5)
    d, t = said("https://youtu.be/Zz9Yy8Xx7Ww")
    check("youtube 를 engine 으로 두면 API 를 쓰지 않는다", len(API_HITS) == n and "직접 받을 수 없다" in logs("talk")[-1]["system"])
    os.environ["HUB_TEST_AQ_KEY"] = "AQ.test-express"
    n = len(API_HITS)
    r = D.api_watch(D.classify("https://youtu.be/jNQXAC9IVRw"), s={"on": True, "watch": True, "timeout": 30, "youtube": "api",
                    "api": {"key_env": "HUB_TEST_AQ_KEY", "model": "gemini-2.5-flash", "base_url": "http://127.0.0.1:%d/v1beta" % (PORT + 1),
                            "vertex_base": "http://127.0.0.1:%d/v1/publishers/google" % (PORT + 1)}})
    check("열쇠가 안 맞는다고 하면 Vertex 익스프레스 쪽으로 한 번 더 간다", r["ok"] and "0:05" in r["text"] and len(API_HITS) == n + 2
          and "/publishers/google/models/gemini-2.5-flash:generateContent" in API_HITS[-1]["path"])
    api_srv.shutdown()

    print("13. 유튜브를 내려받아 보고 바로 지우기 (가짜 yt-dlp)")
    ytd = tmp + "/yt-dlp"
    with open(ytd, "w") as f:
        f.write("""#!%s
import sys, os
a = sys.argv[1:]
open(%r, "a").write(" ".join(a) + "\\n")
url = a[-1]
if "nodl0000000" in url:
    sys.stderr.write("ERROR: Video unavailable\\n"); sys.exit(1)
if "--print" in a:
    print("%%d\\tMe at the zoo\\tjawed" %% (7200 if "longvid0000" in url else 19)); sys.exit(0)
out = a[a.index("-o") + 1].replace("%%(ext)s", "mp4")
open(out, "wb").write(b"FAKEMP4!" + b"0" * 100)
""" % (sys.executable, tmp + "/ytdlp.log"))
    os.chmod(ytd, 0o755)
    cfg["roles"]["talk"] = ["claude:sonnet"]
    cfg["drop"] = {"on": True, "dl": {"bin": ytd}, "api": {"key_env": "HUB_TEST_GEMINI_KEY", "base_url": "http://127.0.0.1:1/v1beta"}}
    write_cfg(cfg)
    time.sleep(2.5)
    call("/talk/new", {})
    n_api, n_watch = len(API_HITS), len(logs("watch"))
    d, t = said("https://www.youtube.com/watch?v=dlwatch0001&list=PLx 이거 뭐야")
    sysm = logs("talk")[-1]["system"]
    w = logs("watch")[-1]
    path = re.search(r"내려받아 두었다: 화면 (\S+?); 소리 (\S+)", w["prompt"]).group(1)
    check("영상을 내려받아 볼 수 있는 AI 가 파일로 보고, 그 내용으로 답한다", d.get("drop") == ["youtube"] and t.get("engine") == "claude"
          and len(logs("watch")) == n_watch + 1 and "0:12 코가 길다고 말한다" in sysm and ("Gemini 가 직접 보고 적은" in sysm or "앞서 다른 AI 가 직접 보고 적은" in sysm))   # tests-1210 메모가 같은 링크를 먼저 보고 보관하면 '앞서 다른 AI'
    check("내려받은 영상은 바로 지운다", not os.path.exists(path) and not os.listdir(tmp + "/data/drops/tmp"))
    yl = open(tmp + "/ytdlp.log").read()
    check("유튜브가 알려 준 제목·채널·길이를 함께 넘긴다", "제목 Me at the zoo · 채널 jawed · 길이 0:19" in w["prompt"])
    check("화면과 소리를 따로 받는다", yl.count("watch?v=dlwatch0001") == 3 and "-f bv[" in yl and "-f ba[" in yl)
    check("목록값 없이 영상 주소만 받고, API 는 쓰지 않는다", "list=PLx" not in yl and "watch?v=dlwatch0001" in yl and "--no-playlist" in yl and len(API_HITS) == n_api)
    check("본 것은 보관된다", os.path.isfile(tmp + "/data/drops/yt-dlwatch0001.md"))
    d = cap("https://youtu.be/longvid0000 이 영상 보고 안내서 만들어 줘")
    j = done(d["parts"][0]["id"])
    check("너무 긴 영상은 받지 않고 못 봤다고 밝힌다", "직접 볼 수 있는 AI 가 없거나 보지 못했다" in logs("work")[-1]["prompt"] and "-o" not in open(tmp + "/ytdlp.log").read().splitlines()[-1])
    d = cap("https://youtu.be/nodl0000000 이 영상 보고 안내서 만들어 줘")
    j = done(d["parts"][0]["id"])
    check("받지 못한 영상도 못 봤다고 밝힌다", "직접 볼 수 있는 AI 가 없거나 보지 못했다" in logs("work")[-1]["prompt"] and not os.listdir(tmp + "/data/drops/tmp"))
    d = cap("https://youtu.be/dlwatch0002 이 영상 보고 안내서 만들어 줘")
    j = done(d["parts"][0]["id"])
    check("일을 맡은 AI 에게도 파일로 본 내용이 붙고 기록에 남는다", j["status"] == "done" and "[영상 내용 - Gemini 이(가) 직접 보고 적은 것]" in logs("work")[-1]["prompt"]
          and "0:03 코끼리 앞에 선다" in logs("work")[-1]["prompt"] and any(r["kind"] == "watch" and r["engine"] == "gemini" for r in j["runs"]))
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()

print("\n모두 통과 (%d개)" % ok_n)
