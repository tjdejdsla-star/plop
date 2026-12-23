"""sendgate-1217 Super 일이 Mac 의 메일·메신저 앱을 시켜 남에게 보내는 명령을 알아본다. 보이면 server._tool_ask 가 Super 여도 카드로 묻는다.

명령 글자만이 아니라 그 명령이 돌리는 스크립트 파일 속까지 본다. 속을 볼 수 없는 것(단축어, 묶인 스크립트, 아직 없는 파일)은 보내는 것으로 친다.
shortcut: 일부러 글자를 쪼개 숨긴 것, 스크립트가 받은 값($1)으로 돌리는 것, 묶은 프로그램 속까지는 못 본다. 완전히 막으려면 macOS 자동화 권한에서 Mail 을 꺼 두어야 한다.
"""
import oops
from contextlib import suppress
import os
import re
import shlex
import subprocess
import permmode

import devkit

_NAMES = r"(?:Mail|Messages|Microsoft Outlook|Outlook|Spark|KakaoTalk|Telegram|Slack|Discord|WhatsApp|LINE|Signal|메일|메시지|카카오톡|텔레그램)"
_ASSIGN_NAMES = r"(?:Mail|Messages|Microsoft Outlook|Outlook|Spark|KakaoTalk|Telegram|Slack|Discord|WhatsApp|LINE|Signal|카카오톡|텔레그램)"
# 앱을 가리키는 꼴만(글 속 'signal'·'메일' 비교나 조회는 제외): app "Mail" · Application('Mail') · --app Mail · open -a Mail · set n to "Mail" · 대입 · .app · 이름표
APPS = re.compile(
    r"(?i:(?:\bapp(?:lication)?s?\b|\bprocess\b|\bopen\b[\s\\\"',]+-\w*a|\bactivate\b)[\s\\\"'(=:,]{1,12}(?:/System)?(?:/Applications/)?" + _NAMES + r"(?:\.app)?(?![A-Za-z가-힣])"
    r"|\\?[\"']" + _NAMES + r"\.app\\?[\"']"
    r"|(?:\bset\s+\w+\s+to\s+|\bcopy\s+)\\?[\"']" + _NAMES + r"(?:\.app)?\\?[\"']"
    # JXA: processes["Mail"] · processes.byName("Mail") · processes.whose({name: "Mail"}) · p.name() === "Mail"
    r"|(?i:(?:\b(?:application)?process(?:es)?\s*(?:\[|\.\s*byName\s*\(|\.\s*whose\s*\(\s*\{\s*name\s*:(?:\s*\{\s*\w+\s*:)?)|\.name\(\)\s*={2,3})\s*\\*[\"'`]" + _NAMES + r"\\*[\"'`])"
    r"|com\.apple\.(?:mail|MobileSMS|iChat)\b|com\.kakao)"
    r"|(?<![=!<>])=(?!=)\s*\\?[\"']" + _ASSIGN_NAMES + r"(?:\.app)?\\?[\"']"
)
# 앱 자리에 변수가 온 꼴(--app "$A" · process n · Application(m) · process "%s"). 이때는 어디든 따옴표로 싸인 이름을 그 값일 수 있다고 본다
VAR_APP = re.compile(r"--app(?:[\\\"']*\s*[=,]\s*|\s+)(?:[\\\"']*[$%{]|[A-Za-z_]\w*\s*[\[\]).+])|\b(?:application|process)\b(?:\s*\(\s*|\s+)(?:id\s+)?(?:[\\\"']+[$%{]|(?!id\b)[A-Za-z_]\w*)|\bopen\b[\s\\\"',]+-\w*a[\s\\\"',]+[$%{]"
                     r"|\b(?:application)?process(?:es)?\s*(?:\[|\.\s*byName\s*\(|\.\s*whose\s*\(\s*\{\s*name\s*:)\s*[A-Za-z_]\w*\s*[\]).}[]", re.I)
QUOTED = re.compile(r"[\"']" + _NAMES + r"(?:\.app)?\\?[\"']", re.I)
BARE = re.compile(r"(?:^|\s)" + _NAMES + r"(?=\s|$)")   # osascript … Mail 처럼 따옴표 없이 넘긴 값(argv 로 받는다)
BUNDLES = re.compile(r"com\.apple\.(?:mail|MobileSMS)|outlook|readdle\.smartemail|kakao|telegram|slack|discord|whatsapp|line\b|signal", re.I)
DRIVE = re.compile(r"\bosascript\b|\bosacompile\b|\bagent-desktop\b|\bcliclick\b|NSAppleScript|NSUserAppleScriptTask|ScriptingBridge|SBApplication|OSAScript|"
                   r"\bappscript\b|AXUIElement|CGEvent|pyautogui", re.I)
