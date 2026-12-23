#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""next-1203 시험: 결과 화면 단추를 결과에 맞게 고른다 (진짜 서버를 임시 폴더로 켜서 본다, AI 는 부르지 않음).
python3 tests/nextact_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plopnext-"))
WORK = tmp + "/Work"
os.makedirs(WORK + "/_AI작업실/drafts")
os.makedirs(tmp + "/data")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=WORK, PLOP_RAM_GATE="0", PYTHONDONTWRITEBYTECODE="1")
open(tmp + "/data/config.json", "w").write(json.dumps({"next_actions": {"fill_off": True}}))
sys.path.insert(0, os.path.dirname(HERE))
import server, store as store_mod, worker as worker_mod, outgate, nextact  # noqa: E402

bad = 0
def check(name, ok, got=None):
    global bad
    print(("통과 " if ok else "실패 ") + name + ("" if ok or got is None else "  ← %r" % (got,)))
    bad += 0 if ok else 1

ST = store_mod.Store(tmp + "/data/plop.db")
server.STORE, server.WORKER = ST, worker_mod.Worker(ST, "http://127.0.0.1:9")
nextact.install(server)
D = WORK + "/_AI작업실/drafts/"

def job(title, text, path=None, rate=None):
    j = ST.add_job(None, "r", title, "작업실", [], status="running")
    rep = outgate.gate(text, title=title, rewrite=None, lv="pro")
    ST.update_job(j, quiet=True, report=json.dumps(rep, ensure_ascii=False))
    ST.finish_job(j, rep["head"], path, text)
    if rate:
        ST.x("UPDATE jobs SET rate=? WHERE id=?", (rate, j))
    return j

def ids(nx, place=None):
    return [b["id"] for b in nx if place is None or b["place"] == place]

# --- outgate 가 '다음:' 줄을 꺼낸다
END = "\n요약: {h}\n바뀐 것: 없음\n근거: 읽어 봄\n파일: {f}\n"
r = outgate.gate("다 했어요." + END.format(h="보고서를 만들었어요", f="없음") + "다음: 짧게 다듬기 | 한 쪽으로 줄여 줘\n다음: 캘린더에 넣기 | 발표 날을 캘린더에 넣어 줘\n", lv="pro", rewrite=None)
check("다음 줄 두 개를 단추로 꺼낸다", r.get("next") == [{"label": "짧게 다듬기", "text": "한 쪽으로 줄여 줘"}, {"label": "캘린더에 넣기", "text": "발표 날을 캘린더에 넣어 줘"}], r.get("next"))
check("다음 줄은 AI 가 남긴 말에 섞이지 않는다", "다음:" not in (r.get("said") or ""), r.get("said"))
r = outgate.gate("끝" + END.format(h="알아봤어요", f="없음") + "다음: 없음\n", lv="pro", rewrite=None)
check("'다음: 없음' 이면 빈 목록(채우지 않음)", r.get("next") == [] and r.get("next_by") == "ai", r)
r = outgate.gate("끝" + END.format(h="알아봤어요", f="없음"), lv="pro", rewrite=None)
check("다음 줄이 아예 없으면 키가 없다(가벼운 모델이 채울 차례)", "next" not in r, r)

