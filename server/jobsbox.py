# -*- coding: utf-8 -*-
"""sandbox-1203 plop 고치기 일의 Claude 를 macOS 샌드박스(Claude Code sandbox, Seatbelt) 안에서 돌린다.

왜: 고치기 일은 각자 사본(projects/plop-고치기사본/<번호>/plop)에서 고치는데, 지금까지는 '원본은 고치지 마라'는 글로만 막았다.
     모두 맡기기에서는 python·sed·perl 같은 명령이 원본·운영 서버·다른 폴더를 써도 카드 없이 지나갔다.
     샌드박스를 켜면 Bash 와 그 자식 프로그램은 운영체제가 막아서, 아래 자리 말고는 쓰지 못한다.

쓸 수 있는 자리 (그 밖은 운영체제가 막음. 읽기는 예전처럼 어디든, 비밀 파일 막기는 사용자 설정 그대로)
  - 이 일의 사본 <box>/plop 와 상자 <box> (Claude 를 상자에서 띄운다: 작업 폴더 '.' 는 샌드박스가 늘 열어 두므로 ~/Work 에서 띄우면
    ~/Work 전체가 열린다. 상자의 base·prev·meta.json 은 다시 막는다. 상대 경로 군것은 상자에 떨어져 원본에 합쳐지지 않는다)
  - 화면 사진 자리 drafts/플롭-<번호>, drafts/플롭-<번호>-*   · 정리대기(지우는 대신 옮기는 곳)
  - 임시 폴더($TMPDIR), 프로그램 캐시(~/.cache, ~/Library/Caches, ~/.npm)
  - 앱(아이폰) 고치기 일만: plop-ios 원본과 ~/Library/Developer (빌드 중간 파일)
인터넷은 모두 열어 둔다(대신 프록시를 거친다). 127.0.0.1 의 plop·시험 서버와 포트 열기도 된다.

샌드박스 안에서 못 도는 것(가상 아이폰 simctl, xcodebuild, Chrome 화면 찍기)은 excludedCommands 로 단독 명령일 때 밖에서 돌고,
파이프·&& 로 묶여 막히면 AI 가 dangerouslyDisableSandbox 로 다시 묻는다. 그 물음은 approve.py 가 escape_ok() 로 먼저 보고
정해 둔 프로그램(OUT_OK)과 읽기만 하는 도움 명령뿐일 때만 plop 의 보통 허락 길로 넘긴다. 나머지는 묻지 않고 거절한다.

Edit·Write 도구는 샌드박스 밖이다: 이 일에서는 plop 원본(projects/plop) 고치기를 --settings 의 deny 로 막는다.
Claude 를 ~/Work 가 아닌 곳에서 띄우므로 ~/Work/.claude/settings.json 의 허락·막기 규칙은 --settings 에 그대로 옮겨 싣는다.
(~/Work/CLAUDE.md 는 위 폴더를 거슬러 올라가며 읽혀 그대로 실린다.)

설정 data/config.json "job_sandbox": {"fix": true, "off": false, "out_ok": [...더할 프로그램], "write": [...더할 자리]}
끄기: "job_sandbox": {"off": true}  (다음 일부터 예전처럼 ~/Work 에서, 샌드박스 없이)
"""
from __future__ import annotations
import oops
import json
import os
import re
import subprocess
import shlex
import config

HOME = os.path.expanduser("~")

# 샌드박스 밖에서 다시 돌려도 되는 프로그램 (샌드박스 안에서는 시스템 서비스에 못 닿아 깨지는 것들)
OUT_OK = {"xcrun", "simctl", "xcodebuild", "xcode-select", "swift", "swiftc", "devicectl", "node", "open", "sips",
          "screencapture", "ffmpeg", "ffprobe", "plutil"}
# 같이 묶여 와도 되는 읽기·흐름 명령 (파일을 쓰지 않는 것)
HELPERS = {"cd", "head", "tail", "grep", "egrep", "fgrep", "cat", "ls", "wc", "sort", "uniq", "cut", "tr", "echo", "printf",
           "sleep", "true", "false", "test", "[", "pwd", "date", "basename", "dirname", "which", "awk", "jq", "file",
           "stat", "du", "env", "export", "timeout", "time", "nice", "column", "fold", "nl"}
APP = re.compile(r"swift|swiftui|xcode|ios|아이폰|맥\s*앱|앱\s*(화면|틀|원본|빌드|설치)|plop-ios|testflight|위젯|시뮬레이터|\.swift|"
                 r"native|네이티브|물방울|서랍|아일랜드|라이브\s*액티비티", re.I)


