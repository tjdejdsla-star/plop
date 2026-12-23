"""Codex 기본·지정 모델과 작업별 표시를 개인 자료 없이 확인한다."""
import json
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import time
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import codex_display as cx
import dispatch
import flow
import roundlog
import store
import talkreply
from engines import codex
from engines.base import Req


def check(root):
    st = store.Store(str(root / "plop.db"))
    dispatch.ensure(st)
    flow.ensure(st)
    assert cx.session_model("empty") is None and not (root / "state_5.sqlite").exists()
    with sqlite3.connect(str(root / "state_5.sqlite")) as db:
        db.execute("CREATE TABLE threads(id TEXT PRIMARY KEY, model TEXT, updated_at INTEGER)")
        db.execute("INSERT INTO threads VALUES('local-1', 'gpt-6.3-astra', 100)")
    assert cx.session_model("local-1") == "gpt-6.3-astra"
    assert cx.session_model("local-2") is None
    assert cx.session_model("local-1", started=99, finished=105) == "gpt-6.3-astra"
    assert cx.session_model("local-1", started=110) is None
    assert cx.session_model("local-1", started=50, finished=70) is None
    with sqlite3.connect(str(root / "state_5.sqlite")) as db:
        db.execute("INSERT INTO threads VALUES('local-2', 'gpt-late', 200)")
    assert cx.session_model("local-2", fresh=True, started=199) == "gpt-late"
    assert cx.display_pick(dict(engine="codex", session_id="missing"))["model_label"] == "모델 미확인"
    assert cx.display_pick(dict(engine="claude", session_id="local-1")) == {}
    assert dispatch.model_label("claude", "claude-opus") == "Opus"
    engine = codex.Codex("codex", {})
    with patch.object(engine, "bin", return_value="codex"), patch.object(codex, "CliRun") as launch, \
            patch.object(codex, "_auto_model", return_value="gpt-5.4"):
        for requested in ("", "gpt-5.3-codex"):
            req = Req("work", "시험", model=requested)
            engine.start(req)
            cmd = launch.call_args.args[2]
            assert cmd[cmd.index("-m") + 1] == req.launch_model == (requested or "gpt-5.4")
            assert req.model == req.launch_model
        engine.conf["model"] = "gpt-config"
        req = Req("work", "시험")
        engine.start(req)
        assert req.model == "gpt-config"
    def reported(**event):
        return [e["model"] for e in engine.parse(event, {}, req) if e["t"] == "model"]
    assert reported(type="turn.started", model="gpt-live") == ["gpt-live"]
    assert reported(type="model.rerouted", to_model="gpt-other") == ["gpt-other"]
    assert not reported(type="item.started", model="gpt-tool")
    assert not reported(type="turn.started", model="auto")
    print("통과  기본·지정 모델과 기록 없는 경우")

    tid = dispatch.new_thread(st, "예시", "전시 준비")
    plan = [{"t": "확인하기", "who": "Codex", "s": "c", "effort": "high"}]
    jid = st.add_job(1, "예시", "예시", "일", plan, status="planning")
    st.update_job(jid, engine="codex", session_id="local-1", status="running",
                  pick={"engine": "codex", "label": "Codex", "model_label": "Codex"})
    dispatch.attach(st, "job", jid, tid)
    j = st.job(jid)
    name = "GPT-6.3-astra"
    public = st.job_public(j)
    assert public["pick"]["model_label"] == public["plan"][0]["model_label"] == name
    assert public["plan"][0]["effort"] == "high" and "local-1" not in json.dumps(public)
    thread = dispatch.thread_public(st, dispatch.thread(st, tid))
    assert thread["steps"][0]["model"] == name and name in thread["now"]
    assert name in talkreply.round_steps(st, j)[-1][1]["now"]
    assert dispatch.job_item(st, j)["steps"][-1]["model"] == name
    assert not st.job(jid)["model"] and "model" not in st.job(jid)["pick"]
    print("통과  실행 중인 일·단계·목록과 예전 기록 보존")

    st.add_run(jid, "work", time.time(), {"ok": True}, engine="codex", model="gpt-5.4")
    assert [r["model"] for r in dispatch.job_steps(st, j)] == ["GPT-5.4", name]
    st.add_run(jid, "followup", time.time(), {"ok": True}, engine="codex")
    st.update_job(jid, status="done", finished=time.time())
    st.add_done("예시", "일", job_id=jid)
    assert [r["model"] for r in dispatch.job_steps(st, st.job(jid))] == ["GPT-5.4", name]
    assert st.state()["done"][0]["pick"]["model_label"] == name
    done = talkreply.round_steps(st, st.job(jid))[-1][1]
    assert name in done["sum"]
    card = {"kind": "result", "job": jid, "round": 1, "at": done["at"], "head": "완료"}
    shown = roundlog.place([done], [card])[0]
    assert shown["model"] == name and shown["head"] == "완료"
    print("통과  이어 하기·끝난 일에서 회차별 이름 표시")

    from worker import Worker
    worker = Worker.__new__(Worker)
    worker.store = st
    plan = [{"t": "첫 실행", "who": "Codex", "model": "gpt-old", "s": "d"},
            {"t": "기록 없음", "who": "Codex", "s": "d"},
            {"t": "이어서", "who": "Codex", "s": "c", "followup": 1, "effort": "high"},
            {"t": "별도 작업", "job_id": 77, "followup": 1}]
    jid = st.add_job(1, "이어 하기", "시험", "일", plan, status="planning")
    st.update_job(jid, status="running", engine="codex", started=199, finished=150, session_id="local-2")
    assert st.job_public(st.job(jid))["pick"]["model"] == "gpt-late"
    assert dispatch.job_item(st, st.job(jid))["model"] == "GPT-late"
    worker._record_codex_model(jid, "codex", "gpt-late", "local-2")
    worker._record_codex_model(jid, "codex", "gpt-other")
    j = st.job(jid)
    public = st.job_public(j)
    assert [s.get("model") for s in public["plan"]] == ["gpt-old", None, "gpt-other", None]
    assert j["plan"][2]["effort"] == "high" and j["session_id"] == "local-2"
    assert dispatch.job_item(st, j)["model"] == public["pick"]["model_label"] == "GPT-other"
    assert flow._steps([j], None, False)[0]["model"] == "GPT-other"
    st.update_job(jid, engine="claude", model="opus")
    worker._record_codex_model(jid, "codex", "gpt-stale")
    assert st.job(jid)["model"] == "opus"
    print("통과  실행 중 모델 변경·늦은 기록·이전 회차와 하위 일 보존·다른 AI 인계")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, CODEX_SQLITE_HOME=tmp, PLOP_DATA=tmp):
        check(Path(tmp))
