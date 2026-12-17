#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plop-486 시험: 글(md) 결과를 '화면'으로 열었을 때 아이폰 보기 창에 날 글이 한 덩어리로 뭉치던 것.
  1. GET /done/<일>/show/<n> 이 글(md·txt)이면 다듬은 한 장(html)을 낸다(?raw=1 은 날 글, csv·html 은 그대로).
  2. 확인 부탁 카드의 볼 것은 자리 번호가 바뀌어도(같은 일을 다시 돌림) 담아 둔 파일로, 옛 부탁은 지금 파일 종류로.
임시 DB·임시 폴더로만 돈다(서버를 켜지 않고 AI 도 부르지 않음). python3 tests/show_doc_486_test.py"""
import json, os, re, sys, tempfile, types

HUB = os.environ.get("HUB_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HUB)
import store as S
import dispatch as D
import readable as R
import flow as F

ok = 0


def check(name, cond, got=None):
    global ok
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or got is None else "  ← %r" % (got,)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok += 1


MD = """# 효과음 소스 비교 안내

물방울·종이처럼 현실에 있는 소리는 **실제 녹음 무료 소스**가 가장 자연스러워요.
맥미니에서 바로 써 볼 수 있어요.

> [!핵심]
> 상업적 사용 허용 여부를 **가장 먼저** 걸렀어요.

## 1. 대안 비교

| 모델 | 특징 | 상용 |
|---|---|---|
| 지금 모델 | 가볍고 빠름 | 가능 |
| 모스 2.0 | 질감 표현이 강함 | 자유 |

## 2. 고르는 흐름

```flow
1. 소리 성격 고르기 | 실제 사물 소리인가
-> 2. 실제 녹음 | 원음 확보
-> 3. 맥미니에서 다듬기 | 앱 규격으로
```

