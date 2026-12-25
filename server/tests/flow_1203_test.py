#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""줄 하나 = 목표 하나(flow-1203) 시험. 임시 DB 로만 돈다(서버를 켜지 않음). python3 tests/flow_1203_test.py"""
import json, os, sys, tempfile, time
from _tools import check
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

PLOP = os.environ.get("PLOP_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)
import store as S
import dispatch as D
import flow as F

tmp = tempfile.mkdtemp(prefix="plopflow-")
os.makedirs(os.path.join(tmp, "work", "drafts"))
st = S.Store(os.path.join(tmp, "plop.db"))
D.ensure(st)
F.ensure(st)


def job(title, status="planning"):
    jid = st.add_job(1, title, title, "일", [{"t": "하기"}], status="planning")
    st.x("UPDATE jobs SET status=? WHERE id=?", (status, jid))
    return jid


def pub(tid):
    return D.thread_public(st, D.thread(st, tid))


def ph(tid):
    return pub(tid)["phase"]


# ---- 1. 한 줄이 맡김 → 시안 → 고르기 → 적용 → 올릴까요 → 올림 → 봄
a = job("카드 목록 속도 개선 시안 만들기")
tid = D.new_thread(st, "카드 목록 빠르게 하기", "plop")
D.attach(st, "job", a, tid)
check("맡김: run", ph(tid) == "run", pub(tid))
check("옛 칸 state·now 그대로", "state" in pub(tid) and "now" in pub(tid))

st.x("UPDATE jobs SET status='running' WHERE id=?", (a,))
st.finish_job(a, "시안 2개를 만들었어요.", None, "요약: 시안 둘")
st.set("drafts:%d" % a, {"round": 1, "state": "open", "items": [{"key": "A", "name": "A", "path": "a.html"}, {"key": "B", "name": "B", "path": "b.html"}], "at": time.time()})
p = pub(tid)
check("시안: me·pick", p["phase"] == "me" and p["need"]["kind"] == "pick", p.get("need"))
check("밑글은 need.text", p["sub"] == p["need"]["text"])
check("걸음: 끝난 걸음 + 시안 고르기(m)", [s["s"] for s in p["steps"]] == ["d", "m"] and p["steps"][-1]["t"] == "시안 고르기", p["steps"])
check("받은 편지함 숫자 1", F.inbox(st)["count"] == 1)

rec = st.get("drafts:%d" % a)
rec["state"] = "picked"
st.set("drafts:%d" % a, rec)
st.x("UPDATE jobs SET status='queued' WHERE id=?", (a,))
check("고름 → 적용 차례: run", ph(tid) == "run")
check("받은 편지함 숫자 0", F.inbox(st)["count"] == 0)

st.x("UPDATE jobs SET status='running' WHERE id=?", (a,))
st.finish_job(a, "고른 안으로 고쳤어요.", None, "요약: 고침")
aid = st.add_ask("올리기", "'카드 목록' 올릴까요", "운영 서버에 넣기", "카드", job_id=a, blocking=False, timeout=3600,
                 more={"say": "준비됐어요", "does": ["운영 서버에 넣기"], "ship": True})
p = pub(tid)
check("올릴까요: me·ship, 단추는 갈 곳(서버에 반영)·나중에", p["phase"] == "me" and p["need"]["kind"] == "ship"
      and [x["label"] for x in p["need"]["acts"]] == ["서버에 반영", "나중에"], p.get("need"))
check("올리기 단추는 /ask/<번호> allow, 밖으로 나가는 일이라 5초 뒤에", p["need"]["acts"][0]["call"] == {"path": "/ask/%d" % aid, "body": {"allow": True, "after": 5}})

st.decide(aid, True)
st.x("UPDATE jobs SET status='running' WHERE id=?", (a,))
check("올리는 중: run", ph(tid) == "run")
st.finish_job(a, "운영 서버에 올렸어요.", None, "요약: 올림")
p = pub(tid)
check("올림: new, 밑글은 결과 한 줄", p["phase"] == "new" and "올렸어요" in p["sub"], p)
check("새 결과는 숫자에 안 듦·new 목록엔 있음", F.inbox(st)["count"] == 0 and len(F.inbox(st)["new"]) == 1)
F.seen(st, tid)
p = pub(tid)
check("봄: done, 밑글은 결과 한 줄 그대로", p["phase"] == "done" and p["sub"] == "운영 서버에 올렸어요.", p)
check("열어 보면 끝낸 일 확인 표시도 내림", not st.q("SELECT 1 FROM done WHERE job_id=? AND fresh=1", (a,)))

# ---- 2. plop 이 넣은 확인 부탁(check)
b = job("가계북 오프닝 영상 만들기", "running")
tb = D.new_thread(st, "가계북 오프닝 영상", "가계북")
D.attach(st, "job", b, tb)
st.finish_job(b, "영상을 넣었어요.", None, "요약: 넣음\n확인할 것: 폰에서 새 판 켜 보기 | TestFlight 에서 새 판을 받아 오프닝을 봐 주세요.")
got = F.add_checks(st, b, "요약: 넣음\n확인할 것: 폰에서 새 판 켜 보기 | TestFlight 에서 새 판을 받아 오프닝을 봐 주세요.")
p = pub(tb)
check("확인할 것만 남은 끝난 일은 내 차례가 아니라 새 결과", p["phase"] == "new" and p["need"] is None and F.inbox(st)["count"] == 0, p)
p["need"] = F.look(st, F._jobs(st, tb))
check("확인할 것은 결과의 한 줄로", p["need"]["kind"] == "check" and p["need"]["text"] == "폰에서 새 판 켜 봐 주세요." and p["need"]["sub"] == "폰에서 새 판 켜 보기"
      and p["need"]["where"]["how"] == p["need"]["note"] == "TestFlight 에서 새 판을 받아 오프닝을 봐 주세요.", p.get("need"))
check("단추: 좋아요(할 일 끝냄) · 고칠 곳 말하기(작성칸)", [x["label"] for x in p["need"]["acts"]] == ["좋아요", "고칠 곳 말하기"] and p["need"]["acts"][0]["call"]["path"] == "/mine/m%d" % got[0]
      and p["need"]["acts"][1].get("open") == "compose")
mk = [m for m in st.mine_list() if m["id"] == "m%d" % got[0]]
check("할 일의 kind 는 check", F.mine_kind(st.q("SELECT * FROM mine WHERE id=?", (got[0],))[0]) == "check")
st.set_mine(got[0], True)
check("확인 끝냄 → new", ph(tb) == "new")
um = st.add_mine("출석현황 제출하기")
check("내가 말한 할 일은 kind mine", F.mine_kind(st.q("SELECT * FROM mine WHERE id=?", (um,))[0]) == "mine")

# ---- 3. 실행 종료와 앱 반영은 서로 다른 상태
c = job("서랍에 사용량 넣기", "running")
tc = D.new_thread(st, "서랍에 사용량 보이기", "plop")
D.attach(st, "job", c, tc)
open(os.path.join(tmp, "work", F.APPFIX_FILE % c), "w").write("고칠 거리")
F.appfix_check(st, c, os.path.join(tmp, "work"))
st.finish_job(c, "웹을 고치고 앱 고칠 거리를 적었어요.", None, "요약")
p = pub(tc)
check("AI 완료 후 앱 반영 대기는 실행 목록에서 제외", p["phase"] == "done" and p["pending_app"] and p["sub"] == F.APPFIX_NOW, p)
check("걸음 끝에 아이폰·맥 앱에 넣기(w)", p["steps"][-1] == {"t": F.APPFIX_STEP, "s": "w"})
check("GET /appfix 목록에 보임", [x["job"] for x in F.appfix_list(st)] == [c])
stamp = F.appfix_list(st)[0]["at"]
F.appfix_progress(st, c, "apply", expected=stamp)
F.appfix_progress(st, c, "apply", expected=stamp)
F.appfix_check(st, c, os.path.join(tmp, "work"))
check("같은 요청 중복 처리 없이 진행 내역 유지", len(F.appfix_history(st, tc)[0]["events"]) == 2 and pub(tc)["sub"] == F.APPFIX_STAGES["apply"])
try:
    F.appfix_in(st, c, "old", expected=stamp - 1)
    raise AssertionError("stale receipt")
except ValueError:
    pass
F.seen(st, tc)
route = {"text": "끝났어요 · 테스트", "kind": "route", "extra": {"trace": {"jobs": [{"id": c, "status": "done"}]}}}
F.appfix_present(st, {"talk": [route]})
check("설치 전에 끝났다고 알리지 않음", route["text"] == F.APPFIX_STAGES["apply"])
F.appfix_in(st, c, "202612031900", summary="손본 내용을 반영했어요.")
check("반영 후 새 차례에 이전 결과 적용 안 함", F.appfix_result(st, c, 0) == "손본 내용을 반영했어요." and F.appfix_result(st, c, time.time()+5) is None)
p = pub(tc)
check("앱에 들어감 → new(본 뒤라도), 결과 끝에 판 이름", p["phase"] == "new" and "202612031900" in (st.q("SELECT summary FROM done WHERE job_id=?", (c,))[0]["summary"]), p)
check("목록에서 빠짐", F.appfix_list(st) == [] and not p.get("pending_app"))

check("설치 내역과 대기 해제", F.appfix_history(st, tc)[0]["events"][-1]["stage"] == "in")
check("중복 완료 요청은 이전 판 유지", F.appfix_in(st, c, "wrong")["build"] == "202612031900")

# ---- 4. 멈춤
d = job("자료 모으기", "failed")
st.x("UPDATE jobs SET error=? WHERE id=?", ("한도가 차서 멈췄어요", d))
td = D.new_thread(st, "자료 모으기", None)
D.attach(st, "job", d, td)
p = pub(td)
# execution.py: 그냥 멈춘 일은 까닭과 '다시 하기'(하던 데서 이어 함). 승인한 실행과 보내다 끊긴 것은 두 번 실행될 수 있어 단추가 없다.
check("실패하고 이어받을 일이 없으면 me·stuck, 까닭과 다시 하기", p["phase"] == "me" and p["need"]["kind"] == "stuck"
      and [(x["id"], x["call"]["path"]) for x in p["need"]["acts"]] == [("retry", "/jobs/%d/retry" % d)] and p["need"].get("note") == "한도가 차서 멈췄어요", p.get("need"))
E_rec = {"state": "waiting", "reason": "연결되지 않아 실행을 마치지 못했어요.", "can_retry": False, "finished": st.job(d)["finished"]}
st.set("execution:%d" % d, E_rec)
check("보내다 연결이 끊긴 것은 단추 없음", not (pub(td).get("need") or {}).get("acts"), pub(td).get("need"))
st.set("execution:%d" % d, None)

# ---- 5. 확인 카드(ask)는 끝나지 않은 일의 것만
e = job("서버 고치기", "running")
te = D.new_thread(st, "서버 고치기", "plop")
D.attach(st, "job", e, te)
ak = st.add_ask("tool", "파일 고치기", "sed -i …", "claude", job_id=e, more={"say": "server.py 를 고치려고 해요"})
p = pub(te)
check("하는 일의 확인 카드: me·ask, 허용·거절", p["phase"] == "me" and p["need"]["kind"] == "ask" and [x["id"] for x in p["need"]["acts"]] == ["allow", "deny"], p.get("need"))
check("need.text 에 경로가 새지 않음", ".py" not in p["need"]["text"] or "server.py" in p["need"]["text"])

# ---- 6. 제목
t6 = D.new_thread(st, "알아보기", None)
check("자동 제목 바꾸기", F.set_title(st, t6, "출석부 앱 만들기") and D.thread(st, t6)["title"] == "출석부 앱 만들기" and D.thread(st, t6)["old_title"] == "알아보기")
F.set_title(st, t6, "내가 지은 이름", by="user")
check("사람이 지은 제목은 자동으로 안 바뀜", not F.set_title(st, t6, "다른 이름") and D.thread(st, t6)["title"] == "내가 지은 이름")
check("title_by=user 가 줄에 실림", pub(t6)["title_by"] == "user")
check("마크다운 기호·경로 거르기", F.plain("## **카드** 목록 `빠르게` [보기](/Users/a/b.html) /Users/me/x.md") == "카드 목록 빠르게 보기", F.plain("## **카드** 목록 `빠르게` [보기](/Users/a/b.html) /Users/me/x.md"))

# on_item: 새 줄은 line_title 로
f = job("카드 목록 속도 개선 시안 만들기")
nt = D.on_item(st, f, {"title": "카드 목록 속도 개선 시안 만들기", "line_title": "카드 목록 빠르게 하기", "line": None, "topic": ""}, {"title": "카드 목록 속도 개선 시안 만들기", "topic": ""})
check("새 줄 제목은 목표(line_title)", D.thread(st, nt)["title"] == "카드 목록 빠르게 하기")
g = job("고른 안으로 적용하기")
D.on_item(st, g, {"title": "고른 안으로 적용하기", "line_title": None, "line": nt, "topic": ""}, {"title": "고른 안으로 적용하기", "topic": ""})
check("잇는 일이 line_title null 이면 제목 그대로", D.thread(st, nt)["title"] == "카드 목록 빠르게 하기")
D.on_item(st, job("앱에도 넣기"), {"title": "앱에도 넣기", "line_title": "카드 목록 빠르게 하고 앱에 넣기", "line": nt, "topic": ""}, {"title": "앱에도 넣기", "topic": ""})
check("잇는 일이 목표를 다시 적으면 바뀜", D.thread(st, nt)["title"] == "카드 목록 빠르게 하고 앱에 넣기")

# 한 번 손보기(가짜 AI)
rows = F.retitle_lines(st)
fake = json.dumps({"items": [{"id": td, "title": "자료 모아 정리하기"}, {"id": t6, "title": "덮으면 안 됨"}]}, ensure_ascii=False)
got = F.retitle_once(st, lambda p: fake)
check("한 번 손보기: 자동 제목만 바뀜", D.thread(st, td)["title"] == "자료 모아 정리하기" and D.thread(st, t6)["title"] == "내가 지은 이름", got)
check("한 번만", F.retitle_once(st, lambda p: fake) is None)
F.retitle_undo(st)
check("되돌리기", D.thread(st, td)["title"] == "자료 모으기")

# ---- 7. 푸시 두 가지
F.PUSH_WAIT = 0.15
sent = []
st.notify_fns.append(lambda kind, title, text, extra: sent.append((kind, title, text, dict(extra))))
F.wrap_notify(st)

h = job("발표 자료 만들기", "running")
th = D.new_thread(st, "발표 자료 완성하기", None)
D.attach(st, "job", h, th)
st.finish_job(h, "발표 자료를 만들었어요.", None, "요약")
check("끝남 푸시는 바로 가지 않음", not [s for s in sent if s[0] == "done"])
time.sleep(0.4)
dn = [s for s in sent if s[0] == "done"]
check("새 결과 푸시: 제목은 줄 제목, 줄 번호 실림", len(dn) == 1 and dn[0][1] == "발표 자료 완성하기" and dn[0][3].get("thread") == th, dn)

sent.clear()
i1 = job("서버 옮기기", "running")
ti = D.new_thread(st, "서버 옮기기", "plop")
D.attach(st, "job", i1, ti)
i2 = job("옮긴 뒤 점검하기", "queued")
D.attach(st, "job", i2, ti)
st.finish_job(i1, "옮겼어요.", None, "요약")
time.sleep(0.4)
check("줄이 이어지는 가운데 걸음의 끝남은 보내지 않음", not [s for s in sent if s[0] == "done"], sent)

sent.clear()
k = job("플롭 고치기", "running")
tk = D.new_thread(st, "플롭 고치기", "plop")
D.attach(st, "job", k, tk)
st.finish_job(k, "고쳤어요.", None, "요약")
st.add_ask("올리기", "'플롭' 올릴까요", "올리기", "플롭", job_id=k, blocking=False, more={"ship": True, "does": ["앱에 넣기"]})
time.sleep(0.4)
kinds = [s[0] for s in sent]
check("끝나자마자 올릴까요가 붙으면 내 차례 하나만(끝남 푸시 없음)", kinds == ["ask"] and sent[0][3].get("thread") == tk, sent)
check("내 차례 푸시 제목은 줄 제목", sent[0][1] == "plop 고치기")   # tests-1211-words3 제목의 플롭 → plop

sent.clear()
m = job("새 판 만들기", "running")
tm = D.new_thread(st, "가계북 새 판", "가계북")
D.attach(st, "job", m, tm)
st.finish_job(m, "새 판을 올렸어요.", None, "요약")
F.add_checks(st, m, "확인할 것: 폰에서 켜 보기 | 새 판을 켜 봐 주세요")
time.sleep(0.4)
tu = [s for s in sent if s[0] == "turn"]
check("확인 부탁만 남으면 내 차례 푸시 없이 끝남 푸시 하나", not tu and [s[0] for s in sent] == ["done"] and sent[0][3].get("thread") == tm, sent)

# ---- 8. 가벼운 inbox(배지·state)는 전체와 같은 값, 할 일 가르기(가짜 AI)
F.bump()
full, light = F.inbox(st), F.inbox(st, full=False)
check("가벼운 inbox 숫자·새 결과가 전체와 같음", full["count"] == light["count"] and sorted(x["id"] for x in full["new"]) == sorted(x["id"] for x in light["new"]), (full["count"], light["count"]))
n = job("새 판 만들기 2", "done")
tn = D.new_thread(st, "새 판", None)
D.attach(st, "job", n, tn)
m1 = st.add_mine("폰에서 켜 보기", job_id=n, note="새 판을 켜 봐요")
st.x("UPDATE mine SET kind='check' WHERE id=?", (m1,))
F.bump()
check("확인 부탁이 남아도 내 차례가 아님", pub(tn)["phase"] != "me" and pub(tn)["need"] is None and F.look(st, F._jobs(st, tn))["text"] == "폰에서 켜 봐 주세요.", pub(tn))
F.bump()
check("배지 숫자도 따라옴", F.inbox(st, full=False)["count"] == F.inbox(st)["count"])


# ==== 3판 (명세 14-1·14-2·14-3) ====
print("\n3판", flush=True)
WORK = os.path.join(tmp, "work")
KINDS = {".png": ("image", "image/png"), ".mp4": ("video", "video/mp4"), ".html": ("html", "text/html"), ".md": ("text", "text/markdown")}
SHOTS = {}


class FakeH:
    @staticmethod
    def _result_file(rel):
        if not rel:
            return None
        p = rel if os.path.isabs(rel) else os.path.join(WORK, rel)
        k = KINDS.get(os.path.splitext(p)[1].lower())
        return (p, k[0], k[1]) if k and os.path.isfile(p) else None

    @staticmethod
    def _shots(ids):
        return {i: SHOTS[i] for i in ids if i in SHOTS}

    @staticmethod
    def _shots_public(jid, pairs):
        return [{"name": x["name"], "before": "/done/%s/shot/%db" % (jid, n), "after": "/done/%s/shot/%da" % (jid, n)} for n, x in enumerate(pairs)]

    @staticmethod
    def _explain_file(rel):
        return None


F._SRV["H"] = FakeH
for fn in ("플롭-1-찢김.png", "플롭-1-볼것.mp4"):
    open(os.path.join(WORK, "drafts", fn), "wb").write(b"x")

check("제목 꼴 → 부탁 문장", F.ask_sentence("", "가계북 찢김과 소리 확인") == "가계북 찢김과 소리가 괜찮은지 봐 주세요.", F.ask_sentence("", "가계북 찢김과 소리 확인"))
check("부탁 문장은 그대로", F.ask_sentence("오프닝 끝 찢김이 마음에 드는지 봐 주세요") == "오프닝 끝 찢김이 마음에 드는지 봐 주세요.")
check("하기·고르기 꼴", F.ask_sentence("", "볕에서 조명 고르기") == "볕에서 조명 골라 주세요." and F.ask_sentence("", "새 글꼴 확인하기") == "새 글꼴이 괜찮은지 봐 주세요.")

# 네 칸: 볼 것(영상) + 어디서 + 어떻게
v = job("가계북 종이 찢김 다듬기", "running")
tv = D.new_thread(st, "가계북 오프닝 다듬기", "가계북")
D.attach(st, "job", v, tv)
st.finish_job(v, "찢김을 다듬었어요.", None, "요약")
st.x("UPDATE jobs SET report=? WHERE id=?", (json.dumps({"head": "찢김을 더 부드럽게 했어요", "changes": [{"before": "뚝", "after": "스르륵"}]}, ensure_ascii=False), v))
txt = "확인할 것: 오프닝 끝에 종이가 찢어지는 모습과 소리가 마음에 드는지 봐 주세요. | drafts/플롭-1-볼것.mp4 (오프닝 끝), drafts/없는파일.png | 가계북 | 앱을 완전히 닫았다 다시 열면 오프닝이 나와요. 소리는 무음 스위치를 꺼야 들려요."
gv = F.add_checks(st, v, txt)
F.bump()
p = pub(tv)
nd = F.look(st, F._jobs(st, tv)) or {}
check("네 칸 → 새 결과, 부탁 문장은 결과의 한 줄", p["phase"] == "new" and p["need"] is None and nd.get("text") == "오프닝 끝에 종이가 찢어지는 모습과 소리가 마음에 드는지 봐 주세요.", nd)
check("show: 찍어 둔 영상(없는 파일은 뺌), 결과 창과 같은 길", [s["kind"] for s in nd.get("show") or []] == ["video"]
      and nd["show"][0]["url"] == "/done/%d/show/0" % v and nd["show"][0].get("caption") == "오프닝 끝", nd.get("show"))
check("where: how·label, 주소 모르는 앱은 url 없음", nd["where"]["how"].startswith("앱을 완전히") and nd["where"]["label"] == "가계북 열기" and "url" not in nd["where"]
      and nd["note"] == nd["where"]["how"], nd.get("where"))
check("sub 는 짧은 이름", nd["sub"] and len(nd["sub"]) <= 24, nd.get("sub"))
rep = json.loads(st.q("SELECT report FROM jobs WHERE id=?", (v,))[0]["report"])
check("보고 show_files 에 볼 것이 들어감", [x["path"] for x in rep.get("show_files") or []] == ["drafts/플롭-1-볼것.mp4"], rep.get("show_files"))
e = p.get("end") or {}
check("맺음 카드는 result, 볼 것이 그 안에 있음", e.get("kind") == "result" and [x["kind"] for x in e.get("show") or []] == ["video"] and e.get("head") == "찢김을 더 부드럽게 했어요"
      and e.get("changes_n") == 1 and e.get("job") == v, e)

# 주소가 있는 곳
w = F.make_where("https://shop.example.kr/login", "컴싸 회원 글을 열어 봐 주세요.")
check("주소면 url·label", w["url"] == "https://shop.example.kr/login" and w["label"] == "shop.example.kr 열기", w)

# 볼 것도 갈 곳도 없음 → 더 알아둘 것, 줄은 새 결과
x = job("설명 글 다듬기", "running")
tx = D.new_thread(st, "설명 글", None)
D.attach(st, "job", x, tx)
st.finish_job(x, "다듬었어요.", None, "요약")
gx = F.add_checks(st, x, "확인할 것: 글이 읽기 쉬운지 봐 주세요. | 없음 | 없음 | 없음")
F.bump()
repx = json.loads(st.q("SELECT report FROM jobs WHERE id=?", (x,))[0]["report"] or "{}")
check("볼 것·갈 곳 없음 → 내 차례 아님, 더 알아둘 것에 한 줄", not gx and ph(tx) == "new" and "글이 읽기 쉬운지 봐 주세요." in (repx.get("more") or []), (gx, ph(tx), repx))
check("끝난 줄의 맺음 카드는 result", (pub(tx).get("end") or {}).get("kind") == "result", pub(tx).get("end"))

# 고칠 곳을 말해 새 일이 붙으면 그 확인 부탁은 내려감(그 일이 이어 받음)
time.sleep(1.1)
v2 = job("찢김 소리 더 작게", "running")
D.attach(st, "job", v2, tv)
F.bump()
check("새 일이 붙으면 run(옛 확인 부탁은 내 차례에서 내려감)", ph(tv) == "run", pub(tv).get("need"))

# 지금까지 요약(가벼운 모델 가짜)
st.finish_job(v2, "소리를 줄였어요.", None, "요약")
st.x("UPDATE jobs SET report=? WHERE id=?", (json.dumps({"head": "찢김 소리를 절반으로 줄였어요"}, ensure_ascii=False), v2))
v3 = job("다시 확인용 판 만들기", "running")
D.attach(st, "job", v3, tv)
asked = []
s = F.sofar_rewrite(st, tv, lambda pr: asked.append(pr) or "**찢김**을 부드럽게 하고 소리를 줄였어요. 지금은 새 판을 만드는 중이에요.")
F.bump()
e = pub(tv).get("end") or {}
check("sofar: 끝난 걸음들을 묶은 요약(기호 걷음)", s and "**" not in s and e.get("kind") == "sofar" and e.get("head") == s and "찢김을 더 부드럽게" in asked[0], (s, e))

# 올릴까요 + 전후 화면
y = job("하단바 가림 고치기", "running")
ty = D.new_thread(st, "전시관 하단바", "가계북")
D.attach(st, "job", y, ty)
st.finish_job(y, "고쳤어요.", None, "요약")
SHOTS[y] = [{"name": "전시관", "전": "/b.jpg", "후": "/a.jpg"}]
st.add_ask("올리기", "올릴까요", "운영에 넣기", "전시관", job_id=y, blocking=False, timeout=3600, more={"ship": True, "does": ["운영에 넣기"]})
F.bump()
nd = pub(ty)["need"]
check("올릴까요에 전후 화면(pair)", nd["kind"] == "ship" and nd.get("show") and nd["show"][0]["kind"] == "pair" and nd["show"][0]["after"].endswith("0a"), nd)

# 줄 화면 items: opened·step·answer·moved
yid = st.add_ask("명령", "이 명령을 실행해도 될까요", "", "", job_id=y, blocking=True, timeout=3600)
st.x("UPDATE asks SET created=? WHERE id=?", (time.time() - 30, yid))
st.decide(yid, True)
items = D.thread_items(st, ty)
items.append({"kind": "talk", "id": 999, "who": "plop", "text": "옮겼어요", "at": time.time() + 5, "relocated": {"thread": tv, "title": "x"}})
out = F.flow_items(st, ty, items)
kinds = [i["kind"] for i in out]
check("items 맨 앞 opened", kinds[0] == "opened" and out[0]["at"], kinds)
stp = [i for i in out if i["kind"] == "step"]
check("step: 끝난 걸음 d·at·job", stp and stp[0]["s"] == "d" and stp[0]["job"] == y and stp[0]["at"], stp)
ans = [i for i in out if i["kind"] == "answer"]
check("answer: 사람이 답한 물음 한 줄", any(a["t"] == "이 명령을 실행해도 될까요 · 해도 돼요" for a in ans), ans)
check("answer: 고른 단추를 오른쪽 말로 보일 글", any(a.get("pick") == "해도 돼요" and a.get("q") == "이 명령을 실행해도 될까요" for a in ans), ans)
mv = [i for i in out if i["kind"] == "moved"]
check("moved: 옮긴 말 뒤에 옮긴 줄", mv and mv[0]["to"]["id"] == tv and mv[0]["to"]["title"] == "가계북 오프닝 다듬기", mv)
check("있던 items 차례는 그대로", [i for i in out if i["kind"] in ("talk", "job")] == items)
rec = {"round": 1, "state": "picked", "picked": "3", "picked_at": time.time(), "items": [{"key": "3", "name": "3", "path": "c.html"}]}
st.set("drafts:%d" % y, rec)
check("시안 고르기 · 3안", any(i.get("t") == "시안 고르기 · 3안" for i in F.flow_items(st, ty, D.thread_items(st, ty))))

# 걸음 진행·소식 줄
check("step_pos", F.step_pos([{"t": "4걸음 끝남", "s": "d"}, {"t": "가", "s": "d", "job": 1}, {"t": "나", "s": "r", "job": 2}, {"t": "다", "s": "w", "job": 3}])
      == {"step_i": 6, "step_n": 7, "step_t": "나"})
st.x("DELETE FROM kv WHERE k=?", (F.NEWS_KEY,))
F.add_news(st, tx)
F.add_news(st, tx)
lst = st.get(F.NEWS_KEY)
check("소식은 한 순간에 한 번", len(lst) == 1 and lst[0]["thread"] == tx and lst[0]["phase"] == "new", lst)
import datetime
now = datetime.datetime.now()
talk = [{"id": 1, "role": "me", "text": "앞", "at": (now - datetime.timedelta(minutes=5)).strftime("%H:%M"), "day": now.strftime("%Y-%m-%d")},
        {"id": 2, "role": "plop", "text": "딱지", "at": (now - datetime.timedelta(minutes=5)).strftime("%H:%M"), "day": now.strftime("%Y-%m-%d"),
         "line": {"id": tv, "title": "x"}}]
got = F.talk_news(st, talk)
nw = [d for d in got if d.get("kind") == "news"]
check("talk 에 kind news(line·text·at), 시간 자리", nw and got[-1] is nw[0] and nw[0]["line"]["id"] == tx and nw[0]["text"] and nw[0]["id"] < 0, got)
check("딱지 line 에 step_i·step_n·step_t", all(k in got[1]["line"] for k in ("step_i", "step_n", "step_t")), got[1]["line"])

# 내용 없이 거둬진 줄 숨기기
z = job("다른 곳에서 맡은 일", "canceled")
tz = D.new_thread(st, "빈 줄", None)
D.attach(st, "job", z, tz)
z2 = job("끝난 일 하나 있는 줄", "canceled")
tz2 = D.new_thread(st, "남길 줄", None)
D.attach(st, "job", z2, tz2)
st.x("UPDATE jobs SET summary='결과 있음' WHERE id=?", (z2,))
hid = F.hide_empty(st)
check("내용 없는 줄만 숨김", tz in hid and tz2 not in hid and D.thread(st, tz)["state"] == "hidden", hid)
check("되돌리기", F.unhide_empty(st, [tz]) == [tz] and D.thread(st, tz)["state"] != "hidden")

print("\n%d개 통과" % check.n)
