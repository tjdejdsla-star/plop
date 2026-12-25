#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-659: 모든 엔진 공통 도구 호출 로그(비밀값 가림) + 단계별 시각·실패 지점 + 넘김·추적 연동 검증."""
import json
import _tools
check = _tools.Check(stop=False)
import os
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True

T = os.path.realpath(tempfile.mkdtemp(prefix="tooltrace659-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_RAM_GATE="0", PLOP_LINK="0", PLOP_PROBE="0")
os.makedirs(T + "/data", exist_ok=True)
with open(T + "/data/config.json", "w", encoding="utf-8") as f:
    json.dump({"ram_gate": False}, f)

import config  # noqa
config.reload()
import store as store_mod  # noqa
import worker as worker_mod  # noqa
import handoff as handoff_mod  # noqa
import expert as expert_mod  # noqa
from engines.claude_code import ClaudeCode  # noqa
from engines.codex import Codex  # noqa
from engines.agy import Agy  # noqa


def test_secret_scrubbing():
    raw = (
        "curl -H 'Authorization: Bearer eyJhb" "GciOiJIUzI1NiJ9.eyJz" "dWIiOiIxMjM0NTY3OCJ9.abcdefghijkl' "
        "sk-ant-secret1234567890 token=my_super_secret_token_99 "
        "-----BEGIN RSA PRIVATE KEY-----\nABC123456\n-----END RSA PRIVATE KEY-----"
    )
    cleaned = store_mod.scrub_trace(raw)
    check("비밀키 Bearer/JWT 가림", "eyJhbGci" not in cleaned and "[가림]" in cleaned, cleaned)
    check("비밀키 sk-ant 가림", "sk-ant-secret" not in cleaned, cleaned)
    check("비밀키 token= 가림", "my_super_secret_token_99" not in cleaned, cleaned)
    check("비밀키 PRIVATE KEY 가림", "ABC123456" not in cleaned, cleaned)

    fake = "-".join(("plain", "word", "1" * 9))   # 지어낸 값
    for head in ("curl -H 'Authorization: Bearer %s' x", '{"authorization": "Basic %s"}', "authorization: token %s", "AWS_SECRET_ACCESS_KEY=%s"):
        got = store_mod.scrub_trace(head % fake)
        check("머리글 뒤의 열쇠까지 가림: " + head[:24], fake not in got and "[가림]" in got, got)

    inp_sum = store_mod.tool_brief("api_call", {"url": "https://example.com", "api_key": "topsecretvalue123", "password": "pw!"})
    check("dict 민감 키 가림", "topsecretvalue123" not in inp_sum and "pw!" not in inp_sum, inp_sum)


def test_engine_parsers():
    cc = ClaudeCode("claude", {})
    evs = list(cc.parse({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "tu_1", "name": "Bash", "input": {"command": "ls"}}]}}, {"text": ""}, None))
    t_ev = [e for e in evs if e["t"] == "tool"][0]
    check("Claude tool id 포함", t_ev.get("id") == "tu_1" and t_ev.get("name") == "Bash", t_ev)
    revs = list(cc.parse({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "tu_1", "is_error": True, "content": "boom"}]}}, {"text": ""}, None))
    r_ev = [e for e in revs if e["t"] == "tool_result"][0]
    check("Claude tool_result id·is_error 포함", r_ev.get("id") == "tu_1" and r_ev.get("is_error") is True, r_ev)

    cx = Codex("codex", {})
    st_cx = {"text": "", "usage": {"input_tokens": 0, "output_tokens": 0, "cache_read": 0, "turns": 0}}
    cevs = list(cx.parse({"type": "item.started", "item": {"id": "cx_1", "type": "file_change", "changes": [{"path": "a.py"}]}}, st_cx, None))
    ct_ev = [e for e in cevs if e["t"] == "tool"][0]
    check("Codex file_change tool id·입력 포함", ct_ev.get("id") == "cx_1" and ct_ev["input"]["changes"][0]["path"] == "a.py", ct_ev)
    crevs = list(cx.parse({"type": "item.completed", "item": {"id": "cx_1", "type": "command_execution", "exit_code": 2, "aggregated_output": "err"}}, st_cx, None))
    cr_ev = [e for e in crevs if e["t"] == "tool_result"][0]
    check("Codex tool_result id·is_error 포함", cr_ev.get("id") == "cx_1" and cr_ev.get("is_error") is True, cr_ev)

    ag = Agy("gemini", {})
    st_ag = {"text": ""}
    aevs = list(ag.parse({"event": "step_update", "step_update": {"step_index": 3, "step_type": "tool", "state": "ACTIVE", "tool_name": "read_file", "tool_info": {"parameters": {"Path": "/x.py"}}}}, st_ag, None))
    at_ev = [e for e in aevs if e["t"] == "tool"][0]
    check("Agy tool id 포함", at_ev.get("id") == "3" and at_ev.get("name") == "read_file", at_ev)
    arevs = list(ag.parse({"event": "step_update", "step_update": {"step_index": 3, "step_type": "tool", "state": "FAILED", "tool_name": "read_file", "tool_info": {"error": "nope"}}}, st_ag, None))
    ar_ev = [e for e in arevs if e["t"] == "tool_result"][0]
    check("Agy tool_result id·is_error 포함", ar_ev.get("id") == "3" and ar_ev.get("is_error") is True, ar_ev)


