"""plop 사본·시안·올리기·새 판 통합 시험. 임시 원본과 가짜 설치 명령만 사용한다."""
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
tmp = tempfile.TemporaryDirectory(prefix="plop-release-")
root = Path(tmp.name).resolve()
live = root / "plop"
(live / "web").mkdir(parents=True)
(root / "data").mkdir()
os.environ.update(PLOP_WORK_DIR=str(root), PLOP_DATA=str(root / "data"), PLOP_CONFIG=str(root / "data/config.json"),
                  PLOP_FIXWS_ROOT=str(root / "copies"), PLOP_RAM_GATE="0", PLOP_SELF_RESTART="0")
import appupdate, choice, dispatch, drafts, fixrelease, fixws, flow, nextact, roundlog, server, shipgate, store, worker

worker.HERE = server.HERE = str(live)
db = server.STORE = store.Store(str(root / "data/test.db"))
dispatch.ensure(db)
flow.ensure(db)
w = server.WORKER = worker.Worker.__new__(worker.Worker)
w.store, w.restart_wanted, w.wake = db, None, threading.Event()
w.hooks = worker.hooks.table(("_run_one",))
drafts.install(server)
with open(os.environ["PLOP_CONFIG"], "w") as cfg:
    json.dump({"next_actions": {"fill_off": True}, "work_dir": str(root)}, cfg)
server.config.reload()
nextact.install(server)
server._full_state_core = db.state
shipgate.install(server)
roundlog.install(server)
appupdate.QUIET = 0
apps = root / "apps"
apps.mkdir()
web = live / "web/index.html"
web.write_text("처음")
targets = []
for key in ("plop-mac", "plop-iphone", "plop-windows", "other"):
    script, result = root / (key + ".sh"), root / (key + ".txt")
    script.write_text('echo "실행 $PLOP_OWNER" >> "%s"\n' % result)
    targets.append(dict(key=key, name=key, dirs=[str(apps)], cmd=["/bin/bash", str(script)],
                        result=str(result), ok="실행", opened="실행"))
up = w.app_updater = appupdate.Updater(db, w, targets)


def start(raw, edit=True):
    jid = db.add_job(None, raw, raw, "작업실", [], status="running", body=worker.PLOPFIX_TAG + raw)
    db.update_job(jid, started=time.time() - 1)
    if edit:
        (apps / "common").write_text(raw)
        db.add_ask("파일", "고치기", "", raw, job_id=jid, tool_input={"file_path": str(apps / "common")})
        db.decide(db.q("SELECT max(id) FROM asks")[0][0], True)
    ws = Path(fixws.prepare(str(live), jid))
    (ws / "web/index.html").write_text(raw)
    return jid, ws


def finish(jid, text):
    j = db.job(jid)
    db.update_job(jid, followup=None)
    assert fixrelease.finish(w, j, text) is not None
    db.finish_job(jid, "결과를 준비했어요.", None, text)


def buttons(jid):
    done = next(d for d in db.state()["done"] if d.get("id") == jid)
    return [a for a in nextact.for_done(done, {}, {}) if a["id"] == "ship"]


def client_state(agent):
    h = server.H.__new__(server.H)
    h.command, h.path = "GET", "/state"
    h.headers = {"User-Agent": agent, "Host": "127.0.0.1"}
    h.wfile = io.BytesIO()
    h.send_response = h.send_header = h.end_headers = lambda *a: None
    h.route("GET")
    return json.loads(h.wfile.getvalue())["done"][0]


def drain(expected):
    for _ in range(3):
        up.tick()
        for _ in range(200):
            if not up.busy:
                break
            time.sleep(.01)
        assert not up.busy
    assert not up.st()["queue"] and not up.st()["asks"]
    for t in targets:
        result = Path(t["result"])
        if t["key"] == "other":
            assert not result.exists()
        else:
            assert result.read_text().splitlines() == expected, t["key"]


def read_web(agent):
    h = server.H.__new__(server.H)
    h.command, h.headers = "GET", {"User-Agent": agent}
    h.wfile = io.BytesIO()
    h.send_response = h.send_header = h.end_headers = lambda *a: None
    h.r_index({})
    return h.wfile.getvalue().decode().splitlines()[-1]


jid, ws = start("글 잘림 오류 고쳐 줘")
finish(jid, "확인할 것: 글 끝까지 보이는지 봐 주세요. | 예시 | 없음 | 없음")
assert not buttons(jid) and not db.q("SELECT id FROM asks WHERE status='pending'")
assert read_web("Mozilla") == read_web("Windows NT 10.0 WebView2") == "글 잘림 오류 고쳐 줘"
drain(["실행 0"])
print("통과  작은 수정은 묻지 않고 웹 응답을 갱신하고 해당 앱만 자동 실행")