# --- 여러 결과
open(D + "보고서.md", "w").write("# 보고서\n")
open(D + "그림.png", "wb").write(b"\x89PNG\r\n\x1a\n")
doc = job("보고서 안내문 쓰기", "다 씀" + END.format(h="안내문을 썼어요", f="_AI작업실/drafts/보고서.md") + "다음: 고객용으로 바꾸기 | 고객에게 보낼 말투로 바꿔 줘\n", path="_AI작업실/drafts/보고서.md")
pic = job("포스터 그리기", "그림" + END.format(h="포스터를 그렸어요", f="_AI작업실/drafts/그림.png") + "다음: 없음\n", path="_AI작업실/drafts/그림.png")
plan = job("홈 조명 앱 기획하기", "기획" + END.format(h="기획을 정리했어요", f="없음") + "다음: 없음\n")
# plopfix-487: 제목은 기획이지만 이미 실제로 넣고 끝낸 일(#481 모양)
built = job("한도 초과 시 요청 처리 및 저장 방식 기획하기", "넣음" + END.format(h="한도 중 받은 말을 모았다가 풀리면 묶고 순서대로 나누는 기능을 plop 에 넣었어요", f="없음") + "다음: 없음\n")
plan2 = job("상용화 기획안 만들기", "기획" + END.format(h="상용화 단계와 수익 구조를 정리한 기획안을 완성했어요", f="없음") + "다음: 없음\n")
quota = job("영상 요약하기", "⚠ Individual quota reached. Please upgrade your subscription")
link = job("발표 자료 올리기", "올렸어요 https://example.com/d/abc123 에서 보세요" + END.format(h="자료를 올렸어요", f="없음") + "다음: 없음\n")
bad_rate = job("메일 초안 쓰기", "초안" + END.format(h="초안을 썼어요", f="없음") + "다음: 없음\n", rate=-1)
appfix = job("플롭 버튼 고치기", "고침" + END.format(h="버튼을 고쳤어요", f="없음") + "다음: 없음\n")
login = job("쇼핑몰 주문 정리", "정리" + END.format(h="주문을 정리했어요", f="없음") + "다음: 없음\n")
ST.x("UPDATE mine SET kind='check' WHERE id=?", (ST.add_mine("주문 화면 보기", frm="쇼핑몰 주문 정리", quiet=True, job_id=login),))
# 새 판 카드: appupdate 가 이 일 때문에 띄운 것처럼
mid = ST.msg_send("update", "「플롭 버튼 고치기」 끝났어요.\n새로 넣을 곳: 플롭 아이폰 앱", kind="ask", options=["지금 넣기", "폰 안 쓸 때", "오늘 밤", "늘 바로"], wait=True, label="새 판")
ST.set("appupdate", {"asks": {str(mid): ["plop-iphone"]}})

st = server.full_state()
by = {d["id"]: d.get("next") or [] for d in st["done"]}
check("문서: [문서 열기 | AI 가 고른 다음(주된)] 이 아래, 보내기·다시 하기는 한 줄로",
      ids(by[doc], "dock") == ["next1", "open"] and by[doc][0]["primary"] and by[doc][0]["do"] == "follow" and "share" in ids(by[doc], "row") and "talk" not in ids(by[doc]), by[doc])
check("문서 열기 단추 이름이 결과 모양을 따른다", next(b for b in by[doc] if b["id"] == "open")["label"] == "문서 열기")
check("그림: 크게 보기가 주된 단추, 다음이 없으니 이어서 말하기가 옆에", ids(by[pic], "dock") == ["open", "write"] and next(b for b in by[pic] if b["id"] == "open")["label"] == "크게 보기", by[pic])
check("기획: 이대로 만들기(주된) + 묻거나 고치기", ids(by[plan], "dock") == ["build", "write"] and by[plan][0]["text"] == nextact.PLAN_BUILD and by[plan][1]["label"] == "묻거나 고치기", by[plan])
dn = {d["id"]: d for d in st["done"]}
check("이미 넣고 끝낸 기획 제목 일: 이대로 만들기 없음, plan=false, 이어서 말하기", "build" not in ids(by[built]) and dn[built].get("plan") is False and next(b for b in by[built] if b["id"] == "write")["label"] == "이어서 말하기", by[built])
check("기획만 끝낸 일: plan=true, 기획안을 완성한 일에도 이대로 만들기", dn[plan].get("plan") is True and dn[plan2].get("plan") is True and ids(by[plan2], "dock")[0] == "build", by[plan2])
check("기획이 아닌 일은 plan=false", dn[doc].get("plan") is False)
for t, h, want in [("홈 조명 앱 기획하기", "맥이 꺼져도 조명이 이어 바뀌고 조명별 색을 맞출 수 있게 했다", False),
                   ("수정 후 업데이트 묻기 기획하기", "미뤄 둔 것까지 마저 넣고 새 판을 TestFlight 에 올렸어.", False),
                   ("플롭 알림 설계하기", "알림을 다섯 등급으로 나누고 등급마다 규칙을 정했습니다.", True),
                   ("홈 조명 앱 기획하기", "아이폰·맥 연동을 보완한 2판 기획안을 정리했어요.", True)]:
    check("판정 '%s' → %s" % (h[:20], want), nextact.is_plan({"title": t}, {"head": h}) is want)
