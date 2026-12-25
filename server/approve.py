#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""승인 중계 연결부.

Claude Code 를 `--permission-prompt-tool mcp__plopgate__approve` 로 띄우면, 허락이 필요한 순간마다
Claude Code 가 이 프로그램의 approve 도구를 부른다. 이 프로그램은 플롭(127.0.0.1)에 확인 카드를 올리고
답이 올 때까지 기다렸다가 허용/거절을 돌려준다. 표준 라이브러리만 쓴다.

환경 변수: PLOP_URL (예: http://127.0.0.1:8787), PLOP_JOB_ID
"""
import oops  # c1-1210
import oldnames
import json, os, re, shlex, sys, time, urllib.request, urllib.error

PLOP = os.environ.get("PLOP_URL", "http://127.0.0.1:8787").rstrip("/")
JOB = os.environ.get("PLOP_JOB_ID")
POLL = 25
DIRECT = urllib.request.build_opener(urllib.request.ProxyHandler({}))   # 이 Mac 안의 plop 에 바로 묻는다. http_proxy 가 대신 답하지 못하게
EXPIRED = ("기다리는 시간 안에 답이 없어 이번에는 하지 않기로 했습니다. 이 동작 없이 할 수 있는 데까지 끝내고, "
           "이 동작이 꼭 있어야 하는 부분만 요약에 \"확인이 필요해 하지 못한 것\"으로 한 줄 적으세요. 사용자가 할 일로 넘기지는 마세요.")


def call(path, body=None, timeout=40):
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(PLOP + path, data=data, method="POST" if data is not None else "GET",
                                 headers={"Content-Type": "application/json"})
    with DIRECT.open(req, timeout=timeout) as r:
        return json.loads(r.read().decode("utf-8"))


def _sbx_check(tool_name, tool_input):
    """sandbox-1203 샌드박스 안에서 도는 고치기 일이 dangerouslyDisableSandbox 로 밖에서 다시 돌리려 하면 먼저 거른다.
    정해 둔 프로그램(가상 아이폰·xcodebuild·화면 찍기)이 아니면 묻지 않고 거절할 말을, 괜찮으면 None (보통 허락 길로)."""
    raw = os.environ.get("PLOP_SBX")
    if not raw or tool_name != "Bash" or not isinstance(tool_input, dict) or not tool_input.get("dangerouslyDisableSandbox"):
        return None
    try:
        sb = json.loads(raw)
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import jobsbox
        ok, why = jobsbox.escape_ok(str(tool_input.get("command") or ""), sb.get("roots") or [], sb.get("cwd"))
    except Exception as e:
        ok, why, sb = False, "확인하지 못했어요 (%s)" % type(e).__name__, {}
    sup = False if ok else _super_on()   # super-1210 슈퍼권한이 켜져 있으면 거절하지 않고 plop 에 넘긴다 (plop 이 종류를 보고 정하고 쓴 곳을 남김)
    try:
        with open(sb.get("log") or os.devnull, "a", encoding="utf-8") as f:
            f.write(json.dumps(dict({"at": time.time(), "ok": ok, "why": why, "command": str(tool_input.get("command") or "")[:400]},
                                    **({"super": True} if sup else {})), ensure_ascii=False) + "\n")
    except Exception as _oops_e:
        oops.note(_oops_e)
    if ok:
        return None
    try:
        text = jobsbox.refuse_text(why, sb.get("roots") or [])
    except Exception:
        text = "샌드박스 밖에서 다시 돌리는 것은 거절했어요. 사본 안에서만 고치세요."
    if sup:
        return {"super": True, "why": why, "refuse": text}
    return text


def _super_on():
    """super-1210 plop 의 슈퍼권한 모드가 켜져 있나. 일 번호가 없거나(시험), 옛 plop(길 없음)이거나, 닿지 않으면 꺼진 것으로 본다."""
    if not JOB:
        return False
    try:
        return call("/internal/super?job=%d" % int(JOB), timeout=10).get("on") is True
    except Exception:
        return False


def decide(tool_name, tool_input, call_id=""):
    """플롭에 묻고 (behavior, message) 를 돌려준다. 플롭에 닿지 못하면 거절."""
    if str(tool_name).startswith(("mcp__%s__" % oldnames.GATE, "mcp__plop__")):   # extend-1211 plop 도구(plop_mcp)도 서버가 한도를 지켜 묻지 않는다
        return "allow", ""   # choice-1210 plop 자신의 도구(고르는 카드 내기·답 보기)는 묻지 않는다
    sbx = _sbx_check(tool_name, tool_input)
    if sbx and not isinstance(sbx, dict):
        return "deny", sbx
    try:
        body = {"job_id": int(JOB) if JOB else None, "tool_name": tool_name, "tool_input": tool_input, "cwd": os.getcwd(), "call": str(call_id or "")}
        if isinstance(sbx, dict):   # super-1210 슈퍼권한: 샌드박스 밖 다시 돌리기를 plop 이 정한다 (꺼졌으면 plop 이 refuse 말로 거절)
            body.update(sbx_escape=sbx.get("why") or "샌드박스 밖", sbx_refuse=sbx.get("refuse") or "")
        end = time.time() + 120   # 12-03 plop 이 다시 켜지는 몇 초 동안은 닿지 않는다: 잠깐 기다렸다 다시 묻는다
        while True:
            try:
                made = call("/internal/asks", body)
                break
            except (urllib.error.URLError, OSError):
                if time.time() > end:
                    raise
                time.sleep(3)
        aid = made["id"]
        a = made if made.get("status") in ("allowed", "denied") else None  # 묻지 않고 바로 정해진 것 (항상 허용, 기억한 허락, 금지)
        while True:
            if a is None:
                try:
                    a = call("/internal/asks/%s?wait=%d" % (aid, POLL), timeout=POLL + 15)
                except (urllib.error.URLError, OSError):
                    time.sleep(3)
                    continue
            st = a.get("status")
            if st == "allowed":
                return "allow", ""
            if st == "denied":
                if a.get("message"):  # 설정에서 금지한 종류
                    return "deny", a["message"]
                extra = (" 사용자의 말: " + a["note"]) if a.get("note") else ""
                return "deny", "사용자가 plop 에서 거절했습니다. 이 동작은 하지 말고, 할 수 있는 다른 방법으로 이어가거나 못 한 부분을 요약에 적으세요." + extra
            if st == "expired":
                return "deny", EXPIRED
            a = None
    except Exception as e:  # 플롭이 꺼져 있는 등
        return "deny", "plop 에 물어볼 수 없어 거절로 처리했습니다 (%s)." % type(e).__name__


def _patch_steps(text):
    """Codex 의 apply_patch 글 → Claude 의 고치기 도구 꼴 [(이름, 입력)]. 파일마다 따로 묻는다."""
    out = []
    for what, path in re.findall(r"^\s*\*\*\* (Add File|Update File|Delete File|Move to): (.+?)\s*$", text, re.M):
        path = os.path.abspath(path)
        out.append(("Bash", {"command": "rm " + shlex.quote(path)}) if what == "Delete File" else
                   ("Write" if what == "Add File" else "Edit", {"file_path": path}))
    if not out:
        raise ValueError("고칠 파일을 알 수 없음")
    return out


def hook(out=None):
    """Codex 의 훅이고, 사용자의 Chrome 을 붙인 Claude Code 의 훅이다(그 도구는 허락 도구를 안 거칠 수 있다). PreToolUse 에서 plop 에 묻는다. 허락되면 아무 말 없이 끝내고, 아니면 거절을 적는다.
    훅이 실패하거나 답에 다른 글이 섞이면 그냥 지나가므로, 모르는 것은 거절하고 답(out) 말고는 표준 출력에 내보내지 않는다."""
    try:
        m = json.loads(sys.stdin.read())
        name, ti = m["tool_name"], m["tool_input"]
        if name.startswith("mcp__node_repl__"):   # 화면 조작은 일을 시작할 때 이미 허용받는다(preview). 누를 때마다 묻지 않는다
            return
        if m["hook_event_name"] == "PermissionRequest":   # PreToolUse 에서 이미 물었다. Codex 자체 연결(codex_apps)은 그 훅을 안 거칠 수 있어 맡겨 둔다
            if name.startswith("mcp__") and not name.startswith("mcp__codex_apps"):
                print(json.dumps({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}}), file=out, flush=True)
            return
        os.chdir(m.get("cwd") or ".")
        for name, ti in _patch_steps(ti["command"]) if name == "apply_patch" else [(name, ti)]:
            behavior, message = decide(name, ti, m.get("tool_use_id"))
            if behavior != "allow":
                break
    except Exception as e:
        behavior, message = "deny", "plop 이 명령을 확인하지 못해 거절로 처리했습니다 (%s)." % type(e).__name__
    if behavior != "allow":
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                                 "permissionDecisionReason": message or "plop 에서 거절했습니다."}}, ensure_ascii=False), file=out, flush=True)


def reply(mid, result=None, error=None):
    msg = {"jsonrpc": "2.0", "id": mid}
    if error is not None:
        msg["error"] = error
    else:
        msg["result"] = result
    sys.stdout.write(json.dumps(msg, ensure_ascii=False) + "\n")
    sys.stdout.flush()


TOOL = {
    "name": "approve",
    "description": "plop 화면의 확인 카드로 사용자에게 허락을 구한다.",
    "inputSchema": {"type": "object", "properties": {
        "tool_name": {"type": "string"}, "input": {"type": "object"}, "tool_use_id": {"type": "string"}},
        "required": ["tool_name", "input"]},
}


# choice-1210 고르는 카드: 일을 멈추지 않고 사용자에게 고르게 한다 (plop choice.py)
CHOICE = {
    "name": "ask_choice",
    "description": ("사용자에게 고르는 카드를 낸다. 답을 기다리지 않고 곧바로 돌아온다. "
                    "사용자의 목표가 갈리는 선택(어느 쪽이냐에 따라 결과물이 크게 달라짐)이나 되돌릴 수 없는 단계 앞에서만, 한 일에 한두 번만 쓴다. "
                    "내고 나면 멈추지 말고 추천안대로 할 수 있는 것을 계속한다. 되돌릴 수 없는 단계는 hold=true 로 내고 그 단계만 하지 않는다. "
                    "끝맺기 전에 choice_answer 로 답을 보고, 답이 왔으면 그대로 맞춘다. 답이 아직 없으면 추천대로 마무리하고 요약에 그렇게 했다고 적는다. 답이 곧바로 함께 오면(Super) 그대로 끝까지 한다."),
    "inputSchema": {"type": "object", "properties": {
        "q": {"type": "string", "description": "묻는 말 한 줄, 해요체, 40자 안팎. 예: 설정에 남은 '나를 기억하기'를 어디로 옮길까요?"},
        "options": {"type": "array", "minItems": 2, "maxItems": 4, "items": {"type": "object", "properties": {
            "label": {"type": "string", "description": "보기 이름, 20자 안팎. 누르면 무엇이 되는지 이것만 읽고도 알 수 있는 일상 말"},
            "does": {"type": "string", "description": "고르면 어떻게 되는지 한 문장, 해요체, 60자 안팎"}},
            "required": ["label", "does"]}},
        "rec": {"type": "integer", "description": "추천하는 보기 번호(0부터). 지금 추천대로 하고 있는 것. 화면에서 가장 눈에 띄니 부탁한 일을 곧바로 나아가게 하는 보기로 한다. 미루기나 그만두기는 추천하지 않는다"},
        "why": {"type": "string", "description": "추천하는 까닭 한 줄(없어도 됨)"},
        "hold": {"type": "boolean", "description": "되돌릴 수 없어 답을 받은 뒤에만 할 단계가 있으면 true"}},
        "required": ["q", "options", "rec"]},
}
CHOICE_ANSWER = {
    "name": "choice_answer",
    "description": "ask_choice 로 낸 카드의 답을 본다. 기다리지 않는다. status: pending(아직)·answered(pick·label 또는 사용자가 쓴 words)·expired.",
    "inputSchema": {"type": "object", "properties": {"id": {"type": "integer"}}, "required": ["id"]},
}


def choice_call(name, args):
    try:
        if name == "ask_choice":
            body = {"job_id": int(JOB) if JOB else None, "q": args.get("q"), "options": args.get("options"),
                    "rec": args.get("rec", 0), "why": args.get("why"), "hold": bool(args.get("hold"))}
            r = call("/internal/choice", body)
            return dict(r, say="카드를 냈어요. 기다리지 말고 추천안대로 이어서 하세요. 끝맺기 전에 choice_answer(id=%s) 로 답을 보세요." % r.get("id"))
        r = call("/internal/choice/%d" % int(args.get("id") or 0))
        return r
    except urllib.error.HTTPError as e:
        try:
            msg = json.loads(e.read().decode("utf-8")).get("error")
        except Exception:
            msg = None
        return {"error": msg or "plop 이 받지 않았어요 (%s)." % e.code}
    except Exception as e:
        return {"error": "plop 에 닿지 못했어요 (%s). 추천안대로 하고 요약에 적으세요." % type(e).__name__}


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            m = json.loads(line)
        except ValueError:
            continue
        mid, method = m.get("id"), m.get("method")
        if method == "initialize":
            ver = (m.get("params") or {}).get("protocolVersion") or "2024-11-05"
            reply(mid, {"protocolVersion": ver, "capabilities": {"tools": {}},
                        "serverInfo": {"name": oldnames.GATE, "version": "1.0.0"}})
        elif method == "tools/list":
            reply(mid, {"tools": [TOOL, CHOICE, CHOICE_ANSWER] if JOB else [TOOL]})
        elif method == "tools/call":
            p = m.get("params") or {}
            args = p.get("arguments") or {}
            if p.get("name") in ("ask_choice", "choice_answer"):
                reply(mid, {"content": [{"type": "text", "text": json.dumps(choice_call(p["name"], args), ensure_ascii=False)}]})
                continue
            tool_input = args.get("input") or {}
            behavior, message = decide(args.get("tool_name") or "?", tool_input, args.get("tool_use_id"))
            out = {"behavior": "allow", "updatedInput": tool_input} if behavior == "allow" else {"behavior": "deny", "message": message}
            reply(mid, {"content": [{"type": "text", "text": json.dumps(out, ensure_ascii=False)}]})
        elif method == "ping":
            reply(mid, {})
        elif mid is not None:
            reply(mid, error={"code": -32601, "message": "method not found"})


if __name__ == "__main__":
    if sys.argv[1:] == ["--hook"]:
        answer = os.fdopen(os.dup(1), "w", encoding="utf-8", errors="replace")
        os.dup2(2, 1)   # 다른 글은 오류 출력으로 보낸다
        hook(answer)
    else:
        main()
