#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭 밖에서 도는 AI 세션(Claude Code, Codex)의 권한 요청을 플롭의 확인 카드로 넘긴다. 표준 라이브러리만 쓴다.

1) 훅으로:  ai_hook.py --app claude      (그 AI 가 허락을 물으려는 순간 부른다. 물음은 표준 입력의 JSON)
   플롭에 카드를 올리고 답을 기다렸다가, 사람이 누른 대로 허용/거절을 돌려준다.
   플롭이 꺼져 있거나, 답이 없거나, 플롭에서 정할 수 없는 물음이면 아무 말 없이 끝낸다 → 그 AI 가 원래대로 Mac 화면에서 묻는다.
   이 프로그램이 스스로 허용하는 일은 없다. 허용은 사람이 카드에서 눌렀을 때, 또는 모두 맡기기를 켰을 때 플롭의 답으로만 나간다.

2) 켜고 끄기:  ai_hook.py install claude|codex   /   uninstall claude|codex   /   status claude|codex
   그 AI 의 설정 파일(~/.claude/settings.json, ~/.codex/hooks.json)에 위 훅을 한 줄 넣거나 뺀다. 고치기 전 파일은 옆에 사본으로 남긴다.
   status 는 켜져 있으면 끝난 코드 0, 꺼져 있으면 1.

