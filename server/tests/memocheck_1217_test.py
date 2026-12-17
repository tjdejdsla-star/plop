#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""메모·일정 점검(2026-12-17)에서 찾은 틀린 동작을 다시 안 틀리게 지킨다. 임시 폴더·가짜 AI 만 쓴다:
  python3 tests/memocheck_1217_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time
from datetime import datetime

os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ.setdefault("PLOP_LANG", "ko")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="memocheck1217-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True}, "notify": {"quiet": ""}, "memo": {"rest_hours": 0}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import dispatch, flow, linkmemo, rules, store  # noqa: E402

NOW = datetime(2026, 12, 17, 15, 0)


def due(t):
    d = rules.due(t, NOW)
    return d and (d["day"], d["time"], d["rest"])


print("1. 숫자로 적은 날짜")
check("12/24 저녁 7시는 오늘이 아니라 24일", due("12/24 저녁 7시 가족 모임") == ("2026-12-24", "19:00", "가족 모임"), due("12/24 저녁 7시 가족 모임"))
check("12.24 도 날짜", due("12.24 가족 모임") == ("2026-12-24", None, "가족 모임"), due("12.24 가족 모임"))
check("12/24(목) 의 요일 표시는 제목에 안 남음", due("크리스마스 12.25(금) 약속") == ("2026-12-25", None, "크리스마스 약속"), due("크리스마스 12.25(금) 약속"))
check("지난 날짜는 다음 해", due("1/5 치과") == ("2027-01-05", None, "치과"), due("1/5 치과"))
check("12/31까지", due("12/31까지 서류 내기") == ("2026-12-31", None, "서류 내기"), due("12/31까지 서류 내기"))
for t in ("버전 2.0.1 올리기", "1.5배 속도로 보기", "피자 1/2 조각", "3/4 정도 끝냄", "책 2/3 읽음", "평점 4.5 맛집", "사진 3.2 MB 줄이기", "13/1 뭐"):
    check("날짜가 아닌 수: " + t, due(t) is None, due(t))
check("흔한 분수도 뒤에 때 말이 오면 날짜", due("1/2 오전 10시 병원") == ("2027-01-02", "10:00", "병원"), due("1/2 오전 10시 병원"))
check("'5일 치과'는 날짜, '5일치 약'은 기간", due("1월 5일 치과") == ("2027-01-05", None, "치과") and due("5일치 약 받기") is None and due("5일간 여행 준비") is None,
      (due("1월 5일 치과"), due("5일치 약 받기"), due("5일간 여행 준비")))
check("말로 적은 때는 그대로", due("내일 3시 치과") == ("2026-12-18", "15:00", "치과") and due("12월 24일 저녁 7시 가족 모임") == ("2026-12-24", "19:00", "가족 모임"))

st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)
flow.ensure(st)
linkmemo.ensure(st)
linkmemo._FETCH_FN = lambda u: {"title": "", "excerpt": "", "source": ""}
linkmemo._YT_META_FN = lambda v: None
import memo  # noqa: E402

memo.ensure(st)
THINK = {"title": "", "gist": "요지", "line": "한 줄 생각", "where": "아직 없어요", "step": "해 볼 한 걸음", "read": "ok"}
memo._ASK = lambda worker, store_, m, prompt, drop: (json.dumps(THINK, ensure_ascii=False), "시험")


class W:
    store, hub_url = st, ""
    wake = type("E", (), {"set": lambda s: None})()


w = W()
memo._S.update(store=st, worker=w)

print("2. 링크 메모 제목")
U = "https://www.instagram.com/reel/abc123/"
THINK["title"] = "겨울 화분 물 주는 법"
a = memo.capture(st, U)["items"][0]["id"]
check("처음엔 주소가 제목", memo.row(st, a)["title"] == "instagram.com" and memo._bare_title(memo.row(st, a)), memo.row(st, a)["title"])
check("읽으면 읽은 제목", memo.ponder(st, w, a) and memo.row(st, a)["title"] == "겨울 화분 물 주는 법", memo.row(st, a)["title"])
got = memo.capture(st, U)
check("같은 링크를 다시 보내도 제목이 주소로 덮이지 않음", got["again"] and memo.row(st, a)["title"] == "겨울 화분 물 주는 법", memo.row(st, a)["title"])
check("다시 볼 때는 다시 본다고 답함", got["say"] == "전에 담아 둔 거예요. 다시 볼게요." and memo.row(st, a)["redo"] == 1, got["say"])
THINK.update(title="", read="none")
b = memo.capture(st, "https://www.instagram.com/p/zzz999/ 이 배치 따라 해 보기")["items"][0]["id"]
memo.ponder(st, w, b)
check("끝내 못 읽으면 함께 적은 말이 제목", memo.row(st, b)["title"] == "이 배치 따라 해 보기", memo.row(st, b)["title"])
c = memo.capture(st, "https://www.instagram.com/p/nnn000/")["items"][0]["id"]
memo.ponder(st, w, c)
check("적은 말도 없으면 주소 그대로", memo.row(st, c)["title"] == "instagram.com", memo.row(st, c)["title"])
THINK.update(title="나중에 읽힌 제목", read="ok")
memo.ponder(st, w, c)
check("나중에 읽히면 그때 제목이 붙음", memo.row(st, c)["title"] == "나중에 읽힌 제목", memo.row(st, c)["title"])
n1 = memo.capture(st, "직접 적은 제목은 그대로")["items"][0]["id"]
memo.ponder(st, w, n1)
check("직접 적은 메모 제목은 안 바뀜", memo.row(st, n1)["title"] == "직접 적은 제목은 그대로", memo.row(st, n1)["title"])

