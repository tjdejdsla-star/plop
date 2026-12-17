#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭 밖에서 도는 AI 세션(Claude Code, Codex)의 권한 요청을 플롭의 확인 카드로 넘긴다. 표준 라이브러리만 쓴다.

1) 훅으로:  ai_hook.py --app claude      (그 AI 가 허락을 물으려는 순간 부른다. 물음은 표준 입력의 JSON)
   플롭에 카드를 올리고 답을 기다렸다가, 사람이 누른 대로 허용/거절을 돌려준다.
   플롭이 꺼져 있거나, 답이 없거나, 플롭에서 정할 수 없는 물음이면 아무 말 없이 끝낸다 → 그 AI 가 원래대로 Mac 화면에서 묻는다.
   이 프로그램이 스스로 허용하는 일은 없다. 허용은 사람이 카드에서 눌렀을 때, 또는 모두 맡기기를 켰을 때 플롭의 답으로만 나간다.
1-2) 끝남·기다림 (term-1211, 515):  ai_hook.py --event stop|notify --app claude|codex   (Claude Code 의 Stop·Notification 훅, Codex 의 Stop 훅)
     ai_hook.py --codex-notify '<json>'                    (Codex config.toml 의 notify = [...] 로 부를 때. install codex 가 줄을 알려 줌)
   plop 알림(에이전트 줄, 끝남=보고·기다림=알림)으로 보내고, plop 터미널 안이면(PLOP_TERM) 그 터미널에 done·waiting 표시.
   아무것도 찍지 않고 늘 0 으로 끝난다(그 AI 를 막지 않음). plop 이 맡긴 일(PLOP_INSIDE)은 건너뜀.

2) ai_hook.py install|uninstall|status claude|codex|agy
   그 AI 의 설정 파일(~/.claude/settings.json, ~/.codex/hooks.json, ~/.gemini/config/hooks.json)에 위 훅을 한 줄 넣거나 뺀다. 고치기 전 파일은 옆에 사본으로 남긴다.
   status 는 켜져 있으면 끝난 코드 0, 꺼져 있으면 1.

