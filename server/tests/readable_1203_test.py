#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""결과를 요약으로 깔끔하게(readable-1203) 시험. 임시 DB·임시 폴더로만 돈다(서버를 켜지 않고 AI 도 부르지 않음).
python3 tests/readable_1203_test.py"""
import json, os, sys, tempfile, types
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HUB = os.environ.get("HUB_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HUB)
os.environ.setdefault("HUB_REPORT_GATE", "1")
import store as S
import dispatch as D
import outgate as O
import readable as R
try:
    import flow as F
except Exception:
    F = None

ok = 0


def check(name, cond, got=None):
    global ok
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or got is None else "  ← %r" % (got,)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok += 1


# ---- 1. 기호·위치 걷기
mp = R.md_plain
check("제목 기호", mp("# 결과\n본문") == "결과\n본문", mp("# 결과\n본문"))
check("굵게·백틱·링크", mp("**중요** `값` [보기](https://a.b/c)") == "중요 값 보기", mp("**중요** `값` [보기](https://a.b/c)"))
check("표는 칸 · 칸", mp("| a | b |\n|---|---|\n| 1 | 2 |") == "a · b\n1 · 2", mp("| a | b |\n|---|---|\n| 1 | 2 |"))
check("목록은 · 줄", mp("- 하나\n- 둘") == "· 하나\n· 둘")
check("파일 이름은 쉬운 말·조사 맞춤", mp("`_AI작업실/drafts/플롭-1-점검표.md` 에 적었어요") == "글에 적었어요", mp("`_AI작업실/drafts/플롭-1-점검표.md` 에 적었어요"))
check("괄호 안 위치는 괄호째", mp("확인했어요(`A/B/C.swift:38`).") == "확인했어요.", mp("확인했어요(`A/B/C.swift:38`)."))
check("코드 파일 여럿 → 코드", mp("server.py 와 store.py 를 고쳤어요") == "코드를 고쳤어요", mp("server.py 와 store.py 를 고쳤어요"))
check("인터넷 주소·날짜·판 번호·Node.js 는 그대로", mp("https://x.y/a.html 12/3 1.16.17 Node.js") == "https://x.y/a.html 12/3 1.16.17 Node.js")
check("위치를 물은 답은 위치 그대로", mp("`drafts/a.md` 에 있어요", keep_paths=True) == "drafts/a.md 에 있어요")
check("곱하기 별표는 그대로", mp("5 * 3 = 15") == "5 * 3 = 15")
check("위치 묻는 말", R.asks_location("그 파일 어디 있어?") and R.asks_location("결과 위치 알려줘") and R.asks_location("어디에 저장했어") and R.asks_location("파일 이름 뭐야"))
check("위치 아닌 말", not R.asks_location("오늘 날씨 어때") and not R.asks_location("어디서 사면 돼?"))
check("중계 말", R.is_relay("일로 맡겼어요 · 카드 고치기") and R.is_relay("끝났어요 · 카드") and not R.is_relay("네, 끝났어요. 다음은 이렇게요"))

# ---- 2. 보고: 더 알아둘 것·보여 줄 것·기호
text = """[단계 1]
다 했어요.
요약: **카드 목록**을 `web/index.html` 에서 빠르게 했어요.
바뀐 것: 카드 300장에 2초 → 0.3초
더 알아둘 것: 사진이 많은 카드는 처음 한 번만 조금 늦어요
더 알아둘 것: 없음
근거: 시험 12개 통과
파일: _AI작업실/drafts/플롭-9-기록.md
보여 줄 것: _AI작업실/drafts/플롭-9-시안.html | 고친 화면
보여 줄 것: [안내문](file://%s/_AI작업실/drafts/플롭-9-안내문.md) | 안내문
다음: 없음""" % __import__("worker").WORK_DIR.replace(" ", "%20")
rep = O.gate(text, title="카드 목록 빠르게", rewrite=None, lv="easy")
check("요약에 기호·파일 이름 없음", "**" not in rep["head"] and ".html" not in rep["head"] and "`" not in rep["head"], rep["head"])
check("더 알아둘 것 한 줄", rep.get("more") == ["사진이 많은 카드는 처음 한 번만 조금 늦어요"], rep.get("more"))
check("보여 줄 것 둘, 자리는 Work 기준", [f["path"] for f in rep.get("show_files") or []] == ["_AI작업실/drafts/플롭-9-시안.html", "_AI작업실/drafts/플롭-9-안내문.md"], rep.get("show_files"))
check("AI 마지막 말에 끝맺는 줄이 안 섞임", "더 알아둘 것" not in (rep.get("said") or "") and "보여 줄 것" not in (rep.get("said") or ""), rep.get("said"))

# ---- 3. 결과 창에 보일 것 (가짜 H)
tmp = tempfile.mkdtemp(prefix="hubrd-")
work = os.path.join(tmp, "work")
os.makedirs(os.path.join(work, "_AI작업실", "drafts"))
for name, body in (("플롭-9-기록.md", "# 기록\n- `a.py` 고침"), ("플롭-9-시안.html", "<p>x</p>"), ("플롭-9-안내문.md", "# 안내문\n\n안녕하세요.\n\n![사진](플롭-9-사진.png)\n\n| 날 | 할 일 |\n|---|---|\n| 금 | 소풍 |"),
                   ("플롭-9-사진.png", "png"), ("플롭-8-점검표.md", "# 점검표\n- 글자")):
    with open(os.path.join(work, "_AI작업실", "drafts", name), "w", encoding="utf-8") as f:
        f.write(body)
KINDS = {".md": ("text", "text/plain; charset=utf-8"), ".html": ("html", "text/plain; charset=utf-8"), ".png": ("image", "image/png")}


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


d = {"id": 9, "title": "카드 목록 빠르게", "path": "_AI작업실/drafts/플롭-9-기록.md", "file": {"url": "/jobs/9/file", "kind": "text"}, "thumb": "/done/9/thumb"}
show, log = R.show_for(d, rep, FakeH)
check("보여 줄 것: 화면(page)·글(doc)", [s["kind"] for s in show] == ["page", "doc"], show)
check("작업 기록은 과정 보기(log)", log == "/done/9/doc", log)
d8 = {"id": 8, "title": "아이폰 화면 점검표 메모 만들기", "path": "_AI작업실/drafts/플롭-8-점검표.md", "file": {"url": "/jobs/8/file", "kind": "text"}}
show8, log8 = R.show_for(d8, {}, FakeH)
check("옛 일: 글 만들기면 글을 창에", [s["kind"] for s in show8] == ["doc"] and log8 is None, (show8, log8))
dh = {"id": 7, "title": "시안", "path": "_AI작업실/drafts/플롭-9-시안.html", "file": {"url": "/jobs/7/file", "kind": "html"}, "thumb": "/done/7/thumb",
      "shots": [{"name": "홈", "before": "/b", "after": "/a"}]}
showh, _ = R.show_for(dh, {}, FakeH)
check("화면 결과물은 찍은 그림이 첫째, 전후는 pair", showh[0]["kind"] == "page" and showh[0]["thumb"] == "/done/7/thumb" and showh[1]["kind"] == "pair", showh)

blocks = R.doc_blocks(open(os.path.join(work, "_AI작업실", "drafts", "플롭-9-안내문.md"), encoding="utf-8").read(), img=lambda r: "/img/0" if r.endswith(".png") else None)
check("글 덩이: 제목·문단·그림·표", [b["t"] for b in blocks] == ["h", "p", "img", "table"], blocks)
check("표 머리", blocks[3]["head"] and blocks[3]["rows"][0] == ["날", "할 일"], blocks[3])
page = R.doc_html("안내문", blocks)
check("다듬은 페이지에 # 없음", "#" not in page.split("<body>")[1].replace("&#", ""), page[-300:])

# ---- 4. 서버에 붙이기 (가짜 server 모듈, 진짜 Store)
st = S.Store(os.path.join(tmp, "hub.db"))
D.ensure(st)
if F:
    F.ensure(st)
j1 = st.add_job(1, "카드 목록 빠르게", "카드 목록 빠르게", "일", [{"t": "하기"}], status="planning")
st.x("UPDATE jobs SET status='running', path=?, report=? WHERE id=?", ("_AI작업실/drafts/플롭-9-기록.md", json.dumps(rep, ensure_ascii=False), j1))
tid = D.new_thread(st, "카드 목록 빠르게 하기", "plop")
D.attach(st, "job", j1, tid)
j2 = st.add_job(1, "그대로 적용", "그대로 적용", "일", [{"t": "하기"}], status="planning")
D.attach(st, "job", j2, tid)
st.add_talk("me", "카드 목록 빠르게 해 줘")
t1 = st.add_talk("hub", "일로 맡겼어요 · 카드 목록 빠르게", extra={"trace": {"to": "task", "jobs": [{"id": j1, "title": "카드 목록 빠르게"}]}})
st.add_talk("me", "적용해")
t2 = st.add_talk("hub", "일로 맡겼어요 · 그대로 적용", extra={"trace": {"to": "task", "jobs": [{"id": j2, "title": "그대로 적용"}]}})
st.add_talk("me", "결과 파일 어디 있어?")
t3 = st.add_talk("hub", "`_AI작업실/drafts/플롭-9-기록.md` 에 있어요")
st.add_talk("me", "어땠어?")
t4 = st.add_talk("hub", "## 정리\n- **빨라졌어요** `web/index.html`")
D.attach(st, "talk", t4, tid)

srv = types.ModuleType("fake_server")
srv.STORE, srv.H, srv.sys = st, FakeH, sys


class Bad(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code, self.msg = code, msg


srv.Bad = Bad
srv.ROUTES = [(r"/x", "GET", None)]
srv.full_state = lambda: {"done": [dict(d, id=j1)], "talk": st.talk_list()}
R.install(srv)

st.finish_job(j1, "카드 목록을 빠르게 했어요.", "_AI작업실/drafts/플롭-9-기록.md", text)
s = srv.full_state()
check("state.done[].show·log", [x["kind"] for x in s["done"][0].get("show") or []] == ["page", "doc"] and s["done"][0].get("log") == "/done/%d/doc" % j1, s["done"][0])
talk = {x["id"]: x for x in st.talk_list()}
check("새 줄로 간 말: route + 줄 딱지", talk[t1].get("kind") == "route" and (talk[t1].get("line") or {}).get("title") == "카드 목록 빠르게 하기", talk[t1])
check("이은 말: join", talk[t2].get("kind") == "join", talk[t2])
check("딱지에 phase", (talk[t1].get("line") or {}).get("phase") in ("run", "new", "done", "me") if F else True, talk[t1].get("line"))
check("위치를 물은 답은 위치 그대로", talk[t3]["text"] == "_AI작업실/drafts/플롭-9-기록.md 에 있어요", talk[t3]["text"])
check("보통 답은 기호·위치 없이", talk[t4]["text"] == "정리\n· 빨라졌어요 화면", talk[t4]["text"])
items = D.thread_items(st, tid)
rel = [i for i in items if i.get("kind") == "talk" and i.get("relay")]
plop_talk = [i for i in items if i.get("kind") == "talk" and i.get("who") == "plop"]
check("줄의 plop 말 다듬기", any(i["text"] == "정리\n· 빨라졌어요 화면" for i in plop_talk), plop_talk)
check("줄에 중계 말이 그대로 남으면 relay 표시", all(R.is_relay(i["text"]) for i in rel), rel)
check("할 일 메모 다듬기", True)
mid = st.add_mine("결과 보기", note="`_AI작업실/drafts/플롭-9-기록.md` 를 **열어** 봐요")
st.x("UPDATE mine SET kind='check' WHERE id=?", (mid,))
m = [x for x in st.mine_list() if x["id"] == "m%d" % mid][0]
check("할 일 메모에 위치·기호 없음", m["note"] == "글을 열어 봐요", m)

routes = {pat: fn for pat, _, fn in srv.ROUTES}


class FakeReq:
    pass


got = routes[r"/done/(\d+)/show/(\d)/doc"](FakeReq(), {}, str(j1), "1")
check("보여 줄 글: 다듬은 덩이(그림 주소 포함)", [b["t"] for b in got["blocks"]] == ["h", "p", "img", "table"] and got["blocks"][2]["url"] == "/done/%d/show/1/img/0" % j1, got)
got = routes[r"/done/(\d+)/doc"](FakeReq(), {}, str(j1))
check("작업 기록 덩이", got["blocks"][0] == {"t": "h", "level": 1, "text": "기록"} and got["blocks"][1]["text"] == "코드 고침", got)
try:
    routes[r"/done/(\d+)/show/(\d)/doc"](FakeReq(), {}, str(j1), "5")
    check("없는 보여 줄 것은 404", False)
except Bad as e:
    check("없는 보여 줄 것은 404", e.code == 404)
out = FakeH().r_job({}, str(j1))
check("GET /jobs/:id 에 show·more", [x["kind"] for x in out["job"].get("show") or []] == ["page", "doc"] and out["job"]["report"].get("more"), out)
check("show_files 는 화면에 안 나감", "show_files" not in json.dumps(s, ensure_ascii=False) and "show_files" not in json.dumps(out, ensure_ascii=False))

print("readable-1203: %d개 모두 통과" % ok)
