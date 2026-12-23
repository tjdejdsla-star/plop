"""설치한 결과, 설치 전 기록과 이어 시킨 일. 임시 DB만 사용한다."""
import json
import os
from pathlib import Path
import sys
import tempfile
import time
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
root = Path(tempfile.mkdtemp(prefix="plop-app-receipts-"))
os.environ.update(PLOP_DATA=str(root), PLOP_CONFIG=str(root / "config.json"), PLOP_RAM_GATE="0")
import app_receipts as receipts
import dispatch
import flow
import roundlog
import status
from store import Store

s = Store(str(root / "plop.db"))
dispatch.ensure(s)
flow.ensure(s)


class Handler:
    def r_job(self, qs, jid):
        j = s.job(int(jid))
        return {"job": dict(s.job_public(j), result_text=j["result_text"])}


srv = SimpleNamespace(STORE=s, H=Handler, ROUTES=[(r"/jobs/(\d+)", "GET", Handler.r_job)])
assert roundlog.install(srv)
title = "사진 첨부 간격 조정"
tid = dispatch.new_thread(s, title, "plop")
jid = s.add_job(1, title, title, "일", [{"t": "하기"}], status="planning")
dispatch.attach(s, "job", jid, tid)
confirmed = "사진 첨부 간격을 수정해 아이폰과 맥에 설치했어요."
missed = "설치와 기기 측정이 남았어요."
change = {"before": "겹침", "after": "버튼 간격 확보"}
text = "설치 요청을 전달했어요.\n\n| 위치 | 크기 |\n| --- | --- |\n| 메뉴 | 44 |"


def finish(head):
    s.update_job(jid, status="running", started=time.time(),
                 report=json.dumps(dict(head=head, missed=missed, said=text, changes=[change], evidence=["사진"])))
    s.finish_job(jid, head, "drafts/test.md", text)


def detail():
    return Handler().r_job({}, str(jid))["job"]


def public():
    return dispatch.thread_public(s, dispatch.thread(s, tid), brief=False)


finish("웹에 적용했어요.")
s.update_job(jid, status="planning")
finish("설치 요청을 전달했어요.")
flow.appfix_mark(s, jid, "private/request.md")
assert public()["pending_app"] and detail()["report"]["missed"] == missed
before = s.job(jid)
record = flow.appfix_in(s, jid, "202612130158", summary=confirmed, notify=False)
latest, first = s.state()["done"]
assert record["done_id"] == latest["done_id"] != first["done_id"]
assert latest["report"]["head"] == latest["summary"] == confirmed
assert latest["report"]["changes"] == [change] and "missed" not in latest["report"]
assert "report" not in first and first["summary"] == "웹에 적용했어요."
assert latest["app_delivery"].keys() == {"build", "in_at"} and "app_delivery" not in first
d = detail()
rep = d["report"]
assert d["result"] == {"summary": confirmed, "path": "drafts/test.md"}
assert rep["head"] == confirmed and rep["evidence"] == ["사진"]
assert rep["before_install"] == missed and "missed" not in rep
assert rep["said"].count("설치 전 작업 기록") == 1 and missed in rep["said"] and text in rep["said"]
assert "202612130158" in rep["said_blocks"][0]["text"] and any(b["t"] == "table" for b in rep["said_blocks"])
assert d["result_text"] == text and "private/request.md" not in json.dumps(d)
assert all(s.job(jid)[k] == before[k] for k in ("report", "summary", "result_text", "path"))
assert public()["last"] == public()["end"]["head"] == confirmed
item = dispatch.thread_items(s, tid)[0]
assert item["summary"] == confirmed and "missed" not in item
assert [r["head"] for r in roundlog.result_items(s, tid)] == ["웹에 적용했어요.", confirmed]
with patch.dict(sys.modules, sessions=SimpleNamespace(text=lambda **kw: "")):
    view = status.text(s, with_time=False)
assert "이전 결과 1건" in view and view.count(confirmed) == 1 and "설치 요청을 전달" not in view
print("PASS pending, confirmed, detail, table, document, previous round, thread, daily summary")

legacy = dict(record)
legacy.pop("done_id")
s.set("appfix", {str(jid): legacy})
assert s.state()["done"][0]["summary"] == detail()["report"]["head"] == confirmed
assert receipts.confirmed({str(jid): record}, jid, 1, first["done_id"]) is None
assert not receipts.confirmed({str(jid): dict(record, in_at=None)}, jid, 1)
assert not receipts.confirmed({str(jid): dict(record, state="wait")}, jid, 1)
assert not receipts.confirmed({str(jid): record}, jid + 1, 1)
route = {"kind": "route", "text": "끝났어요", "at": time.time() + 10,
         "extra": {"trace": {"jobs": [{"id": jid, "status": "done"}]}}}
flow.appfix_present(s, {"talk": [route]})
assert route["text"] == "끝났어요"
route["at"] = before["finished"]
flow.appfix_present(s, {"talk": [route]})
assert route["text"] == confirmed
print("PASS legacy, wrong round, incomplete record, another job")

s.update_job(jid, status="planning")
assert "app_delivery" not in detail()
finish("다음 수정은 새로 확인해요.")
later = detail()
assert "app_delivery" not in later and later["report"]["missed"] == missed
assert later["report"]["head"] == s.state()["done"][0]["summary"] == public()["last"] == "다음 수정은 새로 확인해요."
assert [r["head"] for r in roundlog.result_items(s, tid)] == ["웹에 적용했어요.", confirmed, "다음 수정은 새로 확인해요."]
print("PASS continuation, history and unchanged raw report")
