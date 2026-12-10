# -*- coding: utf-8 -*-
"""plop 처음 설정 만들기 (install.command 가 부름, vault-1210).

python3 first_config.py --data <자료 폴더> --work <작업 폴더> --label <launchd 이름> [--name <이름>]

- 이미 config.json 이 있으면 손대지 않는다(다시 설치해도 설정이 그대로).
- 이 Mac 에 깔린 AI 도구(claude, gemini, codex)를 찾아 역할을 정한다. 하나도 없으면 비워 두고 안내만 한다.
- 키·토큰은 여기에 적지 않는다. 키는 키 보관소 화면에서 맡긴다.
- 끝에 JSON 한 줄을 찍는다: {"made": bool, "engines": [...], "path": "..."}
"""
import argparse
import json
import os
import shutil
import subprocess
import sys

SEARCH = ["~/.local/bin", "~/.claude/local", "/opt/homebrew/bin", "/usr/local/bin", "~/.npm-global/bin", "~/.bun/bin", "~/.volta/bin"]


def find(cmd, path):
    hit = shutil.which(cmd, path=path)
    return os.path.realpath(hit) if hit else ""


def tool_path():
    """AI 도구가 보이는 PATH. nvm 처럼 버전마다 자리가 다른 것은 가장 새 것 하나."""
    dirs = [os.path.expanduser(d) for d in SEARCH]
    nvm = os.path.expanduser("~/.nvm/versions/node")
    if os.path.isdir(nvm):
        vers = sorted(os.listdir(nvm), key=lambda v: [int(x) if x.isdigit() else 0 for x in v.lstrip("v").split(".")])
        if vers:
            dirs.append(os.path.join(nvm, vers[-1], "bin"))
    dirs += ["/usr/bin", "/bin", "/usr/sbin", "/sbin"]
    out = []
    for d in dirs:
        if os.path.isdir(d) and d not in out:
            out.append(d)
    return ":".join(out)


def owner_name():
    try:
        n = subprocess.run(["/usr/bin/id", "-F"], capture_output=True, text=True, timeout=5).stdout.strip()
    except Exception:
        n = ""
    return n or "사용자"


def roles_for(found):
    """있는 도구만으로 역할을 짠다. claude 가 있으면 나누기·대화는 sonnet, 일은 기본 모델."""
    plan, talk, work = [], [], []
    if "claude" in found:
        plan.append("claude:sonnet")
        talk.append("claude:sonnet")
        work.append("claude")
    if "gemini" in found:
        plan.append("gemini")
        talk.append("gemini")
        work.append("gemini")
    if "codex" in found:
        work.append("codex")
        if not plan:
            plan.append("codex")
            talk.append("codex")
    return {"plan": plan, "talk": talk, "work": work}


try:   # detect-1210 찾기·역할 짜기는 plop 의 detect.py 하나로 (Claude 앱 안 Claude Code, ChatGPT 앱 안 Codex 도 찾음)
    sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")))
    import detect as _detect

    def tool_path():
        return _detect.tool_path()

    def find(cmd, path):
        hit = _detect.find_bin([{"gemini": "agy"}.get(cmd, cmd)])   # plop 의 gemini 엔진은 Antigravity(agy)
        return os.path.realpath(hit) if hit else ""

    roles_for = _detect.roles_for
except ImportError:
    pass


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--label", default="app.plop.server")
    ap.add_argument("--name", default="")
    a = ap.parse_args()

    data = os.path.abspath(os.path.expanduser(a.data))
    work = os.path.abspath(os.path.expanduser(a.work))
    os.makedirs(data, exist_ok=True)
    os.makedirs(os.path.join(work, "작업실"), exist_ok=True)
    path = os.path.join(data, "config.json")
    pth = tool_path()
    found = [c for c in ("claude", "gemini", "codex") if find(c, pth)]
    if os.path.exists(path):
        print(json.dumps({"made": False, "engines": found, "path": path, "tool_path": pth}, ensure_ascii=False))
        return
    roles = roles_for(found)
    cfg = {
        "owner": {"name": a.name or owner_name(), "about": ""},
        "work_dir": work,
        "workshop": "작업실",
        "trash": "정리대기",
        "default_cat": "작업실",
        "blocked_dirs": [],
        "launchd_label": a.label,
        "self_restart": False,        # plop 이 제 코드를 고쳐 스스로 다시 켜는 일은 처음엔 끔
        "feedback_mode": "note",      # plop 자체에 대한 의견은 적어만 둠(고치기 일로 올리지 않음)
        "parallel": 3,
        "protect_self": True,         # 일 AI 가 plop 자신의 코드(설치 폴더)를 고치지 못하게
        "permissions": {},
    }
    if any(roles.values()):
        cfg["roles"] = {k: v for k, v in roles.items() if v}
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(cfg, f, ensure_ascii=False, indent=2)
        f.write("\n")
    os.replace(tmp, path)
    print(json.dumps({"made": True, "engines": found, "path": path, "tool_path": pth}, ensure_ascii=False))


if __name__ == "__main__":
    sys.exit(main())
