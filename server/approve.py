#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""승인 중계 연결부.

Claude Code 를 `--permission-prompt-tool mcp__hub__approve` 로 띄우면, 허락이 필요한 순간마다
Claude Code 가 이 프로그램의 approve 도구를 부른다. 이 프로그램은 플롭(127.0.0.1)에 확인 카드를 올리고
답이 올 때까지 기다렸다가 허용/거절을 돌려준다. 표준 라이브러리만 쓴다.

환경 변수: HUB_URL (예: http://127.0.0.1:8787), HUB_JOB_ID
"""
import oops  # c1-1210
import json, os, sys, time, urllib.request, urllib.error

HUB = os.environ.get("HUB_URL", "http://127.0.0.1:8787").rstrip("/")
JOB = os.environ.get("HUB_JOB_ID")
POLL = 25
EXPIRED = ("기다리는 시간 안에 답이 없어 이번에는 하지 않기로 했습니다. 이 동작 없이 할 수 있는 데까지 끝내고, "
           "이 동작이 꼭 있어야 하는 부분만 요약에 \"확인이 필요해 하지 못한 것\"으로 한 줄 적으세요. 사용자가 할 일로 넘기지는 마세요.")


def call(path, body=None, timeout=40):
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(HUB + path, data=data, method="POST" if data is not None else "GET",
                                 headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read().decode("utf-8"))


def _sbx_check(tool_name, tool_input):
    """sandbox-1203 샌드박스 안에서 도는 고치기 일이 dangerouslyDisableSandbox 로 밖에서 다시 돌리려 하면 먼저 거른다.
    정해 둔 프로그램(가상 아이폰·xcodebuild·화면 찍기)이 아니면 묻지 않고 거절할 말을, 괜찮으면 None (보통 허락 길로)."""
    raw = os.environ.get("HUB_SBX")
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
        return call("/internal/super", timeout=10).get("on") is True
    except Exception:
        return False


def decide(tool_name, tool_input):
    """플롭에 묻고 (behavior, message) 를 돌려준다. 플롭에 닿지 못하면 거절."""
    sbx = _sbx_check(tool_name, tool_input)
    if sbx and not isinstance(sbx, dict):
        return "deny", sbx
    try:
        body = {"job_id": int(JOB) if JOB else None, "tool_name": tool_name, "tool_input": tool_input}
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
                        "serverInfo": {"name": "hub", "version": "1.0.0"}})
        elif method == "tools/list":
            reply(mid, {"tools": [TOOL]})
        elif method == "tools/call":
            p = m.get("params") or {}
            args = p.get("arguments") or {}
            tool_input = args.get("input") or {}
            behavior, message = decide(args.get("tool_name") or "?", tool_input)
            out = {"behavior": "allow", "updatedInput": tool_input} if behavior == "allow" else {"behavior": "deny", "message": message}
            reply(mid, {"content": [{"type": "text", "text": json.dumps(out, ensure_ascii=False)}]})
        elif method == "ping":
            reply(mid, {})
        elif mid is not None:
            reply(mid, error={"code": -32601, "message": "method not found"})


if __name__ == "__main__":
    main()
