#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""시험용 가짜 agy (Antigravity CLI). 실제 출력 줄 모양(1.5.17 실측)을 흉내 낸다."""
import json, os, re, sys, time

a = sys.argv[1:]
QUOTA = "⚠ Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 1h13m29s."


def verdict(prompt):
    return ("[단계 1]\n결과를 읽음\n[검토]\n판정: 고칠 것 있음\n고칠 것:\n1. 둘째 문단의 숫자가 원문과 다름\n요약: 고칠 것 한 가지\n파일: 없음" if "검토지적" in prompt
            else "[단계 1]\n결과를 읽음\n[검토]\n판정: 통과\n요약: 고칠 것이 없음\n파일: 없음")


def acp():
    """`agy acp`: 표준 입출력 JSON-RPC (실측한 모양대로)."""
    state = {"sid": None, "loaded": False, "n": 0}

    def send(o):
        o["jsonrpc"] = "2.0"
        sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
        sys.stdout.flush()

    def read():
        line = sys.stdin.readline()
        if not line:
            sys.exit(0)
        return json.loads(line)

    def update(u):
        send({"method": "session/update", "params": {"sessionId": state["sid"], "update": u}})

    def say(text):
        for k in range(0, len(text), 7):
            update({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text[k:k + 7]}})
            time.sleep(0.01)

    def permit(kind, title, raw):
        """허락을 묻고 True/False"""
        state["n"] += 1
        tc = {"toolCallId": "tc%d" % state["n"], "kind": kind, "title": title, "rawInput": raw, "status": "pending"}
        update(dict(tc, sessionUpdate="tool_call"))
        send({"id": str(state["n"]), "method": "session/request_permission",
              "params": {"sessionId": state["sid"], "toolCall": tc, "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"}, {"optionId": "deny", "name": "Deny", "kind": "reject_once"}]}})
        while True:
            m = read()
            if m.get("id") == str(state["n"]) and "result" in m:
                ok = m["result"]["outcome"].get("optionId") == "allow"
                update({"sessionUpdate": "tool_call_update", "toolCallId": tc["toolCallId"], "status": "completed" if ok else "failed", "rawOutput": "ok" if ok else "denied"})
                return ok

    while True:
        m = read()
        me, mid, pr = m.get("method"), m.get("id"), m.get("params") or {}
        if me == "initialize":
            send({"id": mid, "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": True}, "authMethods": []}})
        elif me == "session/new":
            state["sid"] = "agy-acp-1"
            send({"id": mid, "result": {"sessionId": state["sid"], "models": {"availableModels": [], "currentModelId": "g"}}})
        elif me == "session/load":
            state["sid"], state["loaded"], state["mute"] = pr["sessionId"], True, os.path.exists(".fake-mute")
            update({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "(지난 대화 되감기)"}})
            send({"id": mid, "result": {}})
        elif me == "session/set_model":
            send({"id": mid, "error": {"code": -32601, "message": "Method not found"}})
        elif me == "session/prompt":
            prompt = pr["prompt"][0]["text"]
            import re as _re1166
            prompt = _re1166.sub(r"\n*\[이 일을 맡기기 전에 나눈 대화[^\n]*\n(?:[^\n]+\n?)*", "\n", prompt)  # 1.16.6 앞 대화 덩이는 보지 않는다 (앞 시험의 낱말에 끌리지 않게)
            U = {"inputTokens": 100, "outputTokens": 50, "cachedReadTokens": 900}
            if "제미나이한도" in prompt:
                send({"id": mid, "error": {"code": -32603, "message": "RESOURCE_EXHAUSTED: quota exceeded"}})
                continue
            if "한도글만" in prompt:   # plopfix-336: 한도 안내를 답으로 내고 정상 종료 (2026-12-02 실제 Gemini 가 한 그대로)
                say(QUOTA)
                send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
                continue
            if "계속말없이" in prompt:   # 플롭-363 다시 물어도 끝내 말이 없다
                state["mute"] = True
                open(".fake-mute", "w").close()   # 다시 물을 때는 새로 켜져서 파일로 기억한다
            if state.get("mute"):
                say("[단계 1]\n살펴볼게요.") if "계속말없이" in prompt else None
                send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
                continue
            if "툭끊김" in prompt and "하다가 멈췄다" not in prompt:   # 답을 내기 전에 프로그램이 죽는다
                sys.exit(3)
            if "멈춰있기" in prompt:   # 켜져 있는데 아무 소식이 없다
                time.sleep(60)
            if "거절뒤멈춤" in prompt:   # 실측(12-03): 허락을 거절당하면 그 자리에서 말없이 차례를 끝낸다
                permit("read", "Read .env", {"AbsolutePath": os.path.join(os.getcwd(), ".env")})
                send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
                continue
            if "plop 이 허락하지 않았다" in prompt:   # 까닭을 들으면 같은 대화에서 이어서 한다
                say("[검토]\n요약: 까닭 듣고 마저 함 %s\n파일: 없음" % ("비밀" if "비밀 파일" in prompt else "까닭 없음"))
                send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
                continue
            if "끝맺는 형식" in prompt:  # 한 번 더 물었을 때
                say("요약: 다시 묻자 끝맺음\n파일: 없음")
                send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
                continue
            if "[plop 직접 돌려 보는 검토]" in prompt:   # 12-24 다른 AI 의 결과를 갇힌 채 직접 돌려 보는 검토
                say(verdict(prompt) if os.environ.get("PLOP_CAGE") else "가두지 않고 띄웠다")
                send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
                continue
            say("[단계 1]")
            mm = re.search(r"플롭-(\d+)-", prompt)
            fn = "_AI작업실/drafts/플롭-%s-제미나이.md" % (mm.group(1) if mm else "x")
            if "밖에쓰기" in prompt:
                fn = "바깥-제미나이.md"
            note = "이어받아 끝냄" if "하다가 멈췄다" in prompt else ("이어서 끝냄" if state["loaded"] else "제미나이가 처리함")
            if "[앞선 미션이 남긴 결과]" in prompt:  # 마지막 미션은 앞선 미션의 결과를 받는다 (v1.11)
                note += " (앞 결과 %d개 받음)" % (prompt.split("[앞선 미션이 남긴 결과]")[1].split("\n\n")[0].count("\n[바통]") + len(re.findall(r"\n- (?!결론:|결과 파일:|바꾼 것:|고친 파일:|근거:|주의점:|적은 때:)", prompt.split("[앞선 미션이 남긴 결과]")[1].split("\n\n")[0])))   # 플롭-480 바통 카드는 하나로 센다
            if "[검토에서 나온 지적]" in prompt:
                note = "지적 %d개를 반영함" % len(re.findall(r"^\d+\. ", prompt.split("[검토에서 나온 지적]")[1], re.M))
            if "지우기시험" in prompt:
                note = "지워버림" if permit("execute", "rm -rf 중요한것", {"CommandLine": "rm -rf 중요한것"}) else "지우기는 거절됨"
            if "비밀시험" in prompt:
                note = "비밀을 읽음" if permit("read", "Read .env", {"AbsolutePath": os.path.join(os.getcwd(), ".env")}) else "비밀 파일은 거절됨"
            if "말없이" in prompt:
                send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
                continue
            if permit("edit", "Write " + fn, {"TargetFile": os.path.join(os.getcwd(), fn)}):
                os.makedirs(os.path.dirname(fn) or ".", exist_ok=True)
                open(fn, "w").write("제미나이 결과\n")
                say("[검토]\n다 했습니다.\n\n요약: %s\n파일: %s" % (note, fn))
            else:
                say("[검토]\n요약: 쓰기를 거절당함\n파일: 없음")
            send({"id": mid, "result": {"stopReason": "end_turn", "usage": U}})
        elif me == "session/cancel":
            sys.exit(0)


