#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""결과 기록(resultlog-1204) 시험. 임시 DB 로만 돈다(서버·AI 를 켜지 않음). python3 tests/roundlog_1204_test.py"""
import json, os, sys, tempfile, time, types

HUB = os.environ.get("HUB_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HUB)
os.environ.setdefault("HUB_RAM_GATE", "0")
import store as S
import dispatch as D
import flow as F
import talkreply as T
import roundlog as R
import readable
import nextact
import shipgate

tmp = tempfile.mkdtemp(prefix="hubroundlog-")
st = S.Store(os.path.join(tmp, "hub.db"))
D.ensure(st)
F.ensure(st)
ok = 0


def check(name, cond, got=None):
    global ok
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or got is None else "  ← %r" % (got,)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok += 1


class FakeWorker:
    def _talk_split(self, *a):
        pass

    def _gate_rewrite(self, jid, conf, cat=None):
        return lambda p: '{"ack": "이어서 할게요.", "title": "둘째 차례"}'


class FakeH:
    def r_job(self, qs, jid):
        j = st.job(int(jid))
        rep = json.loads(j["report"]) if j.get("report") else {}
        return {"job": {"id": j["id"], "status": j["status"], "report": rep, "result_text": j.get("result_text")}}

    def _result_file(self, p):
        return None


END = {}


def r_one(h, qs, tid):
    t = D.thread(st, int(tid))
    d = D.thread_public(st, t, brief=False)
    d["items"] = F.flow_items(st, int(tid), D.thread_items(st, int(tid)))
    if END:
        d["end"] = dict(END)
    return d


srv = types.SimpleNamespace(STORE=st, WORKER=FakeWorker(), H=FakeH, ROUTES=[(r"/threads/(\d+)", "GET", r_one), (r"/jobs/(\d+)", "GET", FakeH.r_job)])
check("talkreply 붙이기", T.install(srv) is True)
check("roundlog 붙이기", R.install(srv) is True)
get_one = srv.ROUTES[0][2]

# ---- 1. 결과 글: 기계 줄 빼기, 표는 글 덩이로
said = ("세 시안을 카드 금박으로 바꿨어요.\n\n| | A | B |\n| --- | --- | --- |\n| 앞면 | 넓은 빛 | 금빛 결 |\n| 옆면 | 매끈 | 흐름 |\n\n"
        "- **앞면은 A와 B가 비슷해요.**\n- 확인한 범위: 브라우저에서만 봤어요.\n\n"
        "시안: A | 눌린 금박 | 그대로 | _AI작업실/drafts/a.html\n검토: Claude Opus 직접 돌려 봄 · 통과\n검토 확인: 통과 · 폴더에 3개")
c = R.clean_said(said)
check("기계 줄(시안·검토·검토 확인) 뺌", "시안:" not in c and "검토" not in c and "카드 금박" in c, c)
bl = R.said_blocks(said)
kinds = [b["t"] for b in bl]
check("said_blocks: 문단·표·목록", kinds == ["p", "table", "li", "li"], kinds)
check("표는 칸 그대로", bl[1]["rows"][0][1] == "A" and bl[1]["head"] is True, bl[1])
rep = {"said": said, "head": "x"}
readable.tidy_report(rep, "easy")
check("tidy_report 가 said_blocks 를 싣고 said 의 기계 줄을 뺌", rep.get("said_blocks") and "검토" not in rep["said"], rep)

# ---- 2. 문서 보기 정돈
md = ("# 플롭 429 · 긴 답 잘림\n\n## 원인\n| 증상 | 자리 | 까닭 |\n| --- | --- | --- |\n"
      "| 아이폰에서 아래가 잘림 | `RHome.swift` 199~201, `RSay.swift` 359~376 | 줄 자리로 늘 96 을 남겨 스크롤로 바뀜 |\n"
      "| 아이폰에서 3초 | `PlopWaterWeb.swift` 1307 `sayKeepSecs = 3.0` | 12-03 에 정한 값 |\n"
      "| 웹 머무는 시간 | 없음 | 저절로 넣는 기능이 없었음 |\n\n"
      "2. 7초(`TK_KEEP`, `tkKeep`): 답이 다 보인 뒤 7초 지나면 들어가요.\n\n## 기술 메모\n- `tkPin` 을 고침\n\n## 남은 것\n- 없음")
bl = readable.doc_blocks(md)
tb = next(b for b in bl if b["t"] == "table")
check("코드 자리뿐인 열은 뺌", [r[0] for r in tb["rows"]] == ["증상", "아이폰에서 아래가 잘림", "아이폰에서 3초", "웹 머무는 시간"] and len(tb["rows"][0]) == 2, tb)
li = next(b for b in bl if b["t"] == "li")
check("괄호 안 코드 이름만 있는 것은 괄호째 뺌", li["text"] == "7초: 답이 다 보인 뒤 7초 지나면 들어가요.", li)
check("줄 번호 뺌", "199" not in readable.inline("`RHome.swift` 199~201 를 고침"), readable.inline("`RHome.swift` 199~201 를 고침"))
fold = [b for b in bl if b.get("fold")]
check("기술 메모 머리는 접기", len(fold) == 1 and fold[0]["text"] == "기술 메모", fold)
inf = [b for b in bl if b.get("in_fold")]
check("접힌 칸은 그 머리 아래만", len(inf) == 1 and "고침" in inf[0]["text"], inf)
x = readable.inline("순서는 `플롭-435-시안.md`에, 코드는 `작업/적용예시.swift`를 보세요")
check("조사 붙은 파일 이름도 쉬운 말로", x == "순서는 글에, 코드는 코드를 보세요", x)
check("pro 수준은 그대로", "199" in readable.inline("`RHome.swift` 199~201", keep_paths=True))

# ---- 3. 차례별 결과 카드
t0 = time.time() - 3600
jid = st.add_job(1, "금박 시안 만들기", "금박 시안 만들기", "작업실", [{"t": "하기"}], status="planning")
st.x("UPDATE jobs SET created=?, status='running', started=? WHERE id=?", (t0, t0 + 5, jid))
tid = D.new_thread(st, "금박 은은하게", "MoneyBook")
st.x("UPDATE threads SET created=? WHERE id=?", (t0, tid))
D.attach(st, "job", jid, tid)
me1 = st.add_talk("me", "금박 시안 만들기")
st.x("UPDATE talk SET at=? WHERE id=?", (t0 + 0.2, me1))
D.attach(st, "talk", me1, tid)
st.finish_job(jid, "금박 시안 3개를 만들었어요.", None, "금박 시안 3개를 만들었어요.")
st.x("UPDATE done SET at=? WHERE job_id=?", (t0 + 900, jid))
st.x("UPDATE jobs SET finished=?, report=? WHERE id=?", (t0 + 900, json.dumps({"head": "첫 차례 머리글", "changes": [{"before": "없음", "after": "시안 3개"}]}, ensure_ascii=False), jid))

d = get_one(None, {"steps": ["2"]}, str(tid))
check("옛 앱(steps=2): 결과 카드 없음", not any(i["kind"] == "result" for i in d["items"]))
d = get_one(None, {"steps": ["3"]}, str(tid))
res = [i for i in d["items"] if i["kind"] == "result"]
check("새 앱: 첫 차례 결과 카드 하나(걸음 줄 대신)", len(res) == 1 and not any(i["kind"] == "step" and i.get("s") == "d" for i in d["items"]), d["items"])
check("결과 카드 내용", res[0]["latest"] and res[0]["round"] == 1 and "금박 시안 3개" in res[0]["head"] and res[0]["t"] == "금박 시안 만들기", res[0])

# 시안 고르기처럼 이어서 시킴 → 하는 중에도 첫 결과는 남는다
st.update_job(jid, status="queued", step=1, error=None, followup="B안으로 해 줘")
snap = st.get(R.SNAP % st.q("SELECT id FROM done WHERE job_id=?", (jid,))[0]["id"])
check("다시 돌기 전 보고를 남김", snap and snap["head"] == "첫 차례 머리글" and snap["changes"][0]["after"] == "시안 3개", snap)
st.x("UPDATE jobs SET status='running', started=? WHERE id=?", (time.time() - 20, jid))
d = get_one(None, {"steps": ["3"]}, str(tid))
res = [i for i in d["items"] if i["kind"] == "result"]
run = [i for i in d["items"] if i["kind"] == "step" and i.get("s") == "r"]
check("하는 중: 첫 결과 카드 그대로 + 둘째 차례 하는 중 줄", len(res) == 1 and len(run) == 1 and run[0]["round"] == 2, d["items"])
check("하는 중에는 단추 없음", "next" not in res[0], res[0])

# 둘째 차례 끝 → 보고가 덮여도 첫 결과는 남긴 그대로
st.finish_job(jid, "B안을 카드에 넣었어요. 아직 올리기 전이에요.", None, "B안을 카드에 넣었어요. 아직 올리기 전이에요.")
st.x("UPDATE jobs SET report=? WHERE id=?", (json.dumps({"head": "B안을 카드에 넣었어요. 아직 올리기 전이에요."}, ensure_ascii=False), jid))
END.update({"kind": "result", "job": jid, "head": "B안"})
d = get_one(None, {"steps": ["3"]}, str(tid))
res = [i for i in d["items"] if i["kind"] == "result"]
check("두 차례 결과 카드가 차례대로", [r["round"] for r in res] == [1, 2] and [r["latest"] for r in res] == [False, True], res)
check("첫 결과는 그때 보고(덮인 보고 아님)", res[0]["head"] == "첫 차례 머리글" and res[0]["changes"][0]["after"] == "시안 3개", res[0])
check("마지막 결과에 '올리기' 단추가 맨 앞", (res[1].get("next") or [{}])[0].get("id") == "ship", res[1].get("next"))
check("줄 화면 단추에 '이어서 말하기'는 없음", not any(b.get("do") == "write" for b in res[1].get("next") or []), res[1].get("next"))
check("맺음 카드는 inline 표시", d["end"].get("inline") is True, d["end"])
d2 = get_one(None, {}, str(tid))
check("옛 앱: 맺음 카드 inline 없음·결과 카드 없음", not d2["end"].get("inline") and not any(i["kind"] == "result" for i in d2["items"]))

# ---- 4. 바로 올리기
j = st.job(jid)
nx = nextact.for_done({"id": jid, "title": j["title"], "summary": "B안"}, {"head": "B안을 넣었어요. 아직 올리기 전이에요."}, {"cards": {}, "result_text": ""})
check("결과 화면 단추: 올리기 먼저, 하나만 강조", nx[0]["id"] == "ship" and nx[0]["text"] == R.SHIP_SAY and sum(1 for b in nx if b.get("primary")) == 1, nx)
nx = nextact.for_done({"id": jid, "title": j["title"], "summary": "B안"}, {"head": "B안을 운영에 올리고 확인했어요."}, {"cards": {}, "result_text": ""})
check("이미 올렸으면 올리기 없음", not any(b["id"] == "ship" for b in nx), nx)
st.update_job(jid, status="queued", step=1, followup=R.SHIP_SAY)
fu = st.job(jid)["followup"]
check("단추로 온 말은 올리기 허락으로", fu.startswith("[올리기 허락]") and "결과 화면 '올리기' 단추로" in fu, fu[:120])
check("ship_ok 를 둠(한 번 더 묻지 않음)", (st.get(shipgate.SHIP_OK % jid) or {}).get("by") == "button")
st.x("UPDATE jobs SET status='done', finished=? WHERE id=?", (time.time(), jid))
st.set(shipgate.SHIP_OK % jid, {"at": time.time() + 5, "by": "button"})
nx = nextact.for_done({"id": jid, "title": j["title"], "summary": "B안"}, {"head": "아직 올리기 전이에요."}, {"cards": {}, "result_text": ""})
check("올리기 차례 바로 뒤에는 단추를 다시 띄우지 않음", not any(b["id"] == "ship" for b in nx), nx)
# 플롭-600 실제 모양: 누른 시각(ship_ok)은 차례 시작 전이고 끝나면 지워진다. 잘 끝난 올리기 차례는 ship_done 으로 안다
fin = time.time()
st.x("UPDATE jobs SET status='done', finished=? WHERE id=?", (fin, jid))
st.set(shipgate.SHIP_OK % jid, None)
st.set(shipgate.SHIP_DONE % jid, {"at": fin, "finished": fin})
nx = nextact.for_done({"id": jid, "title": j["title"], "summary": "B안"}, {"head": "새 판으로 바꿨어요. 올리기 전 상태는 백업해 뒀어요."}, {"cards": {}, "result_text": "올리기 전 상태는 백업해 뒀어요."})
check("잘 올린 차례 결과에는 '올리기 전' 말이 있어도 단추 없음", not any(b["id"] == "ship" for b in nx), nx)
st.x("UPDATE jobs SET finished=? WHERE id=?", (fin + 600, jid))   # 그 뒤 다른 고침을 한 차례가 또 끝남
nx = nextact.for_done({"id": jid, "title": j["title"], "summary": "B안"}, {"head": "글자 크기를 고쳤어요. 아직 올리기 전이에요."}, {"cards": {}, "result_text": ""})
check("올린 뒤 새로 고친 차례에는 단추가 다시 보임", nx[0]["id"] == "ship", nx)
# 표시(ship_done)가 없는 지난 일: 마지막 차례 바로 앞의 '올리기' 쪽지와 결과 글로 판단 (일 #564 꼴, 손으로 고르지 않고 실제 판단 길)
st.set(shipgate.SHIP_DONE % jid, None)
st.x("UPDATE jobs SET finished=? WHERE id=?", (fin, jid))
check("쪽지로 올리기 차례를 알아봄", shipgate.ship_round_by_notes(st, st.job(jid)))


def round_end(head, text):
    st.x("UPDATE jobs SET report=?, result_text=? WHERE id=?", (json.dumps({"head": head}, ensure_ascii=False), text, jid))
    return nextact.for_done({"id": jid, "title": j["title"], "summary": head}, {"head": head}, {"cards": {}, "result_text": text})


nx = round_end("운영 중인 책장에 이번 일 변경이 들어간 것을 확인했어요.", "근거: 올리기 전 자료 백업이 있고, 새 표도 들어갔어요.")
check("#564 꼴: 올리기 차례 뒤 '올리기 전 자료 백업' 말로 단추가 다시 뜨지 않음", not any(b["id"] == "ship" for b in nx), nx)
nx = round_end("권한이 막혀 아직 못 올렸어요.", "권한이 막혀 아직 못 올렸어요. 올리기 전 상태는 백업해 뒀어요.")
check("승인 뒤 실패한 지난 결과는 새 승인 없이 막힘", all(b["id"] != "ship" for b in nx) and shipgate.last_outcome(st, jid) == "blocked", nx)
nx = round_end("서버는 이미 올렸고, 아이폰 앱은 권한 거절로 아직 못 올렸어요.", "서버는 이미 올렸고, 아이폰 앱은 권한 거절로 아직 못 올렸어요.")
check("일부만 올린 차례에도 중복 승인 없음", all(b["id"] != "ship" for b in nx) and not shipgate.shipped_last(st, jid), nx)

head = "이미 처리된 상태이며 추가 변경이 없어 새로 수정하거나 배포하지 않았어요."
no_change = head + "\n바뀐 것: 없음\n근거: 변경·삭제 파일이 모두 0개였어요."
nx = round_end(head, no_change)
check("변경 파일이 0개면 배포하지 않았다는 말이 있어도 단추 없음", not any(b["id"] == "ship" for b in nx), nx)
deployed = "운영판에 이미 반영됐어요. 이번에는 다시 배포하지 않았어요."
nx = round_end(deployed, deployed)
check("이미 운영판에 반영됐으면 단추 없음", not any(b["id"] == "ship" for b in nx), nx)
nx = round_end(head, no_change + "\n올리기: 앞서 만든 앱 판 설치 | 설치하고 실행해요.")
check("승인한 차례에 올리기 줄이 남아도 재승인 없음", not any(b["id"] == "ship" for b in nx), nx)
st.x("UPDATE jobs SET finished=?, notes='[]' WHERE id=?", (fin + 1200, jid))
nx = round_end(head, no_change + "\n올리기: 새로 준비한 앱 판 설치 | 설치하고 실행해요.")
check("이번 차례 변경이 없어도 남은 설치를 명시했으면 단추 표시", nx and nx[0]["id"] == "ship", nx)

# ---- 5. 결과 화면(GET /jobs/:id) 옛 결과도 said_blocks
st.x("UPDATE jobs SET report=?, result_text=? WHERE id=?", (json.dumps({"head": "h", "said": "가 · 나"}, ensure_ascii=False),
     "말이에요.\n\n| | A | B |\n| --- | --- | --- |\n| 앞 | 1 | 2 |\n\n검토: 통과\n요약: 끝", jid))
out = srv.ROUTES[1][2](FakeH(), None, str(jid))
sb = out["job"]["report"].get("said_blocks") or []
check("옛 결과는 result_text 로 글 덩이", [b["t"] for b in sb] == ["p", "table"], sb)

print("\n모두 통과: %d" % ok)