def conf():   # 설정 칸 읽기는 config.part 하나로
    return config.part("job_sandbox")


def on(kind="fix", c=None):
    c = conf() if c is None else c
    if c.get("off") or os.environ.get("PLOP_JOB_SANDBOX") == "0":
        return False
    return bool(c.get(kind, kind == "fix"))


def _real(p):
    try:
        return os.path.realpath(os.path.expanduser(p))
    except Exception:
        return p


def is_app(info):
    info = info or {}
    hay = " ".join(str(info.get(k) or "") for k in ("title", "raw", "cat", "need")) + " " + " ".join(info.get("uses") or [])
    return bool(APP.search(hay))


def write_roots(ws, jid, work_dir, drafts, trash, live, app=False, c=None):
    """이 일이 쓸 수 있는 자리 (실제 경로). 샌드박스 설정과 escape_ok 가 같이 본다."""
    c = conf() if c is None else c
    d = os.path.join(work_dir, drafts)
    roots = [_real(ws), os.path.join(_real(d), "플롭-%d" % int(jid)), os.path.join(_real(d), "플롭-%d-*" % int(jid)),
             _real(os.path.join(work_dir, trash)),
             os.path.join(HOME, ".cache"), os.path.join(HOME, "Library", "Caches"), os.path.join(HOME, ".npm")]
    if app:
        ios = os.path.join(os.path.dirname(_real(live)), "plop-ios")
        if os.path.isdir(ios):
            roots.append(_real(ios))
        roots.append(os.path.join(HOME, "Library", "Developer"))
    roots += [os.path.expanduser(str(x)) for x in (c.get("write") or [])]
    out = []
    for r in roots:
        if r and r not in out:
            out.append(r)
    return out


@oops.give(dict)
def _work_permissions(work_dir):
    """~/Work/.claude/settings.json 의 permissions (작업 폴더를 옮겨도 같은 규칙이 실리게)."""
    with open(os.path.join(work_dir, ".claude", "settings.json"), encoding="utf-8") as f:
        p = json.load(f).get("permissions") or {}
    return {k: list(v) for k, v in p.items() if k in ("allow", "ask", "deny") and isinstance(v, list)}


def settings(roots, live, work_dir, c=None, box=None):
    """--settings 에 합칠 dict. box(작업 폴더, 사본 상자)는 샌드박스가 늘 쓰기를 열어 두므로 기준 모습(base)·앞 사본(prev)만 다시 막는다."""
    c = conf() if c is None else c
    deny_w = [os.path.join(_real(box), n) for n in ("base", "prev", "meta.json")] if box else []
    # node·swift 를 통째로 밖에 두면 AI 가 사본에 쓴 스크립트가 샌드박스 밖에서 돌았다: plop 의 도구 스크립트와 빌드·시험만(12-17 점검 중간)
    tools = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools")
    excl = ["xcrun *", "xcodebuild *", "node %s/*" % tools, "swift build *", "swift test *", "open *", "sips *"] + [str(x) for x in (c.get("excluded") or [])]
    perms = _work_permissions(work_dir)
    lv = _real(live)
    # verify-1203 ~/Work 의 허락 Edit(_AI작업실/**)·Write(...) 가 샌드박스 쓰기 허용으로도 옮겨져 _AI작업실 전체가 열리던 것
    # (12-03 시험: 사본 밖 _AI작업실 에 touch 가 됐음). 쓰기 허락은 쓸 수 있는 자리로만 좁힌다
    perms["allow"] = [a for a in (perms.get("allow") or []) if not str(a).startswith(("Edit", "Write", "MultiEdit", "NotebookEdit"))]
    for r in roots:
        if not str(r).endswith("*"):
            for t in ("Edit", "Write"):
                rule = "%s(/%s/**)" % (t, r)
                if rule not in perms["allow"]:
                    perms["allow"].append(rule)
    perms.setdefault("deny", [])
    for rule in ("Edit(/%s/**)" % lv, "Write(/%s/**)" % lv):   # '//절대경로' 꼴. 원본은 사본을 거쳐서만 바뀐다
        if rule not in perms["deny"]:
            perms["deny"].append(rule)
    return {
        "permissions": perms,
        "sandbox": {
            "enabled": True,
            "failIfUnavailable": False,         # 샌드박스를 못 켜면(Claude Code 가 바뀌는 등) 예전처럼 샌드박스 없이 돈다: 일이 멈추지 않게
            "autoAllowBashIfSandboxed": False,  # 허락은 예전처럼 plop 의 카드 길(approve.py)로
            "allowUnsandboxedCommands": True,   # 밖에서 다시 돌리기는 approve.py 의 escape_ok 가 거른다
            "excludedCommands": excl,
            "filesystem": {
                "allowWrite": roots,
                "denyWrite": deny_w,
                # 사용자 설정의 Read(//**/*.pem) 막기가 시스템 인증서 묶음까지 막아 https 가 깨진다: 인증서 묶음만 다시 연다
                "allowRead": ["/private/etc/ssl/cert.pem", "/etc/ssl/cert.pem", "/private/etc/ssl/**"],
            },
            "network": {"allowedDomains": ["*"], "allowLocalBinding": True},
        },
    }


