# -*- coding: utf-8 -*-
"""plopfix-317: 미션·검토 단계별 및 보통 일 단위 모델·노력 변경 시험."""
import json, os, sys, tempfile, threading, time, urllib.request, urllib.error

os.environ["PLOP_RAM_GATE"] = "0"
os.environ["PLOP_REPORT_GATE"] = "0"
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)


def req(url, body=None):
    data = json.dumps(body).encode("utf-8") if body is not None else None
    r = urllib.request.Request(url, data=data, headers={"Content-Type": "application/json"} if data else {})
    try:
        with urllib.request.urlopen(r, timeout=10) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode("utf-8"))


def main():
    tmp = tempfile.mkdtemp(prefix="plop317-")
    os.environ["PLOP_DATA"] = tmp
    os.environ["PLOP_CLAUDE"] = os.path.join(HERE, "tests", "fake_claude.py")
    os.environ["PLOP_AGY"] = os.path.join(HERE, "tests", "fake_agy.py")
    os.chmod(os.environ["PLOP_CLAUDE"], 0o755)
    os.chmod(os.environ["PLOP_AGY"], 0o755)

    import config, store, worker, server, route, engines
    config.DATA = tmp
    store.DATA = tmp
    worker.DATA = tmp
    server.DATA = tmp

    st = store.Store(os.path.join(tmp, "plop.db"))
    st.set("paused", True)   # 테스트 중 자동 실행이 먼저 시작되지 않게 멈춰 둔다
    w = worker.Worker(st, "http://127.0.0.1:0")
    server.STORE, server.WORKER = st, w
    srv = server.Server(("127.0.0.1", 0), server.H)
    port = srv.server_address[1]
    base = "http://127.0.0.1:%d" % port
    threading.Thread(target=srv.serve_forever, daemon=True).start()

    try:
        # 1) 보통 일(queued): 모델·노력 변경 → pick 에 model_label·effort_label 반영 및 job_public 노출
        eid = st.add_entry("코드 고쳐 줘", "test")
        jid = st.add_job(eid, "코드 고쳐 줘", "코드 고치기", "작업실", [{"t": "읽기", "who": "Claude", "s": "w"}], status="queued", need="code", lvl="normal")
        code, res = req(base + "/jobs/%d/config" % jid, {"engine": "claude", "model": "opus", "effort": "xhigh"})
        assert code == 200 and res["ok"], (code, res)
        pk = res["job"]["pick"]
        assert pk["engine"] == "claude" and pk["model"] == "opus", pk
        assert pk["model_label"] == "Opus", pk
        assert pk["effort"] == "xhigh" and pk["effort_label"] == "아주 높음", pk
        assert res["job"]["want"] == "claude:opus" and res["job"]["effort"] == "xhigh", res["job"]
        # _job_effort 가 사용자 지정 노력 우선 반환
        j = st.job(jid)
        assert w._job_effort(j, engines.get("claude"), "opus") == "xhigh"

        # 2) 실행 중(running)인 일도 바꿀 수 있음(cfgnow-1203: 돌던 엔진이 있으면 멈추고 이어 함, 없으면 저장만)
        st.update_job(jid, status="running", quiet=True)
        code, res = req(base + "/jobs/%d/config" % jid, {"engine": "claude", "model": "sonnet", "effort": "low"})
        assert code == 200 and jid not in w.switches, (code, res)

        # 3) 끝난 일(done): rerun=false 는 409, rerun=true 는 다시 줄에 세움
        st.update_job(jid, status="done", quiet=True)
        code, _ = req(base + "/jobs/%d/config" % jid, {"engine": "claude", "model": "fable", "effort": "max", "rerun": False})
        assert code == 409, code
        code, res = req(base + "/jobs/%d/config" % jid, {"engine": "claude", "model": "fable", "effort": "max", "rerun": True})
        assert code == 200 and res["job"]["status"] == "queued", (code, res)
        assert res["job"]["pick"]["model_label"] == "Fable" and res["job"]["pick"]["effort"] == "max", res["job"]["pick"]

        # 4) 프로젝트(미션 2개 + 검토): 각 단계에 job_id·editable 내려오고 미션·검토별 모델·노력 따로 설정 가능
        pid = st.add_job(eid, "큰 일", "큰 일", "작업실", [], status="running", kind="project")
        m1 = st.add_job(eid, "조사하기", "자료 조사", "작업실", [{"t": "조사", "who": "AI", "s": "w"}], status="queued", kind="mission", parent=pid, need="research", lvl="normal")
        m2 = st.add_job(eid, "정리하기", "결과 정리", "작업실", [{"t": "정리", "who": "AI", "s": "w"}], status="queued", kind="mission", parent=pid, after=[m1], need="code", lvl="hard")
        rv = st.add_job(eid, "큰 일", "다른 AI 의 검토", "작업실", [{"t": "검토", "who": "다른 AI", "s": "w"}], status="queued", kind="review", parent=pid, after=[m2])
        w._prepick(m1)
        w._prepick(m2)

        # m1 은 Gemini Neon High 로, m2 는 Claude Opus Medium 으로, rv 는 Claude Fable XHigh 로 각각 지정
        c1, _ = req(base + "/jobs/%d/config" % m1, {"engine": "gemini", "model": "gemini-4-neon-medium", "effort": "high"})
        assert c1 == 200, c1
        assert st.job(m1)["want"] == "gemini:gemini-4-neon-high", st.job(m1)["want"]
        c2, _ = req(base + "/jobs/%d/config" % m2, {"engine": "claude", "model": "opus", "effort": "medium"})
        assert c2 == 200, c2
        c3, _ = req(base + "/jobs/%d/config" % rv, {"engine": "claude", "model": "fable", "effort": "xhigh"})
        assert c3 == 200, c3

        # 프로젝트 상세 조회 시 각 단계(plan)에 job_id, model_label, effort_label, editable 포함
        c4, detail = req(base + "/jobs/%d" % pid)
        assert c4 == 200, c4
        plan = detail["job"]["plan"]
        assert len(plan) == 3, plan
        assert plan[0]["job_id"] == m1 and plan[0]["model_label"] == "Neon 4" and plan[0]["effort"] == "high" and plan[0]["editable"] is True, plan[0]
        assert plan[1]["job_id"] == m2 and plan[1]["model_label"] == "Opus" and plan[1]["effort"] == "medium" and plan[1]["editable"] is True, plan[1]
        assert plan[2]["job_id"] == rv and plan[2]["model_label"] == "Fable" and plan[2]["effort"] == "xhigh" and plan[2]["editable"] is True, plan[2]

        # 5) 프로젝트(다중 미션) 자체를 config 호출하면 각 단계를 누르라고 409 안내
        c5, err5 = req(base + "/jobs/%d/config" % pid, {"engine": "claude", "model": "opus"})
        assert c5 == 409, (c5, err5)

        # 6) 자동 복원(engine="", effort="") 테스트
        c6, _ = req(base + "/jobs/%d/config" % rv, {"engine": "", "model": "", "effort": ""})
        assert c6 == 200 and st.job(rv)["want"] is None and st.job(rv)["effort"] is None and st.job(rv)["pick"] is None

        print("OK: job_config_test passed")
    finally:
        srv.shutdown()


if __name__ == "__main__":
    main()