check("한도 글만 온 결과: 다른 AI로 다시 하기가 맨 앞, 열기·모델 바꾸기 없음",
      ids(by[quota], "dock")[0] == "rerun" and by[quota][0]["label"] == "다른 AI로 다시 하기" and "open" not in ids(by[quota]) and "redo" not in ids(by[quota]), by[quota])
check("링크 하나가 결과면 링크 열기", any(b["do"] == "link" and b["url"] == "https://example.com/d/abc123" for b in by[link]), by[link])
check("별로를 누른 결과는 다시 하기가 앞으로", by[bad_rate][0]["id"] == "rerun", by[bad_rate])
check("새 판 카드가 이 일 것이면 아이폰에 넣기(카드에 답)",
      by[appfix][0] == dict(by[appfix][0], id="install", do="reply", msg=mid, option=0, label="아이폰에 넣기", primary=True), by[appfix])
check("이 일이 남긴 확인 부탁이 열려 있으면 확인할 것 보기(state.mine 의 id 로)", any(b["do"] == "mine" and b["mine"] in [m["id"] for m in st["mine"]] for b in by[login] if b["place"] == "dock"), by[login])
check("아래 단추는 언제나 둘 이하, 주된 것은 하나", all(len(ids(v, "dock")) <= 2 and sum(1 for b in v if b.get("primary")) == 1 for v in by.values()))
ST.x("UPDATE msgs SET status='answered' WHERE id=?", (mid,))
check("카드에 답하면 넣기 단추는 사라진다", "install" not in ids({d["id"]: d.get("next") or [] for d in server.full_state()["done"]}[appfix]))

# --- GET /jobs/:id 에도 같은 단추
class Fake:
    pass
out = server.H.r_job(Fake.__new__(server.H), {}, str(doc))
check("일 자세히(job.next)에도 단추가 실린다", ids(out["job"].get("next") or [], "dock") == ["next1", "open"], out["job"].get("next"))

# --- 멈춘 일
fj = ST.add_job(None, "r", "번역하기", "작업실", [], status="running")
ST.update_job(fj, status="failed", error="rate limit reached")
jn = [j for j in server.full_state()["jobs"] if j["id"] == fj][0].get("next") or []
check("한도로 멈춘 일: 다른 AI로 다시 하기(주된) + 그만두기", ids(jn, "dock") == ["rerun", "cancel"] and jn[0]["primary"], jn)
check("그냥 멈춘 일: 다시 하기", nextact.for_failed({"error": "파일이 없어요"})[0]["do"] == "retry")

# --- 가벼운 모델로 채우기
nj = job("주간 회의록 정리", "정리함" + END.format(h="회의록을 정리했어요", f="없음"))
asked = []
f = nextact.Filler(ST, lambda jid, p: asked.append(p) or '{"next": [{"label": "메일로 보낼 글 만들기", "text": "회의록을 메일로 보낼 글로 만들어 줘"}]}')
f.fill(nj)
rep = json.loads(ST.job(nj)["report"])
check("다음이 없던 보고를 모델이 채운다", rep.get("next_by") == "model" and rep["next"][0]["label"].startswith("메일로 보낼"), rep.get("next"))
check("모델에게 맡긴 일·한 일을 넘긴다", "주간 회의록 정리" in asked[0] and "회의록을 정리했어요" in asked[0])
f.fill(nj)
check("이미 채운 것은 다시 묻지 않는다", len(asked) == 1)
r2 = json.loads(ST.job(nj)["report"]); r2["next_v"] = 1; ST.update_job(nj, quiet=True, report=json.dumps(r2, ensure_ascii=False))
f.fill(nj)
check("옛 판 지시문으로 채운 것은 다시 채운다", len(asked) == 2 and json.loads(ST.job(nj)["report"]).get("next_v") == nextact.FILL_V)
r3 = outgate.gate("끝" + END.format(h="x", f="없음") + "다음: 없음\n", lv="pro", rewrite=None)
check("AI 가 직접 적은 다음은 다시 채우지 않는다", not nextact.needs_fill(r3))
nq = job("또 한도", "⚠ quota reached")
f.fill(nq)
check("한도 글만 온 결과는 모델에게 묻지 않고 빈 목록", len(asked) == 2 and json.loads(ST.job(nq)["report"]).get("next") == [])
check("모델 답이 이상하면 빈 목록", nextact.parse_fill("모르겠어요") is None and nextact.clean_next([{"label": "없음"}]) == [])
check("단추 이름은 짧게 자른다", len(nextact.clean_next([{"label": "아주아주 길고 긴 단추 이름이라서 잘라야 함", "text": "x"}])[0]["label"]) <= nextact.LABEL_MAX)


