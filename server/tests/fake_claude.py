#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""시험용 가짜 claude. 실제 Claude 를 부르지 않고 같은 모양의 출력을 낸다. (PLOP_CLAUDE 로 지정)"""
import json, os, subprocess, sys, time, re

a = sys.argv[1:]
if "--input-format" in a and a[a.index("--input-format") + 1] == "stream-json":   # talkfast-1203 켜 둔 길: 첫 줄만 받고 답한 뒤 끝난다
    _l = sys.stdin.readline()
    try:
        _c = json.loads(_l)["message"]["content"]
        prompt = _c if isinstance(_c, str) else " ".join(x.get("text", "") for x in _c if isinstance(x, dict))
    except Exception:
        prompt = _l
else:
    prompt = sys.stdin.read()
ANSWERS = os.environ.get("FAKE_ANSWERS")   # 시험이 정한 대화의 답 {"받은 말에 든 글": "답"}. 불릴 때마다 받은 글을 옆(.told)에 적는다
if ANSWERS:
    with open(ANSWERS + ".told", "a") as _f:
        _f.write(json.dumps({"talk": "--include-partial-messages" in a, "text": prompt,
                             "sys": a[a.index("--append-system-prompt") + 1] if "--append-system-prompt" in a else ""}, ensure_ascii=False) + "\n")
import re as _re1166
prompt = _re1166.sub(r"\n*\[이 일을 맡기기 전에 나눈 대화[^\n]*\n(?:[^\n]+\n?)*", "\n", prompt)  # 1.16.6 앞 대화 덩이는 보지 않는다 (앞 시험의 낱말에 끌리지 않게)
fmt = a[a.index("--output-format") + 1]
U = {"input_tokens": 10, "output_tokens": 200, "cache_read_input_tokens": 3000, "cache_creation_input_tokens": 400}


def out(o):
    sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
    sys.stdout.flush()


VERDICT_OK = "[단계 1]\n결과를 읽음\n[검토]\n판정: 통과\n요약: 고칠 것이 없음\n파일: 없음"
VERDICT_FIX = "[단계 1]\n결과를 읽음\n[검토]\n판정: 고칠 것 있음\n고칠 것:\n1. 둘째 문단의 숫자가 원문과 다름\n2. 마지막 표가 빠짐\n요약: 고칠 것 두 가지\n파일: 없음"


def missions(raw):
    """큰 일을 미션으로 나누는 흉내 (v1.11): 따로 할 수 있는 둘과, 그 둘을 모으는 마지막 하나."""
    return [{"title": "자료 조사하기", "body": "자료를 조사한다.", "need": "research", "level": "normal", "uses": ["web"], "after": []},
            {"title": "계산 스크립트 만들기", "body": "계산 스크립트를 만든다." + (" 천천히" if "천천히" in raw else ""), "need": "code", "level": "normal", "uses": [], "after": []},
            {"title": "모아서 보고서 쓰기", "body": "앞의 결과를 모아 보고서를 쓴다.", "need": "write", "level": "normal", "uses": [], "after": [1, 2]}]


if fmt == "json" and "<<<REPORT" in prompt:  # 끝난 일 보고 고쳐 쓰기 (1.15): 영어는 한국어로, 바뀐 것이 없으면 결과 글에서 하나
    body = prompt.split("<<<REPORT")[-1].split("REPORT>>>")[0]
    rep = json.loads(body.split("\n\n[")[0])
    eng = len(re.findall(r"[A-Za-z]{3,}", rep.get("head") or "")) >= 3
    got = {"head": "한국어로 고친 요약이에요." if eng else rep.get("head"), "changes": rep.get("changes") or ([{"before": "끝남 창이 길었음", "after": "끝남 창이 짧아짐"}] if "보고시험" in prompt else []),
           "evidence": rep.get("evidence") or [], "missed": "확인 답이 없어 올리지 못함" if rep.get("missed") else ""}
    if "[AI 가 마지막에 한 말]" in prompt:
        got["said"] = "마지막 말을 한국어로 옮겼어요."
    with open(os.path.join(os.environ.get("PLOP_WORK_DIR") or ".", "gate.log"), "a") as f:
        f.write("%s\n" % (a[a.index("--model") + 1] if "--model" in a else "-"))
    out({"type": "result", "subtype": "success", "is_error": False, "result": json.dumps(got, ensure_ascii=False), "usage": U, "total_cost_usd": 0.001, "duration_ms": 200, "num_turns": 1})
    sys.exit(0)