before = web.read_text()
jid, ws = start("디자인은 먼저 보여 줘")
(ws / "change.py").write_text("value = 1")
handoff = root / flow._appfix_rel(jid)
handoff.parent.mkdir(parents=True, exist_ok=True)
handoff.write_text("앱 담당 전달 시험")
finish(jid, "올리기: 화면을 다듬었어요 | 새 화면과 이전 화면을 비교했어요.\n다시 켜기: 필요")
assert not w.restart_wanted and not flow.appfix_check(db, jid, str(root)) and not flow.appfix_list(db)
assert web.read_text() == before and not (live / "change.py").exists()
rec = fixrelease.state(db, jid)
need = flow._need(db, [db.job(jid)], [jid])
assert need["kind"] == "ship" and need["acts"][0]["label"] == "올리기"
pending = [a for a in db.state()["asks"] if a["id"] == rec["aid"]]
assert len(pending) == 1 and need["ref"] == "ask:%d" % pending[0]["id"]
assert pending[0]["why"] and "if_yes" not in pending[0]
assert (pending[0]["yes_label"], pending[0]["no_label"]) == ("올리기", "나중에")
assert [a["call"]["path"] for a in need["acts"]] == ["/ask/%d" % rec["aid"]] * 2
assert len(buttons(jid)) == 1
btn = buttons(jid)[0]["text"]
agents = ["Mozilla/5.0", "Mozilla/5.0 (Windows NT 10.0)", "plop/123", "Hub/123"]
for agent in agents:
    assert [b["text"] for b in client_state(agent)["next"] if b["id"] == "ship"] == [btn]
s = up.st()
s["always"] = s["queue"] = list(rec["keys"])
up.save(s)
up.tick(time.time() + 86400)
assert not up.busy and len(up.st()["queue"]) == 3
assert db.decide(rec["aid"], False) and buttons(jid) and web.read_text() == before
assert not fixrelease.button(w, jid, btn + "0")
print("통과  승인 전·미루기·예약·늘 바로·잘못된 승인 번호에서 합치기와 설치 보류")
h = server.H.__new__(server.H)
h.body = lambda limit=server.MAX_BODY: {"text": btn}
assert h.r_job_act({}, str(jid), "followup")["ok"]
assert w.restart_wanted == jid and len(flow.appfix_list(db)) == 1
assert not buttons(jid) and not fixrelease.button(w, jid, btn)
assert read_web("Mozilla") == read_web("Windows NT 10.0 WebView2") == "디자인은 먼저 보여 줘"
assert not db.get(shipgate.SHIP_OK % jid)
drain(["실행 0", "실행 1"])
print("통과  결과 단추 한 번으로 웹·서버 합치기, 담당 전달, 맥·아이폰·윈도우 시험 설치 각 한 번")
for agent in agents:
    assert not any(b["id"] == "ship" for b in client_state(agent)["next"])
assert len(db.get("fixrelease_checks")[str(jid)]["waiting"]) == 4
fixrelease.STARTED = time.time()
for agent in agents:
    assert client_state(agent)["id"] == jid
    assert client_state(agent)["id"] == jid
assert str(jid) not in db.get("fixrelease_checks")
assert sum("첫 상태" in n["t"] for n in db.job(jid)["notes"]) == 4
print("통과  재시작 전 응답 제외, 재시작 후 네 종류의 상태 전송을 한 번씩 기록")

assert drafts.want("홈 시안 두 개 보여 줘", fix=True) == 2
jid, ws = start("시안 두 개를 보여 줘", False)
for name in ("A", "B"):
    (root / (name + ".html")).write_text(name)
finish(jid, "시안: A | 첫째 | A.html\n시안: B | 둘째 | B.html\n올리기: 아직 안 됨")
assert not buttons(jid) and flow._need(db, [db.job(jid)], [jid])["kind"] == "pick"
assert web.read_text() == "디자인은 먼저 보여 줘"
drafts.pick(db, jid, "B")
(ws / "web/index.html").write_text("선택한 B")
finish(jid, "선택한 안을 준비했어요.")
assert web.read_text() != "선택한 B" and buttons(jid)
aid = fixrelease.state(db, jid)["aid"]
h.body = lambda limit=server.MAX_BODY: {"allow": True}
assert h.r_ask({}, str(aid))["ok"] and not db.decide(aid, True)
assert web.read_text() == "선택한 B" and not buttons(jid)
print("통과  시안 먼저, 고른 결과를 승인한 뒤에만 반영, 중복 누름 방지")

jid, ws = start("승인 후 반영해 줘", False)
finish(jid, "준비했어요.")
(ws / "web/index.html").write_text("다른 내용")
db.decide(fixrelease.state(db, jid)["aid"], True)
assert web.read_text() == "선택한 B" and db.job(jid)["status"] == "queued"
print("통과  미리 본 결과가 바뀌면 이전 승인으로 반영하지 않음")

