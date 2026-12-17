#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""내 기능의 tool.before 규칙 (extend-1211, 872). extend_hook.py <일 번호> <data 폴더>

data/extend/tool_rules.json 의 규칙: {"tool": 도구 이름 정규식, "match": 명령·경로 정규식, "do": "deny"|"ask", "why"}.
막기(deny)와 묻기(ask)만 낸다. 허용(allow)은 내지 않으므로 plop 지킴(guard_hook)·운영 서버 지킴을 풀 수 없다.
무엇이 틀려도 막지 않고 지나간다(일을 멈추게 하지 않는다).
"""
import json, os, re, sys


def main():
    data = sys.argv[2]
    d = json.load(sys.stdin)
    tool = str(d.get("tool_name") or "")
    ti = d.get("tool_input") or {}
    hay = str(ti.get("command") or ti.get("file_path") or ti.get("notebook_path") or ti.get("url") or json.dumps(ti, ensure_ascii=False))[:20000]
    with open(os.path.join(data, "extend", "tool_rules.json"), encoding="utf-8") as f:
        rules = json.load(f).get("rules") or []
    for r in rules:
        if r.get("do") not in ("deny", "ask"):
            continue
        if not re.fullmatch(str(r.get("tool") or "Bash"), tool):
            continue
        if r.get("match") and not re.search(str(r["match"]), hay):
            continue
        why = "%s (내 기능 '%s' 규칙)" % (str(r.get("why") or "막아 둔 일이에요")[:200], str(r.get("by") or "")[:40])
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": r["do"],
                                                 "permissionDecisionReason": why}}, ensure_ascii=False))
        return


if __name__ == "__main__":
    try:
        main()
    except Exception:
        pass
    sys.exit(0)