환경 변수: HUB_URL (기본 http://127.0.0.1:8787)
"""
import json, os, sys, time, urllib.request, urllib.error

HUB = os.environ.get("HUB_URL", "http://127.0.0.1:8787").rstrip("/")
ME = os.path.abspath(__file__)
MARK = "ai_hook.py"
POLL = 25
HOOK_TIMEOUT = 3600   # 설정 파일에 적는 훅 제한 시간(초). 카드를 띄워 두는 시간(최대 55분)보다 길다.
FILES = {"claude": "~/.claude/settings.json", "codex": "~/.codex/hooks.json"}
NAMES = {"claude": "Claude Code", "codex": "Codex"}


def call(path, body=None, timeout=10):
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(HUB + path, data=data, method="POST" if data is not None else "GET",
                                 headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read().decode("utf-8"))


def answer(behavior, message=None):
    d = {"behavior": behavior}
    if message:
        d["message"] = message
    sys.stdout.write(json.dumps({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": d}}, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def hook(app):
    """아무것도 찍지 않고 0 으로 끝나면 '정하지 않음': 그 AI 가 원래의 물음 창을 띄운다."""
    try:
        m = json.loads(sys.stdin.read() or "{}")
    except ValueError:
        return 0
    if not isinstance(m, dict) or m.get("hook_event_name") != "PermissionRequest" or not m.get("tool_name"):
        return 0
    if os.environ.get("PLOP_INSIDE"):   # 플롭이 맡긴 일: 플롭이 제 길(approve.py)로 이미 묻는다
        return 0
    ti = m.get("tool_input") if isinstance(m.get("tool_input"), dict) else {}
    try:
        made = call("/internal/asks", {"tool_name": str(m["tool_name"]), "tool_input": ti,
                                       "outside": {"app": app, "cwd": str(m.get("cwd") or os.getcwd()),
                                                   "session": str(m.get("session_id") or "")[:60], "mode": str(m.get("permission_mode") or "")}}, timeout=8)
        if made.get("status") == "allowed":   # 모두 맡기기: 플롭이 바로 허용
            answer("allow")
            return 0
        if made.get("status") == "denied":   # 모두 맡기기의 안전선: 묻지 않고 거절
            answer("deny", str(made.get("message") or "plop 의 안전선에 걸려 하지 않았어요."))
            return 0
        if made.get("status") != "pending" or not isinstance(made.get("id"), int):
            return 0   # 플롭에서 정할 수 없는 물음(끄기, 플롭 자신), 또는 옛 플롭
        aid = made["id"]
        end = time.time() + min(55, float(made.get("wait_min") or 30)) * 60 + 30
        miss = 0
        while time.time() < end:
            try:
                a = call("/internal/asks/%d?wait=%d" % (aid, POLL), timeout=POLL + 15)
                miss = 0
            except (urllib.error.URLError, OSError, ValueError):
                miss += 1
                if miss >= 3:
                    return 0   # 플롭이 꺼짐: 원래 물음 창으로
                time.sleep(3)
                continue
            st = a.get("status")
            if st == "allowed":
                answer("allow")
                return 0
            if st == "denied":
                note = (" 사용자의 말: " + a["note"]) if a.get("note") else ""
                answer("deny", "사용자가 plop 에서 거절했습니다. 이 동작은 하지 말고 다른 방법을 찾거나 사용자에게 물어보세요." + note)
                return 0
            if st != "pending":
                return 0   # 답 없이 시간이 지남: 원래 물음 창으로
        return 0
    except Exception:
        return 0


# ------------------------------------------------------------ 켜고 끄기
def _path(app):
    return os.path.expanduser(FILES[app])


def _load(path):
    if not os.path.exists(path):
        return {}
    with open(path, encoding="utf-8") as f:
        d = json.load(f)
    if not isinstance(d, dict):
        raise ValueError("설정 파일의 모양이 달라요.")
    return d


def _mine(entry):
    return isinstance(entry, dict) and any(isinstance(h, dict) and MARK in str(h.get("command") or "") for h in entry.get("hooks") or [])


def _entries(d):
    hooks = d.get("hooks") if isinstance(d.get("hooks"), dict) else {}
    lst = hooks.get("PermissionRequest")
    return lst if isinstance(lst, list) else []


def is_on(app):
    try:
        return any(_mine(e) for e in _entries(_load(_path(app))))
    except (OSError, ValueError):
        return False


def _save(path, d):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if os.path.exists(path):
        bak = "%s.bak-plop-%s" % (path, time.strftime("%Y%m%d-%H%M%S"))
        with open(path, "rb") as src, open(bak, "wb") as dst:
            dst.write(src.read())
    tmp = path + ".plop-tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, indent=2)
        f.write("\n")
    os.replace(tmp, path)


def install(app):
    path = _path(app)
    d = _load(path)
    if any(_mine(e) for e in _entries(d)):
        print("%s 의 권한 요청은 이미 plop 으로 오고 있어요." % NAMES[app])
        return 0
    hooks = d.get("hooks")
    if not isinstance(hooks, dict):
        hooks = d["hooks"] = {}
    lst = hooks.get("PermissionRequest")
    if not isinstance(lst, list):
        lst = hooks["PermissionRequest"] = []
    py = "/usr/bin/python3" if os.path.exists("/usr/bin/python3") else (sys.executable or "python3")
    lst.append({"matcher": "*", "hooks": [{"type": "command", "command": '%s "%s" --app %s' % (py, ME, app), "timeout": HOOK_TIMEOUT}]})
    _save(path, d)
    print("%s 의 권한 요청이 이제 plop 의 확인 카드로 와요. 새로 여는 세션부터예요." % NAMES[app])
    if app == "codex":
        print("Codex 는 새 훅을 처음 한 번 직접 믿는다고 해 줘야 돌아요: codex 를 열고 /hooks 에서 확인해 주세요.")
    return 0


def uninstall(app):
    path = _path(app)
    d = _load(path)
    lst = _entries(d)
    if not any(_mine(e) for e in lst):
        print("%s 의 권한 요청은 plop 으로 오고 있지 않아요." % NAMES[app])
        return 0
    keep = [e for e in lst if not _mine(e)]
    if keep:
        d["hooks"]["PermissionRequest"] = keep
    else:
        d["hooks"].pop("PermissionRequest", None)
        if not d["hooks"]:
            d.pop("hooks", None)
    _save(path, d)
    print("%s 의 권한 요청을 다시 Mac 화면에서만 물어요. 새로 여는 세션부터예요." % NAMES[app])
    return 0


def main(argv):
    if len(argv) >= 2 and argv[0] in ("install", "uninstall", "status") and argv[1] in FILES:
        if argv[0] == "status":
            on = is_on(argv[1])
            print("켜짐" if on else "꺼짐")
            return 0 if on else 1
        try:
            return install(argv[1]) if argv[0] == "install" else uninstall(argv[1])
        except (OSError, ValueError) as e:
            print("설정 파일을 고치지 못했어요: %s" % e)
            return 2
    app = argv[argv.index("--app") + 1] if "--app" in argv and argv.index("--app") + 1 < len(argv) else "claude"
    return hook(app if app in FILES else "claude")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