def test_store_worker_handoff_expert():
    st = store_mod.Store(os.path.join(T, "data", "plop.db"))
    eid = st.add_entry("도구 로그 테스트", "app")
    plan = [
        {"t": "코드 확인", "who": "Gemini", "s": "c", "started": time.time() - 2.0},
        {"t": "기능 구현", "who": "Gemini", "s": "w"},
        {"t": "시험 검증", "who": "Gemini", "s": "w"},
    ]
    jid = st.add_job(eid, "도구 로그 테스트", "도구 로그 테스트", "작업실", plan)

    # 1단계 도구 호출 (비밀값 포함)
    rid1 = st.start_tool_call(jid, engine="gemini", model="gemini-4-neon-high", tool="read_file",
                              tool_input={"Path": "/tmp/app.py", "token": "secret_" + "abc123456"}, call_id="c1", started=time.time() - 0.5)
    st.finish_tool_call(row_id=rid1, ok=True, result="ok Bearer sk-ant-hidden999999999")

    # 단계 전환 (_markers) -> 1단계 finished/dur_ms, 2단계 started 기록
    w = object.__new__(worker_mod.Worker)
    w.store = st
    w._markers(jid, "[단계 2]\n\n기능을 구현합니다.")
    j2 = st.job(jid)
    check("1단계 완료 시각·소요시간 기록", isinstance(j2["plan"][0].get("finished"), float) and j2["plan"][0].get("dur_ms", -1) >= 0, j2["plan"][0])
    check("2단계 시작 시각 기록", isinstance(j2["plan"][1].get("started"), float) and j2["plan"][1]["s"] == "c", j2["plan"][1])

    # 2단계 도구 호출: 수정 + 실패 호출 + 미완료 호출
    rid2 = st.start_tool_call(jid, engine="gemini", model="gemini-4-neon-high", tool="edit_file",
                              tool_input={"Path": "/tmp/app.py"}, call_id="c2")
    st.finish_tool_call(row_id=rid2, ok=True, result="edited")
    rid3 = st.start_tool_call(jid, engine="gemini", model="gemini-4-neon-high", tool="run_command",
                              tool_input={"CommandLine": "python3 test.py --key=sk-testsecret999999"}, call_id="c3")
    st.finish_tool_call(row_id=rid3, ok=False, result="AssertionError: failed")
    st.start_tool_call(jid, engine="gemini", model="gemini-4-neon-high", tool="run_command",
                       tool_input={"CommandLine": "sleep 99"}, call_id="c4")
    closed = st.close_open_tool_calls(jid)
    check("닫히지 않은 도구 호출 정리", closed == 1, closed)

    rows = st.tool_calls(jid)
    check("통합 도구 호출 4건 저장", len(rows) == 4, len(rows))
    check("단계 인덱스 자동 태그", rows[0]["step_idx"] == 0 and rows[1]["step_idx"] == 1 and rows[1]["step_title"] == "기능 구현", rows[:2])
    check("입력·결과 비밀값 가림 저장", "sk-ant-hidden" not in rows[0]["result"] and "sk-testsecret" not in rows[2]["input"], (rows[0]["result"], rows[2]["input"]))

    # 실패 지점 마킹 + step_details 노출
    w._mark_step_failed(jid, "timeout")
    j_fail = st.job(jid)
    check("실패 단계 failed_at·fail_reason 기록", j_fail["plan"][1].get("fail_reason") == "timeout" and isinstance(j_fail["plan"][1].get("failed_at"), float), j_fail["plan"][1])
    details, _ = st.job_step_details(j_fail)
    check("job_step_details에 단계 시각·실패 노출", details[0].get("finished") is not None and details[1].get("fail_reason") == "timeout", details[:2])

    # out.jsonl 없는 Gemini 넘김 파일에 도구·실패 이력 반영
    _, md_path = handoff_mod.write(T + "/data", jid, j_fail, "Gemini", "neon", "timeout", tool_rows=rows)
    md_text = open(md_path, encoding="utf-8").read()
    check("Gemini 넘김 파일에 도구 호출 수 반영", "도구 4번 씀" in md_text, md_text[:400])
    check("Gemini 넘김 파일에 실패 도구 반영", "AssertionError" in md_text, md_text)
    check("Gemini 넘김 파일에 마지막 도구 반영", "edit_file /tmp/app.py" in md_text, md_text)

    # expert.trace / expert.live / expert.cmd_output 이 out.jsonl 없이도 tool_calls 에서 동작
    expert_mod.DATA = T + "/data"
    expert_mod.STORE = st
    tr = expert_mod.trace(jid)
    check("expert.trace에 tool_calls·plan_steps 포함", len(tr["tool_calls"]) == 4 and len(tr["plan_steps"]) == 3, (len(tr["tool_calls"]), len(tr["plan_steps"])))
    check("expert.trace cmds 폴백 동작", len(tr["steps"]) >= 1 and len(tr["steps"][-1]["cmds"]) == 4, tr["steps"])
    lv = expert_mod.live(jid)
    check("expert.live tools_say 폴백 동작", "파일 1개 살펴봄" in lv["tools_say"] and "명령 2번 돌림" in lv["tools_say"], lv["tools_say"])
    co = expert_mod.cmd_output(jid, 2)
    check("expert.cmd_output 폴백 동작", co["error"] is True and "AssertionError" in co["out"], co)

    # 정상 완료 시 남은 단계 finished 자동 채움
    st.finish_job(jid, "완료했어요.", None, "완료")
    j_done = st.job(jid)
    check("완료 시 모든 단계 finished 기록", all(isinstance(p.get("finished"), float) for p in j_done["plan"]), j_done["plan"])


test_secret_scrubbing()
test_engine_parsers()
test_store_worker_handoff_expert()
print("통과 %d, 실패 %d" % (check.n, len(check.bad)))
sys.exit(1 if len(check.bad) else 0)