# --- plain-1203 끝난 일 요약을 늘 쉬운 우리말로
q = outgate.gate("⚠ Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 1h12m8s.", title="영상 요약", lv="easy",
                 rewrite=lambda p: (_ for _ in ()).throw(AssertionError("모델을 부르면 안 됨")))
check("한도 안내 글만 온 결과는 모델 없이 우리말 한 줄", q["head"] == "사용량 한도에 닿아 결과를 받지 못했어요." and q.get("broken") and q["said"] == q["head"], q)
e = outgate.gate("Internal server error", lv="easy", rewrite=None)
check("오류 글만 온 결과도 우리말", e["head"] == "AI 쪽 오류로 결과를 받지 못했어요.", e["head"])
ok = outgate.gate("했어요" + END.format(h="사용량 한도에 닿으면 알림을 보내게 했어요", f="없음"), lv="pro", rewrite=None)
check("한도를 다룬 일의 제대로 된 보고는 건드리지 않는다", ok["head"].startswith("사용량 한도에 닿으면") and not ok.get("broken"), ok["head"])
check("그런 보고에 다시 하기가 붙지 않는다", not nextact.broken({"summary": ok["head"]}, ok))
old1 = ST.add_job(None, "r", "옛 한도 일", "작업실", [], status="running")
bad_rep = {"v": 1, "head": "⚠ Individual quota reached. Please upgrade your subscription", "changes": [], "evidence": [], "missed": "", "said": "⚠ Individual quota reached."}
ST.update_job(old1, quiet=True, report=json.dumps(bad_rep))
ST.finish_job(old1, "⚠ Individual quota reached. Please upgrade", None, "⚠ Individual quota reached. Please upgrade your subscription")
old2 = ST.add_job(None, "r", "옛 영어 일", "작업실", [], status="running")
ST.update_job(old2, quiet=True, report=json.dumps({"v": 1, "head": "Added the calendar sync and verified the result works", "changes": [], "evidence": [], "missed": ""}))
ST.finish_job(old2, "Added the calendar sync and verified the result works", None, "요약: Added the calendar sync")
ST.x("INSERT INTO done(job_id,title,cat,at,summary) VALUES(NULL,'보고 없는 옛 일','작업실',1,'Rate limit reached. Try again later.')")
fx = nextact.plain_fix(ST, ask=lambda jid, p: "캘린더 연동을 넣고 잘 되는지 확인했어요")
dn = {d.get("id"): d for d in ST.state()["done"]}
r1 = json.loads(ST.job(old1)["report"])
check("옛 한도 요약을 우리말로(보고·끝남 줄 모두)", r1["head"] == "사용량 한도에 닿아 결과를 받지 못했어요." and r1.get("broken") and dn[old1]["summary"].startswith("사용량 한도에"), (r1["head"], dn[old1].get("summary")))
check("영어로 남은 옛 요약은 한 번 옮긴다", json.loads(ST.job(old2)["report"])["head"] == "캘린더 연동을 넣고 잘 되는지 확인했어요")
check("보고 없는 옛 끝남 줄의 한도 글도", any(d.get("title") == "보고 없는 옛 일" and d.get("summary") == "사용량 한도에 닿아 결과를 받지 못했어요." for d in ST.state()["done"]))
_fx2 = nextact.plain_fix(ST, ask=lambda jid, p: "x")
check("두 번 돌려도 더 고칠 것이 없다", _fx2 == [], _fx2)
check("고친 옛 한도 일에는 다시 하기", [b["id"] for b in nextact.for_done(dn[old1], r1, {})][0] == "rerun")

# --- 끄기
import config
orig = config.get
config.get = lambda *a, **k: dict(orig(*a, **k), next_actions={"off": True})
off = server.full_state()
config.get = orig
check("설정 next_actions.off 면 싣지 않는다(옛 단추로)", all("next" not in d for d in off["done"]))

print("nextact_test: 실패 %d" % bad)
sys.exit(1 if bad else 0)