jid, ws = start("선택할 변경", False)
aid, error = choice.create(db, jid, "어느 쪽인가요?", [{"label": "왼쪽"}, {"label": "오른쪽"}])
assert aid, error
finish(jid, "작은 오류도 고쳤어요.")
assert fixrelease.state(db, jid)["phase"] == "pick" and not buttons(jid)
choice.answer(db, aid, pick=0)
assert choice.carry_on(db, w, aid) == jid and web.read_text() == "선택한 B"
print("통과  추천안을 골라도 미결정 사본을 그대로 반영하지 않음")
assert appupdate.Updater._opened({"opened": "열렸어요"}, "설치만 됐어요") is False
assert appupdate.Updater._opened({"opened": "열렸어요"}, "앱이 열렸어요") is True
print("통과  앱 설치 기록과 실행 확인 구분")

jid, ws = start("사소한 버그 고쳐 줘")
db.update_job(jid, body=worker.PLOPFIX_TAG + "버그 고치기" + worker.Worker.AMEND_HEAD + "내가 고른 뒤 반영해 줘")
finish(jid, "수정했어요.")
assert buttons(jid) and not up.st()["queue"]
assert db.job(jid)["status"] == "done" and web.read_text() == "선택한 B"
(apps / "common").write_text("새 변경")
db.decide(fixrelease.state(db, jid)["aid"], True)
assert db.job(jid)["status"] == "queued" and web.read_text() == "선택한 B"
print("통과  뒤에 바뀐 요청 우선, 앱 원본 변경 시에도 이전 승인 무효")

# 승인한 같은 사본을 합치다가 중단돼도 새 승인 카드를 만들지 않는다.
from unittest.mock import patch
import execution
jid, ws = start("디자인은 먼저 보여 줘", False)
finish(jid, "올리기: 예시 수정 | 확인했어요.")
aid = fixrelease.state(db, jid)["aid"]
with patch.object(w, "_fix_merge", side_effect=OSError("가상 중단")):
    db.decide(aid, True)
assert fixrelease.state(db, jid)["phase"] == "interrupted"
assert fixrelease.state(db, jid)["approved"] is True
assert not buttons(jid)
for agent in ("Mozilla/5.0", "HubMac/755", "plop/755", "Hub/755"):
    public = client_state(agent)
    assert public["id"] == jid and public["execution"]["approved"]
    assert public["report"]["execution"]["label"] == "끝내지 못했어요"
    assert not any(a["id"] == "ship" for a in public["next"])
with patch.object(server.config, "get", return_value=dict(server.config.get(), next_actions={"off": True})):
    public = client_state("Mozilla/5.0")
    assert public["report"]["execution"]["approved"]
    assert not any(a["id"] == "ship" for a in public["next"])
actions = execution.actions(db, db.job(jid), [])
assert [a["label"] for a in actions] == ["다시 시도"]
assert execution.retry(w, jid) and fixrelease.state(db, jid)["phase"] == "released"
assert not execution.retry(w, jid) and not buttons(jid)
assert db.ask(aid)["status"] == "allowed"
print("통과  병합 중단 후 기존 승인 유지, 재승인 없이 같은 사본 한 번만 복구")
for request in ("승인 후 실행에 실패한 오류 수정 후 배포하기", "이미 승인 후 실패한 오류 고치기"):
    probe=dict(db.job(jid),followup=request)
    assert fixrelease.mode(db,probe,"고쳤어요.") == "auto"
assert fixrelease.mode(db,dict(db.job(jid),followup="승인 후 반영해 줘"),"준비했어요.") == "review"
print("통과  승인 오류 설명과 실제 승인 요청 구분")

jid, ws = start("간격 디자인은 먼저 보여 줘", False)
finish(jid, "올리기: 예시 수정 | 확인했어요.")
aid = fixrelease.state(db, jid)["aid"]
with patch.object(w, "_fix_merge", side_effect=OSError("가상 중단")):
    db.decide(aid, True)
old = fixrelease.state(db, jid)
assert not fixrelease.prepare(w, db.job(jid), "고쳤어요.")
assert fixrelease.state(db, jid)["approved"] and fixrelease.state(db, jid)["aid"] == aid
db.set(fixrelease.KEY % jid, old)
(ws / "web/index.html").write_text("승인 뒤 바뀐 별도 수정")
assert fixrelease.prepare(w, db.job(jid), "고쳤어요.")
assert fixrelease.state(db, jid)["phase"] == "review" and not fixrelease.state(db, jid).get("approved")
print("통과  중단 뒤 같은 수정만 승인 유지, 내용이 바뀌면 이전 승인 재사용 금지")
