"""sendgate-1217 Super 일이 Mac 의 메일·메신저 앱을 시켜 남에게 보내는 명령을 알아본다. 보이면 server._tool_ask 가 Super 여도 카드로 묻는다.

명령 글자만이 아니라 그 명령이 돌리는 스크립트 파일 속까지 본다. 속을 볼 수 없는 것(단축어, 묶인 스크립트, 아직 없는 파일)은 보내는 것으로 친다.
shortcut: 일부러 글자를 쪼개 숨긴 스크립트나 묶은 프로그램 속까지는 못 본다. 완전히 막으려면 macOS 자동화 권한에서 Mail 을 꺼 두어야 한다.
"""
import os
import re
import shlex
import subprocess

_NAMES = r"(?:Mail|Messages|Microsoft Outlook|Outlook|Spark|KakaoTalk|Telegram|Slack|Discord|WhatsApp|LINE|Signal|메일|메시지|카카오톡|텔레그램)"
# 앱을 가리키는 꼴만(글 속의 '메시지' 는 아님): app "Mail" · Application('Mail') · --app Mail · open -a Mail · 따옴표로 꼭 싸인 이름 · 이름표
APPS = re.compile(r"(?:\bapp(?:lication)?s?\b|\bprocess\b|\bopen\s+-\w*a|\bactivate\b)[\s\\\"'(=:]{1,12}(?:/System)?(?:/Applications/)?" + _NAMES + r"(?:\.app)?(?![A-Za-z가-힣])"
                  r"|\\?[\"']" + _NAMES + r"(?:\.app)?\\?[\"']|com\.apple\.(?:mail|MobileSMS|iChat)\b|com\.kakao", re.I)
BUNDLES = re.compile(r"com\.apple\.(?:mail|MobileSMS)|outlook|readdle\.smartemail|kakao|telegram|slack|discord|whatsapp|line\b|signal", re.I)
DRIVE = re.compile(r"\bosascript\b|\bosacompile\b|\bagent-desktop\b|\bcliclick\b|NSAppleScript|NSUserAppleScriptTask|ScriptingBridge|SBApplication|OSAScript|"
                   r"\bappscript\b|AXUIElement|CGEvent|pyautogui", re.I)
BLIND = re.compile(r"\bshortcuts\s+run\b|shortcuts://|\bautomator\s+\S|\bsendmail\b|\bmsmtp\b|\bsmtplib\b|\bnodemailer\b|(?:^|[\s;|&(/])mailx?\s+-|smtps?://", re.I)
ACT = re.compile(r"\bsend|\breply|\bforward|\bredirect|outgoing|\bclick|keystroke|key\s*code|key-down|\bpress|AXPress|perform|\btype\b|set-value|\bselect\b|toggle|"
                 r"mouse-|\bdrag\b|run script|load script|do shell|\beval\b|character id|CGEvent|\bservice\b|\bcliclick\b", re.I)