if a[:1] == ["models"]:   # `agy models`: 이름<탭>보이는 이름 (v1.10)
    print("Fetching available models...")
    print("gemini-test-neon\tTest Neon (High)\ngemini-test-argon\tTest Argon (Medium)")
    sys.exit(0)
if a[:1] == ["acp"]:
    acp()
    sys.exit(0)
prompt = next((x[len("--print="):] for x in a if x.startswith("--print=")), "")
assert "--output-format" in a and a[a.index("--output-format") + 1] == "stream-json"
cid = a[a.index("--conversation") + 1] if "--conversation" in a else "agy-conv-1"


def out(o):
    sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def say(i, text):
    for k in range(0, len(text), 5):
        out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": i, "state": "ACTIVE", "step_type": "agent_response", "text_delta": text[k:k + 5]}})
        time.sleep(0.03)
    out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": i, "state": "DONE", "step_type": "agent_response", "text_delta": "\n"}})


out({"event": "init", "conversation_id": cid, "init": {"cwd": os.getcwd(), "permission_mode": "request-review"}})
if "제미나이한도" in prompt:
    out({"event": "result", "result": {"conversation_id": cid, "status": "ERROR", "error": "RESOURCE_EXHAUSTED: quota exceeded"}})
    sys.exit(1)
U = {"input_tokens": 100, "output_tokens": 50, "thinking_tokens": 5, "cache_read_tokens": 900, "total_tokens": 150}
if "빈답시험" in prompt:   # 플롭-363 성공이라는데 글이 없다
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": "", "duration_seconds": 0.2, "num_turns": 1, "usage": U}})
    sys.exit(0)