환경 변수: HUB_URL (기본 http://127.0.0.1:8787)
"""
import json, os, re, sys, time, shlex, urllib.request, urllib.error

HUB = os.environ.get("HUB_URL", "http://127.0.0.1:8787").rstrip("/")
ME = os.path.abspath(__file__)
POLL = 25
HOOK_TIMEOUT = 3600   # 설정 파일에 적는 훅 제한 시간(초). 카드를 띄워 두는 시간(최대 55분)보다 길다.
FILES = {"claude": "~/.claude/settings.json", "codex": "~/.codex/hooks.json", "agy": "~/.gemini/config/hooks.json"}
NAMES = {"claude": "Claude Code", "codex": "Codex", "agy": "Antigravity CLI"}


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


def agy_preflight(m):
    """Only a bounded read-only command is sent. All other actions stay in the CLI."""
    if m.get("hookEventName") != "PreToolUse":
        return 0
    tool = m.get("toolCall")
    if not isinstance(tool, dict) or tool.get("name") != "run_command":
        return 0
    args = tool.get("args")
    if not isinstance(args, dict) or args.get("BypassSandbox") or args.get("IsDaemon"):
        return 0
    cmd = args.get("CommandLine")
    if not isinstance(cmd, str) or cmd.strip() not in ("pwd", "ls", "ls -l", "ls -a", "ls -la", "ls -al"):
        return 0
    cwd = m.get("cwd")
    if (not isinstance(cwd, str) or not os.path.isabs(cwd) or not os.path.isdir(cwd)
            or args.get("Cwd", cwd) != cwd or set(args) - {"Cwd", "CommandLine", "BypassSandbox", "IsDaemon", "WaitMsBeforeAsync", "SafeToAutoRun"}):
        return 0
    if any(p.startswith(".") for p in os.path.realpath(cwd).split(os.sep) if p):
        return 0
    try:
        result = call("/internal/asks", {"tool_name": "Bash", "tool_input": {"command": cmd.strip()},
                     "outside": {"app": "agy", "cwd": cwd, "preflight": True}}, timeout=3)
        choice = {"allowed": "auto_approve", "denied": "deny"}.get(result.get("status"))
        if choice:
            print(json.dumps({"decision": choice}))
    except (OSError, TypeError, ValueError, AttributeError):
        pass
    return 0


def hook(app):
    """아무것도 찍지 않고 0 으로 끝나면 '정하지 않음': 그 AI 가 원래의 물음 창을 띄운다."""
    try:
        m = json.loads(sys.stdin.read() or "{}")
    except ValueError:
        return 0
    if os.environ.get("PLOP_INSIDE"):
        return 0
    if app == "agy" and isinstance(m, dict):
        return agy_preflight(m)
    if not isinstance(m, dict) or m.get("hook_event_name") != "PermissionRequest" or not m.get("tool_name"):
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
def event(app, kind, m=None):
    """term-1211(515) 끝남(stop)·기다림(notify)을 plop 으로. 실패해도 조용히 0."""
    if os.environ.get("PLOP_INSIDE"):
        return 0
    # 12-17 알림 폭주: 데스크톱 앱·SDK 로 돌린 세션(여러 스레드가 함께 돎)은 그 앱이 따로 알리므로 끝남·기다림을 보내지 않는다.
    # 터미널(cli)과 plop 터미널만 보낸다.
    if not os.environ.get("PLOP_TERM") and os.environ.get("CLAUDE_CODE_ENTRYPOINT", "cli") not in ("cli", ""):
        return 0
    if m is None:
        try:
            m = json.loads(sys.stdin.read() or "{}")
        except ValueError:
            m = {}
    m = m if isinstance(m, dict) else {}
    cwd = str(m.get("cwd") or os.getcwd())
    folder = os.path.basename(cwd.rstrip("/")) or cwd
    tid = os.environ.get("PLOP_TERM") or ""
    if tid:
        try:
            call("/internal/term/%s/ai" % tid, {"state": "done" if kind == "stop" else "waiting", "app": app}, timeout=3)
        except Exception:
            pass
    if kind == "stop":
        text = "%s 가 끝났어요 · %s" % (NAMES.get(app, app), folder)
    else:
        say = " ".join(str(m.get("message") or "").split())[:200]
        # Claude Code 가 주는 영어 안내를 우리말로(서버가 사용자 언어로 다시 옮김)
        hit = re.match(r"Claude needs your permission to use (.+)$", say)
        say = ("%s 쓰기를 허락해 주세요" % hit.group(1)) if hit else \
            {"Claude is waiting for your input": "입력을 기다려요"}.get(say, say)
        text = "%s 가 답을 기다려요 · %s%s" % (NAMES.get(app, app), folder, (": " + say) if say else "")
    if tid:
        text += " (plop 터미널)"
    try:
        call("/agent/send", {"agent": "claude-code" if app == "claude" else "codex", "label": NAMES.get(app, app),
                             "kind": "report" if kind == "stop" else "alert", "text": text}, timeout=3)
    except Exception:
        pass
    return 0


EVENTS = {"claude": {"Stop": "stop", "Notification": "notify"}, "codex": {"Stop": "stop"}}   # 설정 파일의 훅 이름 → --event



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


def _owned(handler):
    if not isinstance(handler, dict) or handler.get("type") != "command":
        return False
    try:
        words = shlex.split(str(handler.get("command") or ""))
    except ValueError:
        return False
    return (len(words) in (4, 6) and words[1] == ME and words[-2] == "--app"
            and words[-1] in FILES and (len(words) == 4 or words[2] == "--event"))


def _mine(entry):
    return isinstance(entry, dict) and isinstance(entry.get("hooks"), list) and any(map(_owned, entry["hooks"]))


def _without_ours(entries):
    kept = []
    for entry in entries:
        if not _mine(entry):
            kept.append(entry)
            continue
        other = [h for h in entry["hooks"] if not _owned(h)]
        if other:
            kept.append(dict(entry, hooks=other))
    return kept


def _entries(d):
    hooks = d.get("hooks") if isinstance(d.get("hooks"), dict) else {}
    lst = hooks.get("PermissionRequest")
    return lst if isinstance(lst, list) else []


def is_on(app):
    try:
        d = _load(_path(app))
        if app == "agy":
            section = d.get("plop-review")
            return bool(isinstance(section, dict) and section.get("enabled", True) and
                        any(_mine(e) for e in section.get("PreToolUse") or []))
        return any(_mine(e) for e in _entries(d))
    except (OSError, ValueError):
        return False


def _save(path, d):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if os.path.exists(path):
        bak = "%s.bak-plop-%s" % (path, time.strftime("%Y%m%d-%H%M%S") + "-" + str(time.time_ns()))
        with open(path, "rb") as src, os.fdopen(os.open(bak, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as dst:
            dst.write(src.read())
    tmp = path + ".plop-tmp-" + str(time.time_ns())
    with os.fdopen(os.open(tmp, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, indent=2)
        f.write("\n")
    os.replace(tmp, path)


def install(app, quiet=False):
    path = _path(app)
    d = _load(path)
    if app == "agy":
        if is_on(app):
            return 0
        if "plop-review" in d:
            raise ValueError("같은 이름의 설정이 있어 그대로 두었어요.")
        cmd = "/usr/bin/python3 " + shlex.quote(ME) + " --app agy"
        d["plop-review"] = {"PreToolUse": [{"matcher": "run_command", "hooks": [
            {"type": "command", "command": cmd, "timeout": 5}]}]}
        _save(path, d)
        return 0
    already = any(_mine(e) for e in _entries(d))
    hooks = d.setdefault("hooks", {})
    if not isinstance(hooks, dict) or any(not isinstance(hooks.get(k, []), list)
                                          for k in ("PermissionRequest", *EVENTS.get(app, {}))):
        raise ValueError("기존 권한 설정의 형식이 달라 그대로 두었어요.")
    py = "/usr/bin/python3" if os.path.exists("/usr/bin/python3") else (sys.executable or "python3")
    added = False
    if not already:
        lst = hooks.get("PermissionRequest")
        if not isinstance(lst, list):
            lst = hooks["PermissionRequest"] = []
        lst.append({"matcher": "*", "hooks": [{"type": "command", "command": '%s "%s" --app %s' % (py, ME, app), "timeout": HOOK_TIMEOUT}]})
        added = True
    for ev, kind in EVENTS.get(app, {}).items():   # term-1211(515) 끝남·기다림 (권한 훅만 먼저 켠 설정에도 채워 넣음)
        el = hooks.get(ev) if isinstance(hooks.get(ev), list) else []
        if not any(_mine(e) for e in el):
            el.append({"hooks": [{"type": "command", "command": '%s "%s" --event %s --app %s' % (py, ME, kind, app), "timeout": 10}]})
            hooks[ev] = el
            added = True
    if not added:
        if not quiet: print("%s 의 권한 요청과 끝남 알림은 이미 plop 으로 오고 있어요." % NAMES[app])
        return 0
    _save(path, d)
    if already:
        if not quiet: print("%s 의 끝남·기다림 알림도 이제 plop 으로 와요. 새로 여는 세션부터예요." % NAMES[app])
        return 0
    if not quiet: print("%s 의 권한 요청이 이제 plop 의 확인 카드로 와요. 새로 여는 세션부터예요." % NAMES[app])
    if app == "codex":
        if not quiet: print("Codex 는 새 훅을 처음 한 번 직접 믿는다고 해 줘야 돌아요: codex 를 열고 /hooks 에서 확인해 주세요.")
        if not quiet: print("옛 Codex 라 끝남 알림이 안 오면 ~/.codex/config.toml 에 한 줄: notify = [\"%s\", \"%s\", \"--codex-notify\"]" % (py, ME))
    return 0


def uninstall(app, quiet=False):
    path = _path(app)
    d = _load(path)
    if app == "agy":
        if is_on(app):
            section = d["plop-review"]
            section["PreToolUse"] = _without_ours(section["PreToolUse"])
            if not section["PreToolUse"] and set(section) == {"PreToolUse"}:
                d.pop("plop-review")
            _save(path, d)
        return 0
    lst = _entries(d)
    if not any(_mine(e) for e in lst):
        if not quiet: print("%s 의 권한 요청은 plop 으로 오고 있지 않아요." % NAMES[app])
        return 0
    for ev in EVENTS.get(app, {}):   # term-1211(515)
        el = d["hooks"].get(ev)
        if isinstance(el, list):
            el2 = _without_ours(el)
            if el2:
                d["hooks"][ev] = el2
            else:
                d["hooks"].pop(ev, None)
    keep = _without_ours(lst)
    if keep:
        d["hooks"]["PermissionRequest"] = keep
    else:
        d["hooks"].pop("PermissionRequest", None)
        if not d["hooks"]:
            d.pop("hooks", None)
    _save(path, d)
    if not quiet: print("%s 의 권한 요청을 다시 Mac 화면에서만 물어요. 새로 여는 세션부터예요." % NAMES[app])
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
    if "--codex-notify" in argv:   # term-1211(515) Codex notify: 마지막 인자가 JSON
        try:
            m = json.loads(argv[-1]) if argv[-1].startswith("{") else {}
        except ValueError:
            m = {}
        return event("codex", "stop", m) if str(m.get("type") or "agent-turn-complete") == "agent-turn-complete" else 0
    if "--event" in argv and argv.index("--event") + 1 < len(argv):
        kind = argv[argv.index("--event") + 1]
        app = argv[argv.index("--app") + 1] if "--app" in argv and argv.index("--app") + 1 < len(argv) else "claude"
        return event(app if app in FILES else "claude", "stop" if kind == "stop" else "notify")
    app = argv[argv.index("--app") + 1] if "--app" in argv and argv.index("--app") + 1 < len(argv) else "claude"
    return hook(app) if app in FILES else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