print("3. 예전에 주소로 남은 제목 한 번 고치기")
old1 = linkmemo.save_memo(st, url="https://youtu.be/old11111111", title="youtu.be")["item"]["id"]
old2 = linkmemo.save_memo(st, url="https://youtu.be/old22222222", title="youtu.be")["item"]["id"]
old3 = linkmemo.save_memo(st, url="https://example.com/fine", title="멀쩡한 제목")["item"]["id"]
st.x("UPDATE memos SET state='kept', think=?, redo=0 WHERE id=?", (json.dumps({"title": "읽어 둔 제목"}, ensure_ascii=False), old1))
st.x("UPDATE memos SET state='kept', think='{}', redo=0 WHERE id=?", (old2,))
st.x("UPDATE memos SET state='kept', redo=0 WHERE id=?", (old3,))
st.set("memo_bare_titles", None)
memo.migrate(st)
check("읽어 둔 제목이 있으면 바로 붙임", memo.row(st, old1)["title"] == "읽어 둔 제목", memo.row(st, old1)["title"])
check("없으면 담아 둔 것만 다시 읽게", memo.row(st, old2)["redo"] == 1 and memo.row(st, old3)["redo"] == 0 and memo.row(st, old3)["title"] == "멀쩡한 제목")
check("한 번만 돎", bool(st.get("memo_bare_titles")))

print("4. 적용한 메모를 접었다 다시 담기")
st.x("UPDATE memos SET state='applied', applied=? WHERE id=?", (json.dumps({"line": "물 주기", "to": "remind", "at": time.time()}, ensure_ascii=False), a))
memo.fold(st, a, True)
check("접힘", memo.row(st, a)["state"] == "folded")
memo.fold(st, a, False)
check("다시 담으면 적용함으로 돌아감(담아 둠 아님)", memo.row(st, a)["state"] == "applied", memo.row(st, a)["state"])
got = memo.capture(st, U)
check("적용한 링크를 다시 보내면 사실대로 답함", got["say"] == "전에 담아서 이미 적용한 거예요." and memo.row(st, a)["state"] == "applied"
      and memo.row(st, a)["redo"] == 0 and memo.row(st, a)["title"] == "겨울 화분 물 주는 법", (got["say"], memo.row(st, a)))
memo.fold(st, a, True)
got = memo.capture(st, U)
check("접어 둔 적용 메모를 다시 보내도 적용함", memo.row(st, a)["state"] == "applied" and got["say"] == "전에 담아서 이미 적용한 거예요.", memo.row(st, a)["state"])
memo.fold(st, n1, True)
memo.fold(st, n1, False)
check("적용한 적 없는 메모는 담아 둠으로", memo.row(st, n1)["state"] == "kept")

print("5. 접은 메모에 덧붙이기")
memo.fold(st, n1, True)
r = memo.add_note(st, n1, "이건 봄에 해 보면 어때?")
row = memo.row(st, n1)
check("덧붙이면 다시 담겨 plop 이 봄", r["ok"] and row["state"] == "kept" and row["archived"] == 0 and row["redo"] == 1, row)
check("기록에 다시 담았다고 남음", any("다시 담아 뒀어요" in x.get("text", "") for x in json.loads(row["log"])), row["log"])
check("다음에 볼 메모로 잡힘", (memo.next_job(st) or [None])[0] == n1, memo.next_job(st))

print("6. '할 일: …'로 적은 메모 제목")
import keep  # noqa: E402
got = keep.put(st, "할 일: 빨래 돌리기")
mrow = memo.row(st, got["memo"])
check("제목엔 머리말이 안 남고 적은 말은 그대로", got["to"] == "memo" and mrow["title"] == "빨래 돌리기" and "빨래 돌리기" in (mrow["body"] or ""), mrow)

print("\n모두 통과 (%d개)" % ok_n)