if fmt == "json" and "'일로 맡기기' 단추를" in prompt:  # 답한 뒤 맡길 일이 남았나 (offer.py)
    out({"type": "result", "subtype": "success", "is_error": False, "result": "3. 판정: %s" % ("네" if "바꿔 줘\n>>>" in prompt else "아니요"), "usage": U, "total_cost_usd": 0.0001, "duration_ms": 90, "num_turns": 1})
    sys.exit(0)
if fmt == "json" and "<<<PLAN" in prompt:  # 다른 AI 가 세운 계획을 함께 보기 (v1.11)
    item = json.loads(prompt.split("<<<PLAN")[-1].split("PLAN>>>")[0])
    item["body"] = item.get("body", "") + " (Claude 가 계획을 봄)"
    out({"type": "result", "subtype": "success", "is_error": False, "result": json.dumps({"item": item, "changes": "지시문을 분명히 했어요."}, ensure_ascii=False),
         "usage": U, "total_cost_usd": 0.01, "duration_ms": 300, "num_turns": 1})
    sys.exit(0)
if "일 단위로 나누는" in prompt and "\n받은 글:\n<<<" in prompt and fmt != "json":   # 1.16.12 사진이 붙은 나누기는 읽기 도구를 달고 온다
    with open(os.path.join(os.environ.get("PLOP_WORK_DIR") or ".", "plan-tools.log"), "a") as f:
        f.write("%s\t%s\n" % (a[a.index("--tools") + 1] if "--tools" in a else "-", "사진" if "\n[사진]\n" in prompt else "-"))
    fmt = "json"
if fmt == "json":  # 나누기
    text = prompt.split("<<<")[-1].split(">>>")[0].strip()
    items = [{"raw": p.strip(), "title": "다듬은 " + p.strip()[:10], "cat": "작업실", "body": p.strip() + " 를 처리한다.",
              "plan": ["자료 읽기", "결과 만들기", "확인하고 저장"]} for p in re.split(r",|그리고|\n", text) if p.strip()]
    for it in items:  # 플롭 자체를 고쳐 달라는 말 (v1.7)
        if "플롭 화면" in it["raw"]:
            it["feedback"] = True
        m = re.search(r"need=(\w+)", it["raw"])  # 일의 성격을 적어 주는 흉내 (v1.9)
        if m:
            it["need"] = m.group(1)
        if "큰일" in it["raw"]:
            it["size"] = "heavy"
        if "미션나눔" in it["raw"]:
            it["missions"] = missions(it["raw"])
        m = re.search(r"앞일=(\d+)", it["raw"])  # 앞 일을 바꾸는 말 (plopfix-139): 앞 일 목록에 그 번호가 보여야 적는다
        if m and re.search(r"#%s \[" % m.group(1), prompt):
            it["amends"] = int(m.group(1))
        m = re.search(r"같은일=(\d+)", it["raw"])  # 앞 일과 같은 일을 다시 맡긴 말 (plopfix-248)
        if m and re.search(r"#%s \[" % m.group(1), prompt):
            it["amends"], it["same"] = int(m.group(1)), True
        m = re.search(r"순서=(\w+)", it["raw"])  # 줄의 어디에 설지 (plopfix-330): first · last · 그 앞에 설 일 번호
        if m:
            it["order"], it["order_why"] = (int(m.group(1)) if m.group(1).isdigit() else m.group(1)), "시험에서 정한 까닭"
        m = re.search(r"level=(\w+)", it["raw"])  # 난이도와 꼭 필요한 것을 적어 주는 흉내 (v1.10)
        if m:
            it["level"] = m.group(1)
        m = re.search(r"uses=([\w+]+)", it["raw"])
        if m:
            it["uses"] = m.group(1).split("+")
    m = re.search(r"나누기늦게=(\d+)", text)  # 이 글만 나누기를 늦게 끝낸다 (plopfix-330: 나누는 사이에 뒤 글이 먼저 합쳐지는 경우)
    time.sleep(float(m.group(1)) if m else float(os.environ.get("FAKE_PLAN_DELAY", "0.5")))
    out({"type": "result", "subtype": "success", "is_error": False, "result": "```json\n" + json.dumps({"items": items}, ensure_ascii=False) + "\n```",
         "usage": U, "total_cost_usd": 0.01, "duration_ms": 500, "num_turns": 1})
    sys.exit(0)