def note(ws, roots):
    show = [r.replace(HOME, "~") for r in roots[:5]]
    return ("\n\n[샌드박스] 이 일의 명령(Bash)은 macOS 샌드박스 안에서 돈다. 고칠 곳은 사본 %s 이다(작업 폴더는 그 위 상자다. 상자에 둔 임시 파일은 원본에 합쳐지지 않는다). 파일은 %s 안에만 쓸 수 있고 "
            "그 밖은 운영체제가 막는다(읽기는 된다). 막히면 다른 곳에 쓰려 하지 말고 사본 안에서 할 길을 찾는다. "
            "가상 아이폰(xcrun simctl)·xcodebuild·화면 찍기(node tools/appshot.mjs, Chrome)는 샌드박스 안에서 안 돌므로 "
            "파이프·&&·; 없이 단독 명령으로 실행한다(그러면 샌드박스 밖에서 돈다). 결과의 '파일:' 줄은 절대 경로로 적는다."
            % (ws.replace(HOME, "~"), ", ".join(show)))


def plan(info, ws, jid, work_dir, drafts, trash, live, c=None):
    """이 일에 샌드박스를 쓸 때 엔진에 넘길 것. → {"cwd", "roots", "settings"(dict), "note"}"""
    c = conf() if c is None else c
    app = is_app(info)
    roots = write_roots(ws, jid, work_dir, drafts, trash, live, app=app, c=c)
    box = os.path.dirname(ws)   # 작업 폴더는 사본 상자: 상대 경로로 만든 군것(로그·임시 파일)이 사본에 섞여 원본에 합쳐지지 않게
    try:   # super-1210 슈퍼권한이 켜져 있으면 막혔을 때 쓰는 길을 알린다 (쓰기 자리는 그대로: 사본 밖은 밖에서 다시 돌리기로만, 그래야 쓴 곳이 남는다)
        import superpower
        extra = superpower.job_note(jid)
    except Exception:
        extra = ""
    return {"cwd": box, "ws": ws, "roots": roots, "settings": settings(roots, live, work_dir, c, box=box), "note": note(ws, roots) + extra, "app": app}


def merge(settings_json, extra):
    """kit 의 --settings JSON(문자열 또는 None)에 extra(dict)를 합친다 (permissions 는 목록끼리 더한다)."""
    try:
        base = json.loads(settings_json) if settings_json else {}
    except Exception:
        base = {}
    for k, v in (extra or {}).items():
        if k == "permissions" and isinstance(base.get(k), dict):
            for kk, vv in v.items():
                base[k][kk] = list(base[k].get(kk) or []) + [x for x in vv if x not in (base[k].get(kk) or [])]
        else:
            base[k] = v
    return json.dumps(base, ensure_ascii=False)


# ───────────────────────── 제 샌드박스가 없는 AI (Gemini·Codex)

_CAGE = []


def can_cage():
    """이 plop 이 AI 를 가둘 수 있나 (한 번 해 보고 기억). plop 이 이미 샌드박스 안에서 돌면 겹쳐 가두지 못한다."""
    if not _CAGE:
        with oops.quiet():
            _CAGE.append(subprocess.run(["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)", "/usr/bin/true"], capture_output=True, timeout=10).returncode == 0)
    return bool(_CAGE and _CAGE[0])