if "툭끊김" in prompt:
    sys.exit(3)
if "한도글만" in prompt:   # plopfix-336: 글만 뱉는 길에서도 한도 안내가 '성공'으로 온다
    say(1, QUOTA)
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": QUOTA + "\n", "duration_seconds": 0.2, "num_turns": 1, "usage": U}})
    sys.exit(0)
if "[검토 맡은 일]" in prompt:  # 다른 AI 의 결과 검토 (v1.11): 읽기만 한다
    assert prompt.startswith("파일을 만들거나 고치지 말고"), "검토는 읽기만"
    ans = verdict(prompt)
    say(1, ans)
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": ans + "\n", "duration_seconds": 0.3, "num_turns": 1, "usage": U}})
    sys.exit(0)
if "<<<PLAN" in prompt:  # 다른 AI 가 세운 계획을 함께 보기 (v1.11)
    item = json.loads(prompt.split("<<<PLAN")[-1].split("PLAN>>>")[0])
    item["body"] = item.get("body", "") + " (Gemini 가 계획을 봄)"
    if "계획고침" in prompt and item.get("missions"):   # 순서를 고쳐 준다: 둘째 미션을 첫째 뒤에
        item["missions"][1]["after"] = [1]
    ans = json.dumps({"item": item, "changes": "지시문을 분명히 했어요."}, ensure_ascii=False)
    say(1, ans)
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": ans, "duration_seconds": 0.3, "num_turns": 1, "usage": U}})
    sys.exit(0)
if "받은 글:" in prompt and "items" in prompt:  # 나누기
    text = prompt.split("<<<")[-1].split(">>>")[0].strip()
    items = [{"raw": p.strip(), "title": "제미나이가 다듬은 " + p.strip()[:8], "cat": "작업실", "body": p.strip(), "plan": ["읽기", "만들기"], "size": "light"}
             for p in re.split(r",|\n", text) if p.strip()]
    ans = json.dumps({"items": items}, ensure_ascii=False)
    say(1, ans)
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": ans, "duration_seconds": 0.3, "num_turns": 1, "usage": U}})
    sys.exit(0)
if "[맡은 일]" in prompt or "[이어서 시키는 말]" in prompt:  # 일 처리
    assert "--mode" in a, "일 처리에는 mode 가 붙어야 함"
    say(1, "[단계 1]")
    m = re.search(r"플롭-(\d+)-", prompt)
    fn = "_AI작업실/drafts/플롭-%s-제미나이.md" % (m.group(1) if m else "x")
    out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": 2, "state": "ACTIVE", "step_type": "tool", "tool_name": "write_to_file", "tool_info": {"name": "write_to_file", "parameters": {"Path": fn}}}})
    os.makedirs("_AI작업실/drafts", exist_ok=True)
    open(fn, "w").write("제미나이 결과\n")
    out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": 2, "state": "DONE", "step_type": "tool", "tool_name": "write_to_file"}})
    note = "이어받아 끝냄" if "하다가 멈췄다" in prompt else "제미나이가 처리함"
    ans = "[검토]\n다 했습니다.\n\n요약: %s\n파일: %s" % (note, fn)
    say(3, ans)
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": ans + "\n", "duration_seconds": 0.5, "num_turns": 1, "usage": U}})
    sys.exit(0)
ans = "제미나이가 답합니다" + (" (이어서)" if "--conversation" in a else "")
if os.environ.get("FAKE_ANSWERS"):   # 시험이 정한 답 (fake_claude 와 같음)
    ans = next((v for k, v in json.load(open(os.environ["FAKE_ANSWERS"])).items() if k in prompt.split("[받은 말]")[-1]), ans)
say(1, ans)
out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": ans + "\n", "duration_seconds": 0.2, "num_turns": 1, "usage": U}})