assert "ANTHROPIC_API_KEY" not in os.environ, "API 키가 넘어오면 안 됨"
if "--include-partial-messages" in a and "[검토 맡은 일]" in prompt:  # 다른 AI 의 결과 검토 (v1.11): 읽기만 하는 도구로 불린다
    assert "Read,Glob,Grep" in " ".join(a) and "--mcp-config" not in a, "검토는 읽기 도구만"
    out({"type": "system", "subtype": "init", "session_id": "review-sess-1"})
    answer = VERDICT_FIX if "검토지적" in prompt else VERDICT_OK
    out({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": answer}}})
    time.sleep(0.2)
    out({"type": "result", "subtype": "success", "is_error": False, "result": answer, "usage": U, "total_cost_usd": 0.02, "duration_ms": 300, "num_turns": 1})
    sys.exit(0)
if "--include-partial-messages" in a:  # 바로 답하기
    out({"type": "system", "subtype": "init", "session_id": "talk-sess-1"})
    resumed = "--resume" in a
    got = prompt.split("[받은 말]")[-1]
    with open("talk.log", "a") as _f:   # talkfast-1203 어떻게 켜졌는지 적는다
        _sp = a[a.index("--append-system-prompt") + 1] if "--append-system-prompt" in a else ""
        _f.write(" ".join(x for x, y in (("warm", "--input-format" in a), ("lean", "--disable-slash-commands" in a), ("resume", resumed),
                                         ("fixed-system", "받은 말 바로 앞의 [지금 plop 현황]" in _sp)) if y) + "\n")
    if "느린대화" in got:
        time.sleep(float(os.environ.get("FAKE_TALK_SLOW", "4")))
    answer = ("보관함 둘째 줄이 글씨체 자료예요.\n[플롭 피드백] 대화창에서 사진 첨부가 안 됨\n[일로 넘김] 글씨체 자료 두 개 비교표 만들기" if "섞어말" in got else
              "[일로 넘김] 섞인답전부 정리하기" if "전부일" in got else
              "[적어 두기]" if "적기만" in got else "가까운 세탁소는 8시까지 해요.\n[적어 두기] 내일 5시 세탁소 들르기\n[적어 두기] 우유 사기" if "적고답" in got else
              "[플롭 피드백]" if "글씨가 작아" in got else "[일로 넘김]" if "넘겨" in got else ("이어서 답합니다. " if resumed else "") + "바로 답합니다: " + prompt[:20])
    if ANSWERS:
        answer = next((v for k, v in json.load(open(ANSWERS)).items() if k in got), answer)
    for i in range(0, len(answer), 4):
        out({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": answer[i:i + 4]}}})
        time.sleep(0.08)
    if "한도" in got:
        out({"type": "result", "subtype": "success", "is_error": True, "result": "You've hit your 5-hour limit · resets 10:20am", "usage": U})
        sys.exit(1)
    out({"type": "result", "subtype": "success", "is_error": False, "result": answer, "usage": U, "total_cost_usd": 0.02, "duration_ms": 700, "num_turns": 1})
    sys.exit(0)
if "가벼운 부탁 안내" in " ".join(a):   # 가벼운 부탁 (v1.12): 가볍게 시작했는지 적고, "크게넘김"이면 일로 넘긴다
    with open("quick.log", "a") as f:
        f.write("%s\t%s\n" % ("strict" if "--strict-mcp-config" in a else "-", a[a.index("--model") + 1] if "--model" in a else "-"))
    if "크게넘김" in prompt:
        out({"type": "system", "subtype": "init", "session_id": "quick-sess"})
        out({"type": "result", "subtype": "success", "is_error": False, "result": "[일로 넘김]", "usage": U, "total_cost_usd": 0.01, "duration_ms": 200, "num_turns": 1})
        sys.exit(0)
model = a[a.index("--model") + 1] if "--model" in a else ""
with open("models.log", "a") as f:   # 어떤 모델로 불렸는지 (v1.11.5 시험)
    f.write("%s\t%s\t%s\n" % (model or "-", "fix" if "[플롭 고치기 일]" in prompt else "-", (prompt.split("\n\n", 1)[-1] if prompt.startswith("[이 일의 번호와 진행 표시]") else prompt).split("\n")[0][:60]))   # tests-1210 일 글 맨 앞의 번호·단계 머리(플롭-522)는 건너뛴다
if "Fable한도" in prompt and model == "fable":   # 모델만의 한도 (v1.11.5): 실제 Claude Code 와 같은 모양
    out({"type": "system", "subtype": "init", "session_id": "sess-fable", "model": "claude-fable-5-2"})
    out({"type": "rate_limit_event", "rate_limit_info": {"status": "rejected", "resetsAt": int(time.time()) + 400000, "rateLimitType": "seven_day_overage_included",
         "unifiedWindows": {"five_hour": {"utilization": 0.31, "resetsAt": int(time.time()) + 7200, "status": "allowed"},
                            "seven_day": {"utilization": 0.56, "resetsAt": int(time.time()) + 400000, "status": "allowed"},
                            "seven_day_overage_included": {"utilization": 1, "resetsAt": int(time.time()) + 400000, "status": "rejected"}}}})
    out({"type": "result", "subtype": "success", "is_error": True, "result": "You've hit your Fable limit · resets Dec 3 at 1am", "usage": U})
    sys.exit(1)
out({"type": "system", "subtype": "init", "session_id": "sess-fake-1"})
out({"type": "rate_limit_event", "rate_limit_info": {"status": "allowed", "resetsAt": int(time.time()) + 7200, "rateLimitType": "five_hour",
     "unifiedWindows": {"five_hour": {"utilization": 0.37, "resetsAt": int(time.time()) + 7200, "status": "allowed"},
                        "seven_day": {"utilization": 0.96 if os.path.exists("week96") else 0.17, "resetsAt": int(time.time()) + 500000, "status": "allowed"}}}})
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 1]\n읽는 중"}]}})
time.sleep(0.4)
if "한도시험" in prompt and not os.path.exists("limit-once"):
    open("limit-once", "w").write("1")
    out({"type": "rate_limit_event", "rate_limit_info": {"status": "rejected", "resetsAt": int(time.time()) + 2, "rateLimitType": "five_hour",
         "unifiedWindows": {"five_hour": {"utilization": 1, "resetsAt": int(time.time()) + 2, "status": "rejected"}}}})
    out({"type": "result", "subtype": "success", "is_error": True, "result": "You've hit your 5-hour limit · resets soon", "usage": U})
    sys.exit(1)
if "한번멈춤" in prompt and not os.path.exists("stop-once"):  # 미션 하나가 멈췄다가 다시 하면 되는 시험 (v1.11)
    open("stop-once", "w").write("1")
    out({"type": "result", "subtype": "error_during_execution", "is_error": True, "result": "", "usage": U})
    sys.exit(1)
if "실패" in prompt:
    out({"type": "result", "subtype": "error_during_execution", "is_error": True, "result": "", "usage": U})
    sys.exit(1)
if "push" in prompt.split("[지금 함께 진행 중인 다른 일]")[0]:  # 허락 요청을 진짜 경로(approve.py)로 보낸다 (함께 도는 다른 일의 제목은 보지 않는다)
    cfg = json.load(open(a[a.index("--mcp-config") + 1]))["mcpServers"]["plopgate"]
    env = dict(os.environ); env.update(cfg["env"])
    p = subprocess.Popen([cfg["command"]] + cfg["args"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
    def rpc(i, method, params):
        p.stdin.write((json.dumps({"jsonrpc": "2.0", "id": i, "method": method, "params": params}) + "\n").encode()); p.stdin.flush()
        return json.loads(p.stdout.readline())
    rpc(1, "initialize", {"protocolVersion": "2024-11-05"})
    assert rpc(2, "tools/list", {})["result"]["tools"][0]["name"] == "approve"
    r = rpc(3, "tools/call", {"name": "approve", "arguments": {"tool_name": "Bash", "input": {"command": "git push origin main"}}})
    verdict = json.loads(r["result"]["content"][0]["text"])
    r2 = rpc(4, "tools/call", {"name": "approve", "arguments": {"tool_name": "Bash", "input": {"command": "mkdir -p _AI작업실/drafts && ls -la _AI작업실/drafts"}}})
    assert json.loads(r2["result"]["content"][0]["text"])["behavior"] == "allow", "해가 없는 명령은 카드 없이 통과해야 함"
    p.stdin.close()
    out({"type": "assistant", "message": {"content": [{"type": "text", "text": "허락 결과: " + verdict["behavior"]}]}})
    note = "push 함" if verdict["behavior"] == "allow" else "push 는 거절되어 하지 않음"
elif "고르기시험" in prompt.split("[지금 함께 진행 중인 다른 일]")[0] and "골랐어요" not in prompt and "답했어요" not in prompt:   # choice-1210 일하는 중에 고르는 카드를 내고, 멈추지 않고 하다가 답을 본다
    cfg = json.load(open(a[a.index("--mcp-config") + 1]))["mcpServers"]["plopgate"]
    env = dict(os.environ); env.update(cfg["env"])
    p = subprocess.Popen([cfg["command"]] + cfg["args"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
    def rpc(i, method, params):
        p.stdin.write((json.dumps({"jsonrpc": "2.0", "id": i, "method": method, "params": params}) + "\n").encode()); p.stdin.flush()
        return json.loads(p.stdout.readline())
    rpc(1, "initialize", {"protocolVersion": "2024-11-05"})
    names = [t["name"] for t in rpc(2, "tools/list", {})["result"]["tools"]]
    assert "ask_choice" in names and "choice_answer" in names, names
    perm = json.loads(rpc(3, "tools/call", {"name": "approve", "arguments": {"tool_name": "mcp__plopgate__ask_choice", "input": {}}})["result"]["content"][0]["text"])
    assert perm["behavior"] == "allow", "plop 자신의 도구는 묻지 않아야 함"
    made = json.loads(rpc(4, "tools/call", {"name": "ask_choice", "arguments": {
        "q": "설정에 남은 '나를 기억하기'를 어디로 옮길까요", "rec": 0, "why": "자동화와 함께 두면 찾기 쉬워요.",
        "options": [{"label": "자동화의 내 기능 맨 위", "does": "설정에서 빼고 자동화 첫 줄에 둬요."},
                    {"label": "메모 화면 맨 위", "does": "메모 머리 아래 한 줄로 둬요."},
                    {"label": "설정에 그대로 두기", "does": "지금처럼 설정 맨 아래에 둬요."}]}})["result"]["content"][0]["text"])
    with open(os.path.join(os.environ.get("PLOP_WORK_DIR") or ".", "choice.log"), "a") as f:
        f.write(json.dumps(made, ensure_ascii=False) + "\n")
    got, end = {}, time.time() + float(os.environ.get("FAKE_CHOICE_WAIT", "6"))
    while time.time() < end:   # 추천대로 일하는 흉내 + 틈틈이 답 보기
        time.sleep(0.4)
        got = json.loads(rpc(5, "tools/call", {"name": "choice_answer", "arguments": {"id": made["id"]}})["result"]["content"][0]["text"])
        if got.get("status") != "pending":
            break
    p.stdin.close()
    note = "답 받음: %s" % (got.get("label") or got.get("words")) if got.get("status") == "answered" else "답이 없어 추천대로 해 둠"
elif "고르기줄시험" in prompt.split("[지금 함께 진행 중인 다른 일]")[0] and "골랐어요" not in prompt and "답했어요" not in prompt:
    note = "추천대로 해 둠\n고르기: " + json.dumps({"q": "새 판을 어디에 먼저 넣을까요", "rec": 0, "hold": "보류" in prompt,
                                              "options": [{"label": "아이폰 먼저", "does": "아이폰에 넣고 Mac 은 밤에 넣어요."},
                                                          {"label": "Mac 먼저", "does": "Mac 에 넣고 아이폰은 내일 넣어요."}]}, ensure_ascii=False)
elif "골랐어요" in prompt or "답했어요" in prompt:
    note = "고른 대로 이어서 마무리함"
else:
    note = "처리함"
if "천천히" in prompt:  # 여러 일이 동시에 도는지 보는 시험 (v1.7)
    time.sleep(float(os.environ.get("FAKE_SLOW", "3")))
if "[지금 함께 진행 중인 다른 일]" in prompt:
    note += " (함께)"
_wsm = re.search(r"(/[^\s()]+/plop-고치기사본/\d+/plop)", prompt)
if _wsm and "[플롭 고치기" in prompt:   # 12-03 사본에서 고치기 시험: 원문의 "사본편집=파일:줄:새글" 대로 사본을 고친다
    _own = prompt.split("[지금 함께 진행 중인 다른 일]")[0]
    if "더천천히" in _own:
        time.sleep(float(os.environ.get("FAKE_SLOWER", "4")))
    for _rel, _ln, _new in re.findall(r"사본편집=([\w./-]+):(\d+):(\S+)", _own):
        _p = os.path.join(_wsm.group(1), _rel)
        _L = open(_p).read().split("\n")
        _L[int(_ln) - 1] = _new
        open(_p, "w").write("\n".join(_L))
    if "다시 얹고" in _own:
        open(os.path.join(_wsm.group(1), "zz_note.txt"), "a").write("rebased-by-fake\n")
    with open("ws.log", "a") as f:
        f.write("%s\n" % _wsm.group(1))
if "[바뀐 요청]" in prompt or "[뒤에 들어온 요청으로 바뀐 점" in prompt:  # 뒤 요청이 앞 일을 바꿈 (plopfix-139)
    note += " (바뀐 요청 반영)"
if "[앞선 미션이 남긴 결과]" in prompt:  # 마지막 미션은 앞선 미션의 결과를 받는다 (v1.11)
    note += " (앞 결과 %d개 받음)" % (prompt.split("[앞선 미션이 남긴 결과]")[1].split("\n\n")[0].count("\n[바통]") + len(re.findall(r"\n- (?!결론:|결과 파일:|바꾼 것:|고친 파일:|근거:|주의점:|적은 때:)", prompt.split("[앞선 미션이 남긴 결과]")[1].split("\n\n")[0])))   # 플롭-480 바통 카드는 하나로 센다
if "[검토에서 나온 지적]" in prompt:
    note = "지적 %d개를 반영함" % len(re.findall(r"^\d+\. ", prompt.split("[검토에서 나온 지적]")[1], re.M))
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 2]"}, {"type": "tool_use", "name": "mcp__gemini-pro__gemini_ask", "input": {}}]}})
time.sleep(0.4)
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[검토]"}]}})
os.makedirs("_AI작업실/drafts", exist_ok=True)
m = re.search(r"플롭-(\d+)-", " ".join(a))
fn = "_AI작업실/drafts/플롭-%s-결과.md" % (m.group(1) if m else "x")
open(fn, "w").write("결과\n")
time.sleep(0.3)
extra = ""
if "시안" in prompt.split("[지금 함께 진행 중인 다른 일]")[0]:  # 눌러 보는 html 결과와 내가 할 일 (v1.8.2)
    fn = fn[:-3] + ".html"
    open(fn, "w").write("<!doctype html><button onclick=\"this.textContent='눌림'\">시안 1</button>")
    extra = "\n못 한 것: 올리기는 확인 답이 없어 하지 않음\n내가 할 일: 시안 보고 하나 고르기 | 결과 파일에 시안이 있어요. 번호를 적어 주세요."
head = "다 했습니다."
if "영어보고" in prompt.split("[지금 함께 진행 중인 다른 일]")[0]:  # 1.15 문지기 시험: 영어로 끝맺고 Flop 이라 씀, AI 가 할 수 있는 일을 내 할 일로 넘김
    head = "I finished the change to Flop. The settings page now shows every switch, and I checked it in the browser."
    note = "I updated the Flop settings so every switch is visible now"
    extra += "\n내가 할 일: 시험 돌려서 확인하기 | 터미널에서 돌려 보세요.\n내가 할 일: 본인 계정으로 로그인하기 | Apple 계정 로그인이 필요해요."
if "보고시험" in prompt.split("[지금 함께 진행 중인 다른 일]")[0]:
    extra += "\n바뀐 것: 설정 창에 스위치 3개만 보임 → 스위치 7개가 모두 보임\n근거: 고친 화면을 브라우저로 열어 봄"
if "기한시험" in prompt.split("[지금 함께 진행 중인 다른 일]")[0]:  # 내 할 일의 기간 (v1.15.1)
    extra = ("\n내가 할 일: 서류에 서명하기 | 인쇄해서 서명해 주세요. | 금요일"
             "\n내가 할 일: 시안 고르기 | 결과 파일을 보고 골라 주세요."
             "\n내가 할 일: 은행 앱 로그인 | 오늘 15시 전에 로그인해 주세요. | 없음")
out({"type": "result", "subtype": "success", "is_error": False, "session_id": "sess-fake-1",
     "result": "%s\n\n요약: %s\n파일: %s%s%s" % (head, note, fn, extra, "\n다시 켜기: 필요" if "다시켜기시험" in prompt else ""), "usage": U, "total_cost_usd": 0.12, "duration_ms": 1100, "num_turns": 3})