def cage(roots, home):
    """직접 돌려 보는 검토를 맡은 AI 를 통째로 가둬 띄우는 앞머리.
    읽기와 인터넷은 그대로 두고, 쓰기는 검토 자리(roots)·임시 폴더·그 AI 가 제 기록을 남기는 폴더(home)만 연다.
    다른 앱을 열거나(open) 시켜서(osascript) 밖에 쓰는 길도 막는다."""
    ok = " ".join("(subpath %s)" % json.dumps(_real(r), ensure_ascii=False) for r in [*roots, home, "/tmp", "/var/folders", "/dev"])
    rule = "(version 1)(allow default)(deny file-write*)(allow file-write* %s)(deny appleevent-send)(deny lsopen)" % ok
    return ["/usr/bin/sandbox-exec", "-p", rule, "/usr/bin/env", "PLOP_CAGE=1"]   # 화면 찍기(appshot)는 PLOP_CAGE 를 보고 Chrome 이 샌드박스를 겹쳐 만들지 않게 한다


# ───────────────────────── 밖에서 다시 돌리기 거르기 (approve.py)

_SEP = re.compile(r"\|\||&&|[|;&\n]")
_REDIR = re.compile(r"(\d*>>?|&>>?)\s*(&\d+|[^\s;|&]+)")


def _inside(path, roots):
    p = _real(path)
    for r in roots:
        if r.endswith("*"):   # 'drafts/플롭-9-*' 꼴: drafts 바로 아래 이름이 그 앞부분으로 시작하는 것과 그 안
            top = _real(os.path.dirname(r)).rstrip("/") + "/"
            if p.startswith(top) and p[len(top):].split("/")[0].startswith(os.path.basename(r)[:-1]):
                return True
            continue
        rr = _real(r)
        if p == rr or p.startswith(rr.rstrip("/") + "/"):
            return True
    return False


_QUOTE = re.compile(r"'[^']*'|\"(?:[^\"\\]|\\.)*\"")