BLIND = re.compile(r"\bshortcuts\s+run\b|shortcuts://|\bautomator\s+\S|\bsendmail\b|\bmsmtp\b|\bsmtplib\b|\bnodemailer\b|(?:^|[\s;|&(/])mailx?\s+-|smtps?://", re.I)
ACT = re.compile(r"\bsend|\breply|\bforward|\bredirect|outgoing|\bclick|keystroke|key\s*code|key-down|\bpress|AXPress|perform|\btype\b|set-value|\bselect\b|toggle|"
                 r"mouse-|\bdrag\b|run script|load script|do shell|\beval\b|character id|CGEvent|\bservice\b|\bcliclick\b", re.I)
PRESS = re.compile(r"keystroke|key\s*code|key-down|\bclick\b|\bpress\b|AXPress|mouse-click|\bcliclick\b|CGEvent", re.I)
BIG, FILES, LONG = 1_000_000, 100, 200_000   # 한 명령이 돌리는 파일 글을 모두 더한 한도 · 파일 수 · 명령 길이. 넘으면 다 보지 못한 것이라 묻는다
MACHO = {b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf", b"\xfe\xed\xfa\xcf"}
APPSHOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools", "appshot.mjs"))
_GLOBAL_DRIVE = re.compile(r"System Events|\bcliclick\b|CGEvent|\bpyautogui\b|keystroke|key\s*code|key-down", re.I)
_OTHER_APP = re.compile(r"(?:--app[\s=]+|(?:\btell\s+app(?:lication)?s?\b|\bApplication)\s*[\(\"']\s*)[\"']?[A-Za-z가-힣0-9._ -]{2,40}", re.I)
TOLD = re.compile(r"\bapp(?:lication)?\b[\s\S]{0,12}" + _NAMES + r"(?![A-Za-z가-힣])", re.I)   # 돌리는 프로그램 이름이 안 보여도
_cwd = {}       # 일 번호 → cd 로 옮겨 간 폴더(다음 명령에도 이어진다)
_touched = {}   # 일 번호 → 그 일이 메일·메신저 앱을 만졌음. 다른 앱을 보기(snapshot) 전까지 앱 이름 없는 누르기도 묻는다


def _other_app(text):
    """메일·메신저가 아닌 다른 앱을 콕 집어 다루는 명령인가(화면 전체·System Events 누르기는 제외)."""
    return bool(_OTHER_APP.search(text)) and not _GLOBAL_DRIVE.search(text)


def _loose(text):
    """어느 앱인지 안 적힌 누르기가 하나라도 있나. 조각마다 본다: 옆 명령이나 # 뒤에 적힌 다른 앱 이름은 이 누르기의 것이 아니다."""
    return any(PRESS.search(p) and not _other_app(re.sub(r"(?:^|\s)#.*", "", p)) for p in re.split(r"[;&|\n]+", text))


RUNNERS = {"export", "local", "readonly", "declare", "then", "do", "else", "if", "while", "!", "{", "eval", "command", "bash", "sh", "zsh", "python", "python3", "node", "ruby", "perl", "swift", "source", ".", "osascript", "osacompile", "env", "nohup", "sudo", "time", "exec"}


def _written(cmd, w):
    """아직 없는 w 를 이 명령이 cat > w <<'끝' 으로 그대로 적나(그러면 글이 명령 안에 다 있다). 다른 데서 또 나오면 바꿔 쓸 수 있어 아니라고 본다."""
    q = "['\"]?" + re.escape(w) + "['\"]?"
    return cmd.count(w) == 2 and bool(re.search(r"(?m)(?:^|[;&|]\s*)cat\s*(?:>\s*" + q + r"\s*<<-?\s*(['\"])\w+\1|<<-?\s*(['\"])\w+\2\s*>\s*" + q + r")[ \t]*$", cmd))


GITOPT = {"-C", "-c", "--git-dir", "--work-tree", "--namespace"}   # 값을 받는 git 앞 옵션
GITENV = re.compile(r"\bGIT_(?!INDEX_FILE|AUTHOR_|COMMITTER_|TERMINAL_PROMPT|OPTIONAL_LOCKS|PAGER=(?:cat)?(?:\s|$)|EDITOR=(?:true|:)(?:\s|$))\w+="
                    r"|\b(?:HOME|XDG_CONFIG_HOME|VISUAL|(?<!GIT_)EDITOR|(?<!GIT_)PAGER)=(?!(?:cat|true|:)?(?:\s|$))|--(?:exec-path|config-env)\b")   # 훅·도구를 바꿀 수 있는 것


def _gitopts(words):
    """git 바로 뒤의 앞 옵션만 그대로 추린다(어느 저장소의 어떤 설정으로 도는지 똑같이 물어보려고)."""
    out, i = [], 0
    while i < len(words) and words[i].startswith("-"):
        if words[i] in GITOPT:
            out += [words[i], os.path.expanduser("".join(words[i + 1:i + 2]))]
            i += 1
        elif words[i].split("=")[0] in GITOPT:
            out.append(words[i])
        i += 1
    return out


# 만들거나 바꾸는 것 없이 읽기만 하는 명령 줄. 이때만 "저장소가 없음"을 믿는다(만들면서 돌리면 물어볼 때와 달라진다)
# diff 는 저장소 밖에서도 돌아 뺀다. 자리는 셸이 펼치거나 따옴표로 달라질 글자가 없는 것만
READS = re.compile(r"\s*(?:(?:readlink|ls|cat|head|tail|wc|stat|echo|pwd)(?=\s|$)|(git)\s+-C\s+(?:~/)?[\w./][\w./-]*\s+(?:log|status|show|rev-parse)(?=\s|$)(?!.*-[\"'-]*o)).*", re.S)


# A missing repository cannot run hooks. --oneline displays history, unlike
# --output. Keep the existing fallback for unknown options and mixed commands.
_HISTORY = re.compile(r"\s*git\s+-C\s+(?:~/)?[\w./][\w./-]*\s+log(?:\s+(?:-\d+|-n\s*\d+|--max-count=\d+|--oneline|--no-color|--decorate|--graph))*\s*")


def _reads(cmd):
    cmd = re.sub(r"2>\s*(?:&1|/dev/null)(?=$|[\s;&|])", "", cmd)
    if re.search(r"[$`<>(){}\\*?\[\]]", cmd):   # 속에서 또 돌리거나 셸이 펼치는 꼴
        return False
    if "--oneline" in cmd:
        parts = [p for p in re.split(r"[;&|\n]+", cmd) if p.strip()]
        if parts and all(_HISTORY.fullmatch(p) or re.fullmatch(r"""\s*echo\s+["']?[\w .-]+["']?\s*""", p) for p in parts):
            if permmode.effective() == "super":
                return True
    got = [READS.fullmatch(x) for x in re.split(r"[;&|\n]+", cmd) if x.strip()]   # 따옴표 속 ; 도 나눠 본다: 조각이 늘 뿐 빠지지 않는다
    return all(got) and sum(bool(m[1]) for m in got) == 1


def _git(here, opts):
    """git 이 저절로 돌릴 수 있는 것: 훅 파일들과 설정 글(별명·diff 도구·textconv). → (훅 자리 목록, 설정 글, 앞 옵션을 따라가지 못했나: "none" 은 git 이 저장소가 없다고 답함)"""
    where, said = here, []
    for a, b in zip(opts, opts[1:]):
        if a == "-C":
            where = os.path.join(where, b)
    @oops.give('', OSError, ValueError, subprocess.SubprocessError)
    def ask(*a):
        r = subprocess.run(["git", *opts, *a], cwd=here, capture_output=True, text=True, errors="replace", timeout=3, env=dict(os.environ, LC_ALL="C"))
        said.append(r.stderr)
        return r.stdout
    got = ask("rev-parse", "--git-path", "hooks").strip()
    d = os.path.join(where, got or ".git/hooks")
    return [os.path.join(d, f) for f in sorted(os.listdir(d)) if not f.endswith(".sample")] if os.path.isdir(d) else [], ask("config", "--list"), bool(opts) and not got and ("none" if re.match(r"fatal: (?:not a git repository|cannot change to)", "".join(said[:1])) else "?")


def _unroll(m):
    """for X in a b; do 몸통; done 을 몸통 a; 몸통 b 로 펼친다. 글자 그대로 바꿔도 되는 꼴만."""
    x, vals, body = m[1], m[2].split(), m[3]
    if not vals or len(vals) * len(body) > LONG or re.search(r"\b(?:for|read|unset|" + x + r"\+?=)", body):
        return m[0]
    return ";".join(re.sub(r"\$(?:\{" + x + r"\}|" + x + r"\b)", lambda _: v, body) for v in vals) + ";%s=%s;%s=%s" % (x, vals[0], x, vals[-1])


def _files(cmd, wd, was=None, st=None):
    """명령이 돌리는 스크립트 파일의 글. → (글, 속을 못 보는 스크립트가 있나, 끝난 폴더). was: 앞 명령이 옮겨 간 폴더
    셸 스크립트가 또 돌리는 파일은 세 겹까지 따라간다. st: 겹마다 나눠 쓰는 셈(본 파일, 남은 글 한도, 깊이)"""
    st = st or {"seen": set(), "left": BIG, "deep": 0}
    line = cmd.replace("\\\n", " ")
    # 홑따옴표 안의 $ 와 앞에 역슬래시가 붙은 $ 는 펼치지 않는 $ 라 표시해 둔다
    line = re.sub(r"""\\\$|\\.|"(?:\\.|[^"\\])*"|'[^']*'""", lambda m: m[0].replace("$", "\x01") if m[0][0] == "'" else m[0].replace("\\$", "\x01"), line, flags=re.S)
    if line.count("for") <= 50:   # 더 많으면 펼치지 않고, 남은 변수를 모르는 것으로 본다
        line = re.sub(r"\bfor\s+(\w+)\s+in\s+([\w./:@%+, -]+)[;\n]\s*do\b(.*?)\bdone\b", _unroll, line, flags=re.S)
    try:
        lex = shlex.shlex(line, posix=True, punctuation_chars=";|&<>()\n")   # 줄바꿈도 새 명령의 시작
        lex.whitespace_split, lex.commenters, lex.whitespace = True, "", " \t\r"
        words = list(lex)
    except ValueError:
        words = [w.strip("'\"") for w in re.findall(r"[;|&<>()\n]+|[^\s;|&<>()]+", line)]
    out, dark, here = [], bool(GITENV.search(line) and re.search(r"\bgit\b", line)), was or wd or os.getcwd()
    # osa: 명령에 나오는 파일을 모두 읽어 본다(osascript 를 쓰거나, 파일을 bash·python 에 흘려 넣어 돌릴 때)
    osa = any(os.path.basename(w) == "osascript" for w in words) or bool(re.search(r"\|\s*(?:\S*/)?(?:bash|sh|zsh|python3?|node|ruby|perl)(?:\s+-)?\s*(?:$|[\n;&|)])", line))
    run, prev = True, ""   # run: 지금 낱말이 돌릴 것의 자리(명령 맨 앞이거나 돌리는 프로그램 바로 뒤)
    seen = st["seen"]

    def read(p, at):
        """파일 하나를 읽어 out 에 더한다. → 속을 다 못 봤나"""
        if p in seen:
            return False
        seen.add(p)
        if os.path.realpath(p) == APPSHOT:   # plop 자체 화면 찍기·웹 보기 도구 본문(창 조회용 osascript·웹 click 포함)은 외부 전송 스크립트가 아니다
            return False
        if len(seen) > FILES:
            return True
        try:
            with open(p, "rb") as f:
                b = f.read(st["left"] + 1)
        except OSError:
            return at
        if b[:4] in MACHO:   # 묶인 프로그램은 스크립트가 아니다. 그림·PDF 앞머리는 믿지 않는다(GIF89a=1 로 시작하는 셸 스크립트도 돈다)
            return False
        miss = (b[:4] == b"Fasd" or len(b) > st["left"]) and (at or osa)   # 묶인 스크립트(.scpt)이거나 끝까지 못 읽음
        st["left"] = max(0, st["left"] - len(b))
        text = b.replace(b"\0", b"").decode("utf-8", "replace")
        out.append(text)
        if at and st["deep"] < 3 and len(text) < LONG and (p.endswith((".sh", ".command")) or re.match(r"#!.*\b(?:ba|z)?sh\b", text)):
            st["deep"] += 1
            more, dim, _ = _files(text, here, None, st)
            st["deep"] -= 1
            out.append(more)
            miss = miss or dim
        return miss

    names, fresh = {"HOME": os.path.expanduser("~"), "PWD": here, "TMPDIR": os.environ.get("TMPDIR", "/tmp")}, {}   # 이 명령 안에서 정한 변수 · 아직 정하는 중인 것(X=1 명령 꼴이면 버린다)

    def fill(w):
        return re.sub(r"\$(?:\{(\w+)\}|(\w+))", lambda m: names.get(m[1] or m[2], m[0]), w)

    def keep():
        for a, v in fresh.items():
            names[a] = v if names.get(a, v) == v else "$" + a   # 두 값으로 갈리면 모르는 것
        fresh.clear()

    calls = []   # 열린 괄호마다 돌릴 자리가 아니었나
    lost_cd = False   # 옮겨 간 폴더를 모르나
    for k, w in enumerate(words):
        w = fill(w)
        hole = not st["deep"] and bool(re.search(r"\$[\w{@*]", w))   # 무엇이 될지 모르는 변수가 남았다
        w = w.replace("\x01", "$")
        if w and not w.strip(";|&<>()\n"):
            keep()
            arg = not run and prev != "in"   # 돌릴 자리가 아닌 데서 열린 괄호. 닫은 뒤에도 돌릴 자리가 아니다(case 갈래의 a) 와 f ( ) 는 뒤가 명령이다)
            shut = False
            for ch in w:
                if ch == "(":
                    calls.append(arg)
                elif ch == ")":
                    shut = calls.pop() if calls else False
            if not w.strip("("):
                run = not arg or prev.endswith("$")   # 함수 호출 괄호 foo("a.db") 는 서브셸이 아니다(명령 자리나 $(...) 만)
            elif not w.strip(")"):
                run = not shut or not prev.strip("(")
            else:
                run = w not in (">", ">>", ">&", "&>", ">|")   # 적어 넣을 파일은 돌리는 것이 아니다
            prev = w
            continue
        if prev == "cd":
            here = os.path.normpath(os.path.join(here, os.path.expanduser(w)))
            names["PWD"], lost_cd = here, hole
        if prev in ("for", "read"):
            names[w] = "$" + w
        if w in ("--pre", "-exec", "-execdir", "xargs") or w.startswith("--pre="):   # 다음 낱말을 돌리는 것
            run, prev, w = True, "", w[6:]
            if not w or w[0] not in "./~":
                continue
        script = run and prev == "osascript"
        at, name = run, devkit.name(w)
        if prev == "osascript" and (w.startswith("-") and len(w) > 1 or w in ("JavaScript", "AppleScript")):   # 옵션 뒤에도 돌릴 파일 자리
            run = w != "-e"
            prev = "osascript" if run else ""
            continue
        prev = name
        if run and (name in RUNNERS or w.startswith("-") or re.match(r"\w+=", w)):
            run = w not in ("-e", "-c", "-m", "-")
            if "=" in w and w[0] != "-":
                fresh[w.split("=", 1)[0]] = w.split("=", 1)[1]
            continue
        run = False
        fresh.clear()
        if at and name == "git":
            opts = _gitopts([fill(x) for x in words[k + 1:k + 60]])
            dark = dark or lost_cd or not st["deep"] and any(re.search(r"\$[\w{@*]", x) for x in opts)
            opts = [x.replace("\x01", "$") for x in opts]
            if (here, *opts) not in seen:
                seen.add((here, *opts))
                hooks, conf, lost = _git(here, opts)
                dark = dark or bool(lost) and not (lost == "none" and not st["deep"] and _reads(cmd))
                out.append(conf)
                if st["deep"] < 3:   # 설정에 적힌 프로그램이 스크립트면 그 속도
                    st["deep"] += 1
                    more, dim, _ = _files("\n".join(x.split("=", 1)[-1].lstrip("!") for x in conf.splitlines()), here, None, st)
                    st["deep"] -= 1
                    out.append(more)
                    dark = dark or dim
                for h in hooks:
                    dark = read(h, True) or dark
            continue
        if not (at or osa) or not w or len(w) > 500:
            continue
        p = next((x for x in (os.path.join(b, os.path.expanduser(w)) for b in (here, wd or here)) if os.path.isfile(x)), "")
        if not p:
            dark = dark or at and (hole or lost_cd and "/" in w) or script and not _written(cmd, w)   # osascript 가 돌릴 파일이 안 보이면 속을 모르는 것
            continue
        dark = read(p, at) or dark
    return "\n".join(out), dark, here


@oops.give('', OSError, subprocess.SubprocessError)
def _front():
    """맨 앞에 있는 앱의 이름표 (권한이 필요 없는 길)."""
    a = subprocess.run(["/usr/bin/lsappinfo", "front"], capture_output=True, text=True, timeout=3).stdout.strip()
    got = subprocess.run(["/usr/bin/lsappinfo", "info", "-only", "bundleid", a], capture_output=True, text=True, timeout=3).stdout
    ids = re.findall(r'(?:bundleID|CFBundleIdentifier)"?\s*=\s*"([^"]+)"', got)   # 나머지 글에 "signalled" 가 있어 늘 Signal 앱으로 보였다
    return ids[0] if ids else "?" if got.strip() else ""   # ?: 무엇이 앞에 있는지 못 읽음 → 묻는다


KIT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools", "newapp")
MARK = "publish|unpublish)"   # newapp.sh 속 올리기 갈래. 이름을 바꾼 사본이나 바로가기로 돌려도 이것으로 알아본다
LOOK = re.compile(r"\s*(?:grep|rg|cat|ls|head|tail|wc|stat)\b(?!.*--pre\b)[^;|&<>`$\n]*$")   # 보기만 하는 명령 하나. git 은 훅·diff 도구를 돌릴 수 있어 뺀다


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
    with suppress(OSError):
        with open(os.path.join(KIT, "newapp.sh"), encoding="utf-8") as f:
            inside = inside.replace(f.read(), "")   # 도구 자신에는 올리기가 늘 들어 있다
    text = re.sub(r"[\\'\"]", "", (cmd + "\n" + inside).replace("\\\n", " "))
    # A checkout can itself live in a directory called publish/.
    if (kit or "newapp" in text) and re.search(r"(?<!un)publish\b(?!/)|newapp\.sh\s+[$`]", text):
        return True
    names = "|".join(re.escape(os.path.basename(x)) for r in roots for x in {r, os.path.realpath(r)})
    return bool(re.search(r"\bWEB_DIR\b" + (r"|(?:^|[\s/=])(?:" + names + r")(?=[/\s;]|$)" if names else ""), text, re.I)) or _within(str(here), roots)


def _unsaid(cmd):
    """grep·rg 에 찾을 말로 적힌 글은 돌지 않으므로 뺀 명령. 낱말 나누기가 셸과 달라질 수 있는 꼴이면 그대로 둔다."""
    if re.search(r"[#\n\r]|<<|\$['\"(]|`", cmd):
        return cmd
    try:
        lex = shlex.shlex(cmd, posix=True, punctuation_chars=";|&<>()\n")
        lex.whitespace_split, lex.commenters, lex.whitespace = True, "", " \t\r"
        words = list(lex)
    except ValueError:
        return cmd
    out, look, first = [], False, True
    for w in words:
        if w and not w.strip(";|&<>()\n"):
            look, first = False, True
        elif first:
            look, first = w in ("grep", "rg"), False
        elif w.startswith("--pre"):
            look = False
        elif look and not re.search(r"[$`]", w):
            continue
        out.append(w)
    return " ".join(out)


def sends(cmd, wd=None, job=None, front=_front):
    """이 명령이 메일·메신저로 보낼 수 있으면 "send", 보내는 것은 안 보이지만 속을 다 못 봤으면 "dark", 아니면 False.
    둘 다 참이라 묻는 것은 같고, 카드 글만 갈린다(속을 못 본 것을 '보내기'라고 하지 않으려고)."""
    cmd = str(cmd or "")
    if len(cmd) > LONG:
        return "dark"
    inside, dark, here = _files(cmd, wd, _cwd.get(job))
    if job and re.search(r"\bcd\b", cmd):
        _cwd[job] = here
    dark = "dark" if dark else False
    if BLIND.search(cmd) and BLIND.search(_unsaid(cmd)):
        return "send"
    text = cmd + "\n" + inside
    told = re.search(r"\btell\b|Application\s*\(", text) and TOLD.search(text)
    if told and re.compile(r"\bsend\b", re.I).search(text, told.end()) and not LOOK.match(cmd):
        return "send"
    if not DRIVE.search(text):
        return "send" if re.search(r"\bsmtplib\b|\bnodemailer\b|\bsendmail\b|\bshortcuts\s+run\b", inside) else dark
    hit = bool(APPS.search(text) or VAR_APP.search(text) and (QUOTED.search(text) or re.search(r"\bargv\b", text) and BARE.search(cmd)))
    if hit and job:
        _touched[job] = True
    if hit:
        return "send" if ACT.search(text) else dark
    touched = bool(job and job in _touched and _loose(text))
    if job and not touched and _other_app(text) and re.search(r"(?:^|[;&|\n])\s*\S*agent-desktop\s+snapshot\b", cmd, re.I):   # 판정한 뒤에 뗀다
        _touched.pop(job, None)
    return "send" if PRESS.search(text) and (touched or front() == "?" or BUNDLES.search(front())) else dark