- 첫째 줄
- 둘째 줄
"""

tmp = tempfile.mkdtemp(prefix="hub486-")
work = os.path.join(tmp, "work")
dr = os.path.join(work, "_AI작업실", "drafts")
os.makedirs(dr)
for name, body in (("플롭-5-안내.md", MD), ("플롭-5-표.csv", "a,b\n1,2\n"), ("플롭-5-듣기.html", "<!doctype html><p>듣기</p>"),
                   ("플롭-5-메모.txt", "첫 줄\n둘째 줄")):
    with open(os.path.join(dr, name), "w", encoding="utf-8") as f:
        f.write(body)
KINDS = {".md": ("text", "text/plain; charset=utf-8"), ".txt": ("text", "text/plain; charset=utf-8"), ".csv": ("text", "text/plain; charset=utf-8"),
         ".html": ("html", "text/plain; charset=utf-8"), ".png": ("image", "image/png")}


class FakeH:
    HTML_CSP = "sandbox allow-scripts"

    @classmethod
    def _result_file(cls, rel):
        if not rel:
            return None
        p = os.path.realpath(os.path.join(work, rel))
        if not p.startswith(os.path.realpath(work)) or not os.path.isfile(p):
            return None
        k = KINDS.get(os.path.splitext(p)[1])
        return (p, k[0], k[1]) if k else None

    @classmethod
    def _explain_file(cls, rel):
        return None

    def _thumb(self, jid, src, kind):
        return None

    def r_job(self, qs, jid):
        return {"job": {"id": int(jid), "status": "done", "report": {"head": "x"}}}


class Bad(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code, self.msg = code, msg


class FakeReq:
    """_send 가 부르는 것만 받아 둔다."""
    def __init__(self):
        self.status, self.headers, self.body = None, {}, b""
        req = self

        class W:
            def write(self, b):
                req.body += b
        self.wfile = W()

    def send_response(self, code):
        self.status = code

    def send_header(self, k, v):
        self.headers[k] = v

    def end_headers(self):
        pass


st = S.Store(os.path.join(tmp, "hub.db"))
D.ensure(st)
F.ensure(st)
srv = types.ModuleType("fake_server")
srv.STORE, srv.H, srv.sys, srv.Bad = st, FakeH, sys, Bad
srv.ROUTES = [(r"/x", "GET", None)]
srv.full_state = lambda: {"done": [], "talk": []}
R.install(srv)
routes = {pat: fn for pat, _, fn in srv.ROUTES}
show = routes[r"/done/(\d+)/show/(\d)"]

j = st.add_job(1, "효과음 비교", "효과음 비교", "일", [{"t": "하기"}], status="planning")
files = [{"path": "_AI작업실/drafts/플롭-5-안내.md", "caption": "비교 안내"}, {"path": "_AI작업실/drafts/플롭-5-표.csv", "caption": ""},
         {"path": "_AI작업실/drafts/플롭-5-듣기.html", "caption": ""}, {"path": "_AI작업실/drafts/플롭-5-메모.txt", "caption": ""}]
st.x("UPDATE jobs SET status='done', path=?, report=? WHERE id=?", ("_AI작업실/drafts/플롭-5-안내.md", json.dumps({"head": "x", "show_files": files}, ensure_ascii=False), j))

# ---- 1. 글 결과를 '화면' 길로 열기
h = FakeReq()
show(h, {}, str(j), "0")
page = h.body.decode("utf-8")
body = page.split("<body>", 1)[-1]
check("md → html 한 장(아이폰이 html 로 넣어도 그대로 그려짐)", h.status == 200 and h.headers.get("Content-Type", "").startswith("text/html") and page.startswith("<!doctype html>"), (h.status, h.headers, page[:80]))
check("제목은 h1·h2, # 기호 없음", "<h1>효과음 소스 비교 안내</h1>" in body and "<h2>" in body and not re.search(r"(^|>)\s*#{1,6}\s", body), body[:300])
check("굵게는 strong, ** 없음", "<strong>" in body and "**" not in body, body[:400])
check("표는 table, | 기호 줄 없음", "<table" in body and "<th>" in body and "|---" not in body and "| 모델" not in body, body)
check("flow 블록은 흐름도(번호·세로선), ``` 없음", 'class="flow-card"' in body and body.count('class="flow-step"') == 3 and "```" not in body, body)
check("강조 문구는 세로선 카드, [!핵심] 기호 없음", 'class="callout' in body and "[!핵심]" not in body, body)
check("문단·목록이 나뉨(한 덩어리 아님)", body.count("<p>") >= 1 and body.count("<li") == 2 and body.count("<h2>") == 2, body)
check("스타일(세로선·가는 선 양식)이 같이 들어감", "<style>" in page and ".flow-card" in page and ".callout" in page)

h = FakeReq()
show(h, {"raw": ["1"]}, str(j), "0")
check("?raw=1 은 날 글 그대로", h.headers.get("Content-Type", "").startswith("text/plain") and h.body.decode("utf-8") == MD, h.headers)
h = FakeReq()
show(h, {}, str(j), "1")
check("csv 는 날 그대로(표 보기는 앱이)", h.headers.get("Content-Type", "").startswith("text/plain") and h.body == b"a,b\n1,2\n", (h.headers, h.body))
h = FakeReq()
show(h, {}, str(j), "2")
check("html 결과는 그대로", h.headers.get("Content-Type", "").startswith("text/html") and h.body.decode("utf-8") == "<!doctype html><p>듣기</p>", h.body)
h = FakeReq()
show(h, {}, str(j), "3")
tb = h.body.decode("utf-8")
check("txt 도 한 장으로, 줄이 나뉨", tb.startswith("<!doctype html>") and "첫 줄" in tb and "둘째 줄" in tb, tb[-200:])
h = FakeReq()
routes[r"/done/(\d+)/show/(\d)/doc"](h, {"html": ["1"]}, str(j), "0")
check("앱의 글 카드 길(/doc?html=1)과 같은 한 장", h.body.decode("utf-8") == page)

# ---- 1-2. 글 덩이 규칙(웹 mdInto·앱 RRMarkdown 과 같게)
bl = R.doc_blocks("첫 줄\n둘째 줄\n\n- 항목 하나\n  이어지는 말\n- 항목 둘\n\n  들여 쓴 문단")
check("문단 안 줄바꿈은 살림", bl[0] == {"t": "p", "text": "첫 줄\n둘째 줄"}, bl)
check("들여 쓴 다음 줄은 목록 항목에 이음", bl[1]["text"] == "항목 하나 이어지는 말" and bl[2]["text"] == "항목 둘", bl)
check("빈 줄 뒤 들여 쓴 줄은 문단", bl[3] == {"t": "p", "text": "들여 쓴 문단"}, bl)
check("한 장에서 줄바꿈은 <br>", "<p>첫 줄<br>둘째 줄</p>" in R.doc_html("x", bl))

# ---- 2. 확인 부탁 카드의 볼 것
F._SRV["H"] = FakeH
F._SRV["srv"] = srv
v = st.add_job(1, "시험 효과음 다시 만들기", "시험 효과음", "일", [{"t": "하기"}], status="planning")
st.x("UPDATE jobs SET status='done', report=? WHERE id=?", (json.dumps({"head": "만들었어요"}, ensure_ascii=False), v))
got = F.add_checks(st, v, "확인할 것: 새 효과음을 들어 봐 주세요. | _AI작업실/drafts/플롭-5-듣기.html (듣기) | 없음 | 재생 단추를 눌러 들어 보시면 돼요.")
row = [dict(r) for r in st.q("SELECT * FROM mine WHERE job_id=?", (v,))][0]
det = json.loads(row["detail"])
check("담을 때 파일 자리도 같이(다시 찾기용)", det["show"][0].get("path") == "_AI작업실/drafts/플롭-5-듣기.html" and det["show"][0]["kind"] == "page", det)
need = F.check_need(row)
check("처음: 화면 카드, 자리는 화면에 안 나감", need["show"] == [{"kind": "page", "url": "/done/%d/show/0" % v, "thumb": "/done/%d/show/0/thumb" % v, "caption": "듣기"}], need["show"])

# 같은 일을 다시 돌려 보고가 새로 씀: 보여 줄 것 0번이 글로 바뀜(사진 속 일)
st.x("UPDATE jobs SET report=? WHERE id=?", (json.dumps({"head": "비교했어요", "show_files": [{"path": "_AI작업실/drafts/플롭-5-안내.md", "caption": "비교 안내"}]}, ensure_ascii=False), v))
need = F.check_need(row)
rep = json.loads(st.q("SELECT report FROM jobs WHERE id=?", (v,))[0]["report"])
check("다시 돈 뒤에도 담아 둔 화면 파일로(목록에 다시 붙임)", need["show"][0]["kind"] == "page" and need["show"][0]["url"] == "/done/%d/show/1" % v
      and [f["path"] for f in rep["show_files"]] == ["_AI작업실/drafts/플롭-5-안내.md", "_AI작업실/drafts/플롭-5-듣기.html"], (need["show"], rep.get("show_files")))
need2 = F.check_need(row)
rep2 = json.loads(st.q("SELECT report FROM jobs WHERE id=?", (v,))[0]["report"])
check("두 번째부터는 다시 붙이지 않음", need2["show"] == need["show"] and len(rep2["show_files"]) == 2, rep2.get("show_files"))
check("화면 길로 열면 진짜 듣기 화면", (lambda q: (show(q, {}, str(v), "1"), q.body.decode("utf-8"))[1])(FakeReq()) == "<!doctype html><p>듣기</p>")

# 옛 부탁(자리 없이 번호만): 그 번호의 지금 파일 종류로 → 글이면 글 카드
old = dict(row, detail=json.dumps({"text": "들어 봐 주세요.", "show": [{"kind": "page", "url": "/done/%d/show/0" % v, "thumb": "/done/%d/show/0/thumb" % v}],
                                    "where": {"how": "재생 단추"}}, ensure_ascii=False))
need = F.check_need(old)
check("옛 부탁: 0번이 글로 바뀌었으면 글 카드(/doc)", need["show"] == [{"kind": "doc", "url": "/done/%d/show/0/doc" % v}], need["show"])
gone = dict(row, detail=json.dumps({"text": "봐 주세요.", "show": [{"kind": "page", "url": "/done/%d/show/7" % v}], "where": {"how": "보기"}}, ensure_ascii=False))
check("없는 번호는 담긴 그대로(깨지지 않음)", F.check_need(gone)["show"] == [{"kind": "page", "url": "/done/%d/show/7" % v}])
odd = dict(row, detail=json.dumps({"text": "봐 주세요.", "show": [{"kind": "video", "url": "/done/%d/shot/0a" % v}], "where": {"how": "보기"}}, ensure_ascii=False))
check("다른 길은 손대지 않음", F.check_need(odd)["show"] == [{"kind": "video", "url": "/done/%d/shot/0a" % v}])

print("show-doc-486: %d개 모두 통과" % ok)