def escape_ok(command, roots, cwd=None, c=None):
    """dangerouslyDisableSandbox 로 다시 돌리려는 명령을 밖에서 돌려도 되나. → (괜찮나, 까닭)
    정해 둔 프로그램(OUT_OK)이 하나 이상 있고, 나머지는 읽기·흐름 명령뿐이고, 쓰기(>)는 쓸 수 있는 자리나 /dev/null 로만."""
    c = conf() if c is None else c
    ok_progs = OUT_OK | {str(x) for x in (c.get("out_ok") or [])}
    cmd = str(command or "")
    quoted = []

    def _mask(m):   # 따옴표 안의 | ; > 는 명령 구분이 아니다: 자리표로 바꿔 두고 본다
        quoted.append(m.group(0))
        return " QQ%dQQ " % (len(quoted) - 1) if m.start() and cmd[m.start() - 1] in " =" else "QQ%dQQ" % (len(quoted) - 1)

    raw = cmd
    cmd = _QUOTE.sub(_mask, cmd)
    unq = lambda t: re.sub(r"QQ(\d+)QQ", lambda m: quoted[int(m.group(1))][1:-1], t)
    if "`" in cmd or "$(" in cmd or "<(" in cmd or ">(" in cmd:
        return False, "명령 안의 명령($(…), `…`)은 샌드박스 밖에서 돌리지 않아요"
    if re.search(r"\b(rm|rmdir|mv|cp|ln|chmod|chown|dd|tee|sed\s+-i|perl\s+-i|python3?|ruby|bash|sh|zsh|osascript|curl|wget|git|launchctl|kill|pkill|sudo)\b", cmd):
        bad = re.search(r"\b(rm|rmdir|mv|cp|ln|chmod|chown|dd|tee|sed\s+-i|perl\s+-i|python3?|ruby|bash|sh|zsh|osascript|curl|wget|git|launchctl|kill|pkill|sudo)\b", cmd).group(1)
        return False, "%s 는 샌드박스 안에서 돌려요" % bad
    for m in _REDIR.finditer(cmd):   # 쓰기 돌리기(>) 는 먼저 본다: /dev/null, 2>&1, 쓸 수 있는 자리만
        target = unq(m.group(2)).strip("'\"")
        if target.startswith("&") or target == "/dev/null":
            continue
        target = os.path.expanduser(os.path.expandvars(target))
        if "$" in target:
            return False, "%s 에 쓰는 것은 샌드박스 밖에서 하지 않아요" % unq(m.group(2))
        if cwd and not os.path.isabs(target):
            target = os.path.join(cwd, target)
        if not _inside(target, roots):
            return False, "%s 에 쓰는 것은 샌드박스 밖에서 하지 않아요" % unq(m.group(2))
    cmd = _REDIR.sub(" ", cmd)
    hit = False
    for seg in _SEP.split(cmd):
        seg = seg.strip()
        if not seg:
            continue
        words = [unq(w) for w in seg.split()]
        envs = []
        while words and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", words[0]):
            envs.append(words[0])
            words = words[1:]
        while words and words[0] in ("timeout", "time", "nice", "env") and len(words) > 1:
            words = words[1:]
            while words and (re.match(r"^-|^\d+[smh]?$", words[0]) or re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", words[0])):
                if "=" in words[0] and not words[0].startswith("-"):
                    envs.append(words[0])
                words = words[1:]
        # 환경 변수로 다른 코드를 끼워 넣는 길(NODE_OPTIONS·PATH·DYLD_ 등, 보안 검토).
        # 명령 앞에 붙인 것은 말·색 같은 몇 가지만, 홀로 쓴 셸 변수(S=ABC;)는 실행에 닿는 이름만 막는다
        if words and any(not re.match(r"^(LANG|LC_[A-Z]+|TZ|NO_COLOR|FORCE_COLOR|CI|TERM)=", e) for e in envs):
            return False, "실행 방식을 바꿀 수 있는 환경 변수가 붙은 명령은 샌드박스 안에서 돌려요"
        if not words and any(re.match(r"^(PATH|NODE_\w*|DYLD_\w*|LD_\w*|BASH_ENV|ENV|PYTHON\w*|SWIFT\w*|IFS)=", e) for e in envs):
            return False, "실행 방식을 바꿀 수 있는 셸 변수는 샌드박스 밖에서 바꾸지 않아요"
        if not words:
            continue
        prog = os.path.basename(words[0])
        if prog in ok_progs and "/" in words[0] and not os.path.realpath(words[0]).startswith(("/usr/bin/", "/Applications/Xcode")):
            return False, "%s 는 시스템에 깔린 것만 샌드박스 밖에서 돌려요" % prog   # 사본에 둔 같은 이름 파일이 아니게
        if prog in ok_progs:
            if prog == "node" and any(w in ("-e", "--eval", "-p", "--print", "-i", "--interactive") for w in words[1:]):
                return False, "node -e 는 샌드박스 안에서 돌려요(스크립트 파일로 실행하면 밖에서 돌 수 있어요)"
            # AI 가 사본에 쓴 node·swift 스크립트가 밖에서 돌면 원본을 쓸 수 있다: plop 도구와 빌드·시험만(12-17 점검 중간)
            if prog == "node" and words[1:] == ["--version"]:
                hit = True
                continue
            if prog == "node":
                # 스크립트가 바로 뒤에 와야 한다: --require·--import·--loader 같은 앞 인자로 다른 코드를 끼우던 길(보안 검토)
                script = words[1] if len(words) > 1 and not words[1].startswith("-") else ""
                tools = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools")
                if not script or not _inside(os.path.realpath(os.path.join(cwd or "", os.path.expanduser(script))), [tools]):
                    return False, "node 는 plop 도구 스크립트(tools/)만 샌드박스 밖에서 돌려요"
            if prog == "swift" and (len(words) < 2 or words[1] not in ("build", "test", "--version")):
                return False, "swift 는 build·test 만 샌드박스 밖에서 돌려요"
            hit = True
            continue
        if prog in HELPERS:
            if prog == "awk" and ("system" in raw or "print >" in raw or ">" in unq(seg)):
                return False, "%s 는 샌드박스 안에서 돌려요" % prog
            # sort -o <파일>, uniq <입력> <출력> 은 > 없이 파일을 쓴다
            if prog == "sort" and any(w == "-o" or w.startswith(("-o", "--output")) for w in words[1:]):
                return False, "sort -o 는 샌드박스 안에서 돌려요"
            if prog == "uniq" and len([w for w in words[1:] if not w.startswith("-")]) > 1:
                return False, "출력 파일을 주는 uniq 는 샌드박스 안에서 돌려요"
            continue
        return False, "%s 는 샌드박스 안에서 돌려요" % prog
    if not hit:
        return False, "샌드박스 밖에서 돌릴 까닭이 있는 프로그램(xcrun·xcodebuild·node 등)이 없어요"
    return True, ""


def refuse_text(why, roots):
    return ("샌드박스 밖에서 다시 돌리는 것은 거절했어요(%s). 이 일은 사본 안에서만 고친다: %s. "
            "가상 아이폰·xcodebuild·화면 찍기는 파이프나 && 없이 단독 명령으로 실행하면 된다. "
            "다른 길이 없으면 못 한 것을 결과에 적고 이어 간다(사용자가 설정에서 슈퍼권한 모드를 켜면 통과된다고 함께 적는다)."
            % (why, ", ".join(r.replace(HOME, "~") for r in roots[:4])))
