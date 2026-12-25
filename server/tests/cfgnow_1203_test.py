# -*- coding: utf-8 -*-
"""cfgnow-1203: 모델·노력을 바꾸면 바로 반영되는지 (사본 서버·가짜 AI 로만)."""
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


class FakeRun:
    killed = False

    def kill(self):
        self.killed = True


PLAN = [{"t": "코드 찾기", "who": "Claude", "s": "d", "engine": "claude", "model": "opus", "model_label": "Opus", "effort": "high", "effort_label": "높음"},
        {"t": "고치기", "who": "Claude", "s": "c", "engine": "claude", "model": "opus", "model_label": "Opus", "effort": "high", "effort_label": "높음"},
        {"t": "확인", "who": "Claude", "s": "w", "engine": "claude", "model": "opus", "model_label": "Opus", "effort": "high", "effort_label": "높음"}]


def main():
    tmp = tempfile.mkdtemp(prefix="plopcfgnow-")
    os.environ["PLOP_DATA"] = tmp
    os.environ["PLOP_CLAUDE"] = os.path.join(HERE, "tests", "fake_claude.py")
    os.environ["PLOP_AGY"] = os.path.join(HERE, "tests", "fake_agy.py")
    import config, store, worker, server, route, engines, modelchoice
    config.DATA = store.DATA = worker.DATA = server.DATA = tmp
    st = store.Store(os.path.join(tmp, "plop.db"))
    st.set("paused", True)
    w = worker.Worker(st, "http://127.0.0.1:0")
    server.STORE, server.WORKER = st, w
    srv = server.Server(("127.0.0.1", 0), server.H)
    base = "http://127.0.0.1:%d" % srv.server_address[1]
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    ok = []
    try:
        eid = st.add_entry("팩 제한 풀어 줘", "test")

        # 1) 쉬는 Gemini 를 고르면 말없이 Claude 로 돌지 않고 까닭과 풀리는 때를 알려 준다
        j1 = st.add_job(eid, "팩 제한 풀기", "팩 제한 풀기", "작업실", [dict(p, s="w") for p in PLAN], status="queued", need="code", lvl="normal")
        w._prepick(j1)
        w.cool["gemini"] = time.time() + 4 * 86400
        code, res = req(base + "/jobs/%d/config" % j1, {"engine": "gemini", "model": "", "effort": ""})
        assert code == 409 and "쉬어요" in res.get("error", "") and "까지" in res["error"], (code, res)
        assert not st.job(j1).get("want"), st.job(j1)
        ok.append("쉬는 AI 고르면 까닭: " + res["error"])

        # 1-1) /engines?models=1 에 쉬는 때·쉬운 말 모델
        code, en = req(base + "/engines?models=1")
        g = [e for e in en["engines"] if e["name"] == "gemini"][0]
        assert code == 200 and "풀려요" in g.get("rest", ""), g
        ok.append("엔진 목록 rest: " + g["rest"])

        # 2) 쓸 수 있는 Gemini 를 고르면 바로 일·남은 걸음이 Gemini 로 (끝난 걸음은 그대로)
        w.cool.pop("gemini", None)
        st.update_job(j1, quiet=True, plan=PLAN)
        code, res = req(base + "/jobs/%d/config" % j1, {"engine": "gemini", "model": "", "effort": ""})
        assert code == 200, (code, res)
        jb = st.job(j1)
        assert jb["pick"]["engine"] == "gemini", jb["pick"]
        assert jb["plan"][0]["engine"] == "claude" and jb["plan"][0]["model_label"] == "Opus", jb["plan"][0]
        assert all(p["engine"] == "gemini" for p in jb["plan"][1:]), jb["plan"]
        ok.append("기다리는 일: 맡은 AI %s · 걸음 %s" % (jb["pick"].get("model_label"), [p.get("model_label") for p in jb["plan"]]))

        # 3) 하는 중인 일: 바꾸면 바로 멈추고 바뀐 설정으로 하던 데서 이어 한다
        j3 = st.add_job(eid, "관리자 계정 정하기", "관리자 계정 정하기", "작업실", PLAN, status="queued", need="code", lvl="normal")
        w._prepick(j3)
        st.update_job(j3, quiet=True, status="running", engine="claude", model="opus", session_id="sess-1", started=time.time(), plan=PLAN)
        fr = FakeRun()
        w.active[j3] = {"run": fr, "cancel": False, "engine": "claude"}
        code, res = req(base + "/jobs/%d/config" % j3, {"engine": "claude", "model": "sonnet", "effort": "medium"})
        assert code == 200 and fr.killed and j3 in w.switches, (code, res, fr.killed, w.switches)
        mid = st.job(j3)
        assert mid["pick"]["model"] == "sonnet" and mid["pick"]["effort"] == "medium", mid["pick"]
        assert mid["plan"][0]["model"] == "opus" and mid["plan"][2]["model"] == "sonnet", mid["plan"]
        # 엔진이 멈춘 뒤(_slot 의 끝)를 흉내: _run 은 취소로 돌아왔다고 본다
        w._run = lambda jid: None
        w._slot(j3)
        after = st.job(j3)
        assert after["status"] == "queued" and after["followup"] and "이어서" in after["followup"], after
        assert after["want"] == "claude:sonnet" and after["pick"]["model"] == "sonnet", (after["want"], after["pick"])
        assert j3 not in w.switches
        notes = [n["t"] for n in after["notes"]]
        assert any("멈추고 바뀐 설정으로" in t for t in notes), notes
        ok.append("하는 중인 일: 멈춤→다시 줄 맨 앞, 이어 할 말 '%s'" % after["followup"])

        # 4) 하는 중인데 지금과 같은 설정이면 멈추지 않는다
        j4 = st.add_job(eid, "빌드", "빌드", "작업실", PLAN, status="queued", need="code", lvl="normal")
        w._prepick(j4)
        st.update_job(j4, quiet=True, status="running", engine="claude", model="opus")
        fr4 = FakeRun()
        w.active[j4] = {"run": fr4, "cancel": False, "engine": "claude"}
        cur_eff = st.job(j4)["pick"].get("effort") or ""
        code, res = req(base + "/jobs/%d/config" % j4, {"engine": "claude", "model": "opus", "effort": cur_eff})
        assert code == 200 and not fr4.killed and j4 not in w.switches, (code, res, fr4.killed)
        w.active.pop(j4, None)
        ok.append("같은 설정이면 멈추지 않음")

        # 5) 고른 AI 가 나중에 쉬게 되면 까닭 한 줄이 그 사정을 말한다
        j5 = st.add_job(eid, "조사", "조사", "작업실", [{"t": "찾기", "who": "AI", "s": "w"}], status="queued", need="code", lvl="normal", want="gemini")
        w.cool["gemini"] = time.time() + 3600
        pk = w._prepick(j5)
        assert pk["engine"] != "gemini" and "직접 고르신 Gemini" in pk["why"], pk
        w.cool.pop("gemini", None)
        ok.append("나중에 쉬면: " + pk["why"])

        # 6) 모델 쉬운 말: 다른 회사 모델·묶어 돌리는 방식·글 못 쓰는 모델은 뺀다
        gm = ['gemini-4-neon-high', 'gemini-4-neon-xhigh', 'gemini-4-neon-medium', 'gemini-4-neon-low', 'gemini-4-carbon-medium',
              'gemini-4-carbon-high', 'gemini-4-carbon-low', 'gemini-4-hydrogen-high', 'gemini-4-hydrogen-xhigh', 'gemini-4-hydrogen-medium',
              'gemini-4-hydrogen-low', 'gemini-pro-orchestrator-neon', 'gemini-pro-orchestrator', 'gemini-pro-orchestrator-argon',
              'claude-opus-5-5-low', 'claude-opus-5-5-high', 'claude-sonnet-5-5-medium']
        ch = modelchoice.choices("agy", gm)
        assert [c["name"] for c in ch] == ["Neon 4", "Carbon 4", "Hydrogen 4"], ch
        assert ch[0]["title"] == "가장 똑똑하게" and ch[0]["efforts"] == ["low", "medium", "high", "xhigh"], ch[0]
        lm = modelchoice.choices("openai", ['phonon-40m-multilingual', 'text-embedding-nomic-embed-text-v1.5',
                                           'text-embedding-embeddinggemma-300m-qat', 'google/gemma-4-26b-a4b'])
        assert [c["id"] for c in lm] == ['google/gemma-4-26b-a4b'], lm
        cl = modelchoice.choices("claude_code", ["fable", "opus", "sonnet", "haiku"])
        assert [c["title"] for c in cl] == ["가장 깊게", "꼼꼼하게", "빠르고 넉넉하게", "아주 가볍게"] and cl[3]["efforts"] == [], cl
        ok.append("모델 쉬운 말: %s / %s" % ([c["title"] for c in ch], lm[0]["name"]))

        # 7) 원래 시험(job_config_test)의 실행 중 409 는 이제 '바로 바꾸기'로 바뀜: 실행 중인데 돌던 엔진이 없으면(이어받는 중 등) 저장만
        j7 = st.add_job(eid, "x", "x", "작업실", PLAN, status="running", need="code", lvl="normal")
        code, res = req(base + "/jobs/%d/config" % j7, {"engine": "claude", "model": "sonnet", "effort": "low"})
        assert code == 200 and j7 not in w.switches, (code, res)
        ok.append("돌던 엔진이 없으면 저장만")

        print("\n".join("  ✓ " + x for x in ok))
        print("OK: cfgnow_1203_test passed")
    finally:
        srv.shutdown()


if __name__ == "__main__":
    main()