PRESS = re.compile(r"keystroke|key\s*code|key-down|\bclick\b|\bpress\b|AXPress|mouse-click|\bcliclick\b|CGEvent", re.I)
BIG, FILES, LONG = 1_000_000, 100, 200_000   # 한 명령이 돌리는 파일 글을 모두 더한 한도 · 파일 수 · 명령 길이. 넘으면 다 보지 못한 것이라 묻는다
MACHO = {b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf", b"\xfe\xed\xfa\xcf"}
TOLD = re.compile(r"\bapp(?:lication)?\b[\s\S]{0,12}" + _NAMES + r"(?![A-Za-z가-힣])", re.I)   # 돌리는 프로그램 이름이 안 보여도
_cwd = {}       # 일 번호 → cd 로 옮겨 간 폴더(다음 명령에도 이어진다)
_touched = {}   # 일 번호 → 그 일이 메일·메신저 앱을 만진 적 있음. 다음 명령의 앱 이름 없는 누르기도 묻는다


RUNNERS = {"bash", "sh", "zsh", "python", "python3", "node", "ruby", "perl", "swift", "source", ".", "osascript", "osacompile", "env", "nohup", "sudo", "time", "exec"}


def _written(cmd, w):
    """아직 없는 w 를 이 명령이 cat > w <<'끝' 으로 그대로 적나(그러면 글이 명령 안에 다 있다). 다른 데서 또 나오면 바꿔 쓸 수 있어 아니라고 본다."""
    q = "['\"]?" + re.escape(w) + "['\"]?"
    return cmd.count(w) == 2 and bool(re.search(r"(?m)(?:^|[;&|]\s*)cat\s*(?:>\s*" + q + r"\s*<<-?\s*(['\"])\w+\1|<<-?\s*(['\"])\w+\2\s*>\s*" + q + r")[ \t]*$", cmd))


def _files(cmd, wd, was=None):
    """명령이 돌리는 스크립트 파일의 글. → (글, 속을 못 보는 스크립트가 있나, 끝난 폴더). was: 앞 명령이 옮겨 간 폴더"""
    line = cmd.replace("\\\n", " ")
    try:
        lex = shlex.shlex(line, posix=True, punctuation_chars=";|&<>()\n")   # 줄바꿈도 새 명령의 시작
        lex.whitespace_split, lex.commenters, lex.whitespace = True, "", " \t\r"
        words = list(lex)
    except ValueError:
        words = [w.strip("'\"") for w in re.findall(r"[;|&<>()\n]+|[^\s;|&<>()]+", line)]
    out, dark, here = [], False, was or wd or os.getcwd()
    # osa: 명령에 나오는 파일을 모두 읽어 본다(osascript 를 쓰거나, 파일을 bash·python 에 흘려 넣어 돌릴 때)
    osa = any(os.path.basename(w) == "osascript" for w in words) or bool(re.search(r"\|\s*(?:\S*/)?(?:bash|sh|zsh|python3?|node|ruby|perl)(?:\s+-)?\s*(?:$|[\n;&|)])", line))
    run, prev = True, ""   # run: 지금 낱말이 돌릴 것의 자리(명령 맨 앞이거나 돌리는 프로그램 바로 뒤)
    seen, left = set(), BIG
    for w in words:
        if w and not w.strip(";|&<>()\n"):
            run, prev = w not in (">", ">>", ">&", "&>", ">|"), w   # 적어 넣을 파일은 돌리는 것이 아니다
            continue
        if prev == "cd":
            here = os.path.normpath(os.path.join(here, os.path.expanduser(w)))
        if w in ("--pre", "-exec", "-execdir", "xargs") or w.startswith("--pre="):   # 다음 낱말을 돌리는 것
            run, prev, w = True, "", w[6:]
            if not w or w[0] not in "./~":
                continue
        script = run and prev == "osascript"
        at, name = run, os.path.basename(w)
        if prev == "osascript" and (w.startswith("-") and len(w) > 1 or w in ("JavaScript", "AppleScript")):   # 옵션 뒤에도 돌릴 파일 자리
            run = w != "-e"
            prev = "osascript" if run else ""
            continue
        prev = name
        if run and (name in RUNNERS or w.startswith("-") or re.match(r"\w+=", w)):
            run = w not in ("-e", "-c", "-m", "-")
            continue
        run = False
        if not (at or osa) or not w or len(w) > 500:
            continue
        p = next((x for x in (os.path.join(b, os.path.expanduser(w)) for b in (here, wd or here)) if os.path.isfile(x)), "")
        if not p:
            dark = dark or script and not _written(cmd, w)   # osascript 가 돌릴 파일이 안 보이면 속을 모르는 것
            continue
        if p in seen:
            continue
        seen.add(p)
        if len(seen) > FILES:
            return "\n".join(out), True, here
        try:
            with open(p, "rb") as f:
                b = f.read(left + 1)
        except OSError:
            dark = dark or at
            continue
        if b[:4] in MACHO:   # 묶인 프로그램은 스크립트가 아니다
            continue
        if b[:4] == b"Fasd" or len(b) > left:   # 묶인 스크립트(.scpt)이거나 끝까지 못 읽음
            dark = dark or at or osa
        left = max(0, left - len(b))
        out.append(b.replace(b"\0", b"").decode("utf-8", "replace"))
    return "\n".join(out), dark, here


def _front():
    """맨 앞에 있는 앱의 이름표 (권한이 필요 없는 길)."""
    try:
        a = subprocess.run(["/usr/bin/lsappinfo", "front"], capture_output=True, text=True, timeout=3).stdout.strip()
        return subprocess.run(["/usr/bin/lsappinfo", "info", "-only", "bundleid", a], capture_output=True, text=True, timeout=3).stdout
    except (OSError, subprocess.SubprocessError):
        return ""


KIT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools", "newapp")
MARK = "publish|unpublish)"   # newapp.sh 속 올리기 갈래. 이름을 바꾼 사본이나 바로가기로 돌려도 이것으로 알아본다
LOOK = re.compile(r"\s*(?:git\s+(?:status|log|show|diff|add|commit)|grep|rg|cat|ls|head|tail|wc|stat)\b(?!.*--(?:pre|output|ext-diff)\b)[^;|&<>`$\n]*$")   # 보기만 하는 명령 하나


def web_dirs(data):
    """누구나 여는 주소로 보이는 폴더(newapp.sh 가 읽는 설정 파일들의 WEB_DIR). 적힌 그대로의 자리 목록."""
    out = []
    for p in (os.path.join(KIT, "config.env"), os.path.join(data, "newapp.env"), os.environ.get("NEWAPP_CONFIG") or ""):
        try:
            with open(p, encoding="utf-8") as f:
                out += re.findall(r"""^\s*(?:export\s+)?WEB_DIR=["']?([^"'\n]+)""", f.read(), re.M)
        except OSError:
            continue
    return [os.path.abspath(os.path.expandvars(os.path.expanduser(x.strip()))) for x in out]


def _within(path, roots):
    """path 가 그 폴더 안인가. 바로가기·대소문자·한글 풀어쓰기가 달라도 같은 폴더면 안이다."""
    for p in {os.path.abspath(path), os.path.realpath(path)}:
        while True:
            for r in roots:
                if p == r or os.path.exists(p) and os.path.exists(r) and os.path.samefile(p, r):
                    return True
            if p == os.path.dirname(p):
                break
            p = os.path.dirname(p)
    return False


def posts(name, ti, data, wd=None, job=None):
    """만든 것을 누구나 여는 주소로 올리는 동작이면 True: newapp.sh publish(스크립트 속까지), 그 폴더에 바로 쓰기.
    shortcut: 일부러 글자를 쪼개 숨긴 명령은 못 본다. 완전히 막으려면 올리는 폴더를 다른 사용자 것으로 두어야 한다."""
    roots, ti = web_dirs(data), ti if isinstance(ti, dict) else {}
    if name != "Bash":
        p = ti.get("file_path") or ti.get("notebook_path")
        return name in ("Write", "Edit", "MultiEdit", "NotebookEdit") and bool(p) and _within(os.path.join(wd or "", os.path.expanduser(str(p))), roots)
    cmd = str(ti.get("command") or "")
    if LOOK.match(cmd):
        return False
    if len(cmd) > LONG:
        return True
    inside, _, here = _files(cmd, wd, _cwd.get(job))
    kit = MARK in inside
    try:
        with open(os.path.join(KIT, "newapp.sh"), encoding="utf-8") as f:
            inside = inside.replace(f.read(), "")   # 도구 자신에는 올리기가 늘 들어 있다
    except OSError:
        pass
    text = re.sub(r"[\\'\"]", "", (cmd + "\n" + inside).replace("\\\n", " "))
    if (kit or "newapp" in text) and re.search(r"(?<!un)publish\b|newapp\.sh\s+[$`]", text):
        return True
    names = "|".join(re.escape(os.path.basename(x)) for r in roots for x in {r, os.path.realpath(r)})
    return bool(re.search(r"\bWEB_DIR\b" + (r"|(?:^|[\s/=])(?:" + names + r")(?=[/\s;]|$)" if names else ""), text, re.I)) or _within(str(here), roots)


def sends(cmd, wd=None, job=None, front=_front):
    """이 명령이 메일·메신저로 보낼 수 있으면 True."""
    cmd = str(cmd or "")
    if len(cmd) > LONG:
        return True
    inside, dark, here = _files(cmd, wd, _cwd.get(job))
    if job and re.search(r"\bcd\b", cmd):
        _cwd[job] = here
    if BLIND.search(cmd) or dark:
        return True
    text = cmd + "\n" + inside
    told = re.search(r"\btell\b|Application\s*\(", text) and TOLD.search(text)
    if told and re.compile(r"\bsend\b", re.I).search(text, told.end()) and not LOOK.match(cmd):
        return True
    if not DRIVE.search(text):
        return bool(re.search(r"\bsmtplib\b|\bnodemailer\b|\bsendmail\b|\bshortcuts\s+run\b", inside))
    hit = bool(APPS.search(text))
    if hit and job:
        _touched[job] = True
    if hit:
        return bool(ACT.search(text))
    return bool(PRESS.search(text) and (_touched.get(job) or BUNDLES.search(front())))
