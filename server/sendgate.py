"""sendgate-1217 Super 일이 Mac 의 메일·메신저 앱을 시켜 남에게 보내는 명령을 알아본다. 보이면 server._tool_ask 가 Super 여도 카드로 묻는다.

명령 글자만이 아니라 그 명령이 돌리는 스크립트 파일 속까지 본다. 속을 볼 수 없는 것(단축어, 묶인 스크립트, 아직 없는 파일)은 보내는 것으로 친다.
shortcut: 일부러 글자를 쪼개 숨긴 것, 스크립트가 받은 값($1)으로 돌리는 것, 묶은 프로그램 속까지는 못 본다. 완전히 막으려면 macOS 자동화 권한에서 Mail 을 꺼 두어야 한다.
"""
import oops
from contextlib import suppress
import filecmp
import fnmatch
import glob
import itertools
import os
import re
import shlex
import shutil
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
MANY, ROOM = 400, 150_000   # 한 변수가 가질 수 있는 값의 수 · 끼워 넣어 볼 낱말의 수
MACHO = {b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf", b"\xfe\xed\xfa\xcf"}
HERE = os.path.dirname(os.path.abspath(__file__))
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


SHELLS = {"bash", "sh", "zsh", "dash", "ksh"}
SCRIPTS = SHELLS | {"python", "python3", "node", "tsx", "ts-node", "bun", "deno", "ruby", "perl", "php", "swift", "source", ".", "osascript"}   # 뒤에 돌릴 파일이 온다
WRAPS = {"timeout", "gtimeout", "nice", "caffeinate", "stdbuf", "arch", "setsid", "taskpolicy", "repeat", "watch", "flock", "xargs", "parallel", "env", "nohup", "sudo", "doas", "time", "exec", "command", "builtin",
         "noglob", "uv", "uvx", "npx", "bunx", "pnpm", "poetry", "pipx", "bun", "deno"}   # 옵션과 숫자 뒤에 돌릴 것이 온다
RUNNERS = SCRIPTS | WRAPS | {"export", "local", "readonly", "declare", "typeset", "then", "do", "else", "elif", "if", "while", "until", "!", "{", "eval", "trap", "osacompile"}


def _written(cmd, w):
    """아직 없는 w 를 이 명령이 cat > w <<'끝' 으로 그대로 적나(그러면 글이 명령 안에 다 있다). 다른 데서 또 나오면 바꿔 쓸 수 있어 아니라고 본다."""
    q = "['\"]?" + re.escape(w) + "['\"]?"
    return cmd.count(w) == 2 and bool(re.search(r"(?m)(?:^|[;&|]\s*)cat\s*(?:>\s*" + q + r"\s*<<-?\s*(['\"])\w+\1|<<-?\s*(['\"])\w+\2\s*>\s*" + q + r")[ \t]*$", cmd))


PLAIN = {"read", "wc", "cat", "head", "tail", "grep", "egrep", "fgrep", "rg", "sort", "uniq", "cut", "tr", "nl", "shasum", "md5", "md5sum", "jq", "comm", "diff", "cmp", "base64", "xxd", "od", "column", "fold", "rev"}   # < 로 받은 글을 읽기만 한다
CALM = PLAIN | SHELLS | set("timeout gtimeout nice caffeinate stdbuf arch setsid taskpolicy repeat xargs sudo doas exec builtin noglob eval cd pushd popd ls echo printf pwd test [ true false : date mkdir mktemp touch chmod rm rmdir kill pkill which type set unset shopt setopt ulimit umask sleep wait shift return exit break continue trap for do done if then else elif fi"
                   " while until case esac select in { } ! export local readonly declare typeset command time env nohup source . stat file basename dirname realpath readlink ps lsof pgrep uname id df du awk seq function".split())   # 파일에 새 글을 적지 않는 것
_INTO = {">", ">>", ">&", "&>", "&>>", ">|", "<", "<<", "<<<", "<&"}   # 뒤에 파일이 온다
_FED = re.compile(r"\|\s*(?:\w+=\S*\s+)*(?:(?:\S*/)?(?:sudo|env|nohup|time|command|exec|timeout\s+\S+|nice(?:\s+-n\s*\S+)?)\s+)*(?:\S*/)?(?:bash|sh|zsh|dash|python[\d.]*|node|ruby|perl|swift|osascript|xargs|parallel|ssh)\b"
                  r"|\b(?:eval|source|xargs)\b|[<>]\(|(?:^|[;&|(\n])\s*\.\s")   # 읽은 글이 돌리는 것에 흘러들 수 있는 꼴
_NONE, _C = re.compile(r"(?!)"), re.compile(r"-[a-zA-Z]*c")
_CODE = {**dict.fromkeys(SHELLS | {"python", "python3"}, _C), **dict.fromkeys(("perl", "ruby", "swift"), re.compile(r"-(?![MmI])[\w.]*[eE]")), "node": re.compile(r"-[ep]|-pe|--eval|--print")}   # 뒤에 글로 준 코드가 오는 옵션
_VER = re.compile(r"^(python3?|ruby|perl|node)[\d.]+$")   # python3.12 → python3
GITOPT = {"-C", "-c", "--git-dir", "--work-tree", "--namespace"}   # 값을 받는 git 앞 옵션
GITENV = re.compile(r"\bGIT_(?!INDEX_FILE|OBJECT_DIRECTORY|ALTERNATE_OBJECT_DIRECTORIES|AUTHOR_|COMMITTER_|TERMINAL_PROMPT|OPTIONAL_LOCKS|PAGER=(?:cat)?(?:\s|$)|EDITOR=(?:true|:)(?:\s|$))\w+="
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


_TAME = re.compile(r"(?:rev-parse|rev-list|show-ref|merge-base|name-rev|count-objects|ls-tree|for-each-ref|cat-file(?!.* --(?:textconv|filters))|worktree list|archive(?!.* (?:--?o|--format|--remote|--exec))(?= |$)|branch(?= --show-current| --list| --format| -[avr]+(?: |$)|$)"
                   r"|remote(?= -v| get-url|$)|config(?: --(?:local|global|system|show-\w+|null|bool|type=\w+))* (?:--get\S*|--list|-l|get|list)(?= |$)|tag(?= -l| --list|$)|(?:--)?version)(?: .*)?", re.S)


def _tame(args):
    """어느 저장소에서 돌아도 훅이나 설정에 적힌 프로그램을 돌릴 수 없는 git 말인가."""
    i, args = 0, args or ["?"]
    while i < len(args) and args[i].startswith("-") and args[i] != "--version":
        i += 1 + (args[i] in GITOPT)
    said = " ".join(args[i:])
    return bool(_TAME.fullmatch(said)) and "signature" not in said and not any(x == "-c" or x.startswith(("--exec-path", "--config-env")) for x in args[:i])


# 만들거나 바꾸는 것 없이 읽기만 하는 명령 줄. 이때만 "저장소가 없음"을 믿는다(만들면서 돌리면 물어볼 때와 달라진다)
# diff 는 저장소 밖에서도 돌아 뺀다. 자리는 셸이 펼치거나 따옴표로 달라질 글자가 없는 것만
READS = re.compile(r"\s*(?:(?:readlink|ls|cat|head|tail|wc|stat|echo|pwd)(?=\s|$)|(git)\s+-C\s+(?:~/)?[\w./][\w./-]*\s+(?:log|status|show|rev-parse)(?=\s|$)(?!.*-[\"'-]*o)).*", re.S)


# 줄의 맨 앞에서부터, 글자 그대로 적힌 보기만 하는 명령이 이어지는 데까지. 그 안의 git 은 앞에서 무엇도 바뀌지 않았고 혼자 돌아서 "저장소가 없음"을 믿는다.
# 변수, 따옴표, 괄호, 파일로 보내기, 뒤에서 돌리기(&)가 나오면 거기서 끝난다
_ARG = r"(?:[ \t]+(?:~/|(?!~))[\w./:@%+,=~-]+)"
_LOOK = r"(?:cd|ls|pwd|echo|cat|head|tail|wc|stat|readlink|basename|dirname|realpath|du|df)" + _ARG + "*"
_LOOKGIT = r"git[ \t]+-C" + _ARG + r"[ \t]+(?:status|log|show|rev-parse|branch|ls-files)(?:(?![ \t]+(?:-[a-zA-Z]*o|--o(?!neline\b)))" + _ARG + ")*"
_HUSH = r"(?:[ \t]+2>(?:&1|/dev/null))?"
_LEAD = re.compile(r"[ \t]*(?:%s|%s)%s(?:[ \t]*\|[ \t]*%s%s)*[ \t]*(?:;(?!;)|&&|\|\||\n|$)\s*" % (_LOOKGIT, _LOOK, _HUSH, _LOOK, _HUSH))


def _lead(cmd):
    """→ 믿을 수 있는 앞부분의 git 수. 뒤에 오는 다른 명령이 그 자리를 이름으로 건드리면 0."""
    at, n, held, moved, lost = 0, [], [], False, False
    while at < len(cmd) and (m := _LEAD.match(cmd, at)):
        held += re.findall(r"^[ \t]*git[ \t]+-C[ \t]+(\S+)", m[0])
        end = m[0].rstrip(" \t\n")[-2:]
        if lost and any(not x.startswith(("/", "~/")) for x in held):
            return 0
        at = m.end()
        moved = moved or bool(re.search(r"(?:^|\|)[ \t]*cd\b", m[0]))
        lost = lost or moved and (end != "&&" or "|" in m[0].rstrip(" \t\n&"))   # 옮기지 못한 채 다음 것을 할 수 있다
        if end not in ("&&", "||"):   # && 로 이어진 줄은 끝까지 봐야 뒤에서 돌리는지(&) 안다
            n, held = n + held, []
    if held:
        return 0
    return 0 if len(n) != 1 or any(os.path.basename(x.rstrip("/")) in part for x in n for part in re.split(r"[;&|\n]+", cmd[at:]) if not re.match(r"\s*git\s+-C\s", part)) else len(n)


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
        r = subprocess.run(["git", *opts, *a], cwd=here if os.path.isdir(here) else "/", capture_output=True, text=True, errors="replace", timeout=3, env=dict(os.environ, LC_ALL="C"))
        said.append(r.stderr)
        return r.stdout
    got = ask("rev-parse", "--git-path", "hooks").strip()
    d = os.path.join(where, got or ".git/hooks")
    return [os.path.join(d, f) for f in sorted(os.listdir(d)) if not f.endswith(".sample")] if os.path.isdir(d) else [], ask("config", "--list"), bool(opts) and not got and ("none" if re.match(r"fatal: (?:not a git repository|cannot change to)", "".join(said[:1])) else "?")


def _unroll(m):
    """for X in a b; do 몸통; done 을 몸통 a; 몸통 b 로 펼친다. 글자 그대로 바꿔도 되는 꼴만."""
    x, vals, body = m[1], m[2].split(), m[3]
    if not vals or len(vals) * len(body) > LONG or re.search(r"\b(?:for|read|unset)\b|\b" + x + r"\+?=", re.sub(r"--format\b", "", body)):
        return m[0]
    return ";".join(re.sub(r"\$(?:\{" + x + r"\}|" + x + r"\b)", lambda _: v, body) for v in vals) + ";%s=%s;%s=%s" % (x, vals[0], x, vals[-1])


def _known(m):
    """for p in …/bin/python3*; do "$p" … : 자리는 여럿이어도 돌리는 것은 모두 같은 언어다."""
    x, vals, body = m[1], m[2].split(), m[3]
    names = {(re.search(r"/bin/(python|node|ruby|perl)[\d.*?]*$", v.strip("\"'")) or ("", ""))[1] for v in vals}
    if len(names) != 1 or "" in names or re.search(r"\b(?:for|read|unset)\b|\b" + x + r"\+?=", re.sub(r"--format\b", "", body)):
        return m[0]
    return re.sub(r"\$(?:\{" + x + r"\}|" + x + r"\b)", names.pop(), body)


_NOTE = re.compile(r"(?m)(?:^|[;&|({]|\b(?:do|then|else)\b)[^\S\n]*(?:\w+=\S*[^\S\n]+)*(?:(?:uv|nice|timeout|env|time|caffeinate|exec|command|xcrun|arch|npx)\b[^\n;|&<>]*?[^\S\n])?(?:\S*/)?(cat|python3?|node|ruby|perl|swift)\b([^\n;|&]*?)<<-?[^\S\n]*(['\"])(\w+)\3([^\n]*)\n(.*?)^[^\S\n]*\4[^\S\n]*$", re.S)
_TALK = re.compile(r"(?m)((?:^|[;&|({]|\b(?:then|do|else)\b)[^\S\n]*(?:git\s[^\n;|&<>]*?\b(?:commit|tag|notes)|gh)\s[^\n;|&<>]*?)<<-?[^\S\n]*(['\"])(\w+)\2([^\n]*)\n.*?^[^\S\n]*\3[^\S\n]*$", re.S)   # 커밋 말·PR 글은 돌리는 것이 아니다
_WHICH = re.compile(r"\$\((?:command\s+-v|which)\s+([\w.-]+)(?:\s+2>\s*/dev/null)?\)")
_TO = re.compile(r">[>|]?\s*((?:\"[^\"]*\"|'[^']*'|[^\s;|&<>()\"'])+)")
_TEE = re.compile(r"\|\s*(?:sudo\s+)?tee\s+(?:-a\s+)?((?:\"[^\"]*\"|'[^']*'|[^\s;|&<>()\"'])+)")
_PIPED = re.compile(r"[^|]*\|\s*(?:\S*/)?(python3?|node|ruby|perl)\b")
_CODE_RUNS = re.compile(r"exec|spawn|system|popen|subprocess|process|eval|import_module|__import__|runpy|compile\s*\(|ctypes|script|startfile|require|import\s*\(|fork|load|deno|bun\b", re.I)
_SCRIPT_NAME = re.compile(r"[\w./~@%+-]+\.(?:sh|command|applescript|scpt|jxa)\b")
_RUNS_ANY = re.compile(r"\b(?:bash|sh|zsh|python[\d.]*|node|ruby|perl|swift|osascript|xargs|env|eval|exec|source|sudo|parallel|ssh)\b|(?:^|[;&|(\n]|\bdo|\bthen)\s*[\"']?(?:\.\s|\.{1,2}/|[~/$]|\x05)")
_LANG = {**dict.fromkeys(("sh", "command", "zsh", "bash"), "shell"), "py": "python", "js": "js", "mjs": "js", "cjs": "js", "ts": "js", "tsx": "js", "jsx": "js", "swift": "swift", "metal": "swift", "pl": "perl", "pm": "perl", "rb": "ruby",
         **dict.fromkeys("html htm css json yaml yml md txt toml sql patch diff svg xml plist csv tsv env ini conf cfg".split(), "data")}
# 코드 글이 다른 것을 돌리는 꼴. 하나도 없으면 그 글은 아무것도 시키지 않는다. 여기 걸리면 시키는 것을 다 안다고 보지 않는다
_RUNS = {
    "js": re.compile(r"child_process|exec(?:File)?Sync|spawnSync|\bexeca\b|shelljs|\bzx\b|osascript|(?<![\w.$])(?:exec|execFile|spawn|fork|eval)\s*\(|\bFunction\s*\(|\bvm\b|worker_threads|dlopen|\.binding\s*\("
                     r"|\bBun\b|\bDeno\b|createRequire|\bimport\s*\(|\brequire\s*\((?!\s*(['\"`])[\w./@:-]+\1\s*\))"),
    "swift": re.compile(r"\bProcess\b|NSTask|posix_spawn|popen|\bsystem\s*\(\s*\"|(?:Apple|User|OSA)Script|ScriptTask|ScriptingBridge|SBApplication|dlopen|dlsym|NSWorkspace|execv"),
    "perl": re.compile(r"\b(?:system|exec|fork|eval|require|syscall|qx|IPC)\b|`|\bdo\s*['\"$(]|\bopen\b[^;\n]*\|"),
    "ruby": re.compile(r"\b(?:system|exec|spawn|fork|\w*eval|popen\w*|require\w*|load|syscall|Open3|PTY|send)\b|%x|`|\bopen\s*\(?\s*['\"]\|"),
    "data": re.compile(r"exec|spawn|system|popen|subprocess|Process\b", re.I),
    "python": re.compile(r"(?:.*\.)?(?:system|popen\w*|Popen|exec[lv]p?e?|spawn\w*|posix_spawn\w*|fork\w*|startfile|CDLL|LoadLibrary|call|check_call|check_output|getoutput)"),   # 부르는 이름
}
_STR = r"'((?:\\.|[^'\\\n])*)'|\"((?:\\.|[^\"\\\n])*)\"|`((?:\\.|[^`\\])*)`"
_CALL = re.compile(r"(?<!/\.)(?<!/[gimsuy]\.)\b(?:exec|execSync|execFile|execFileSync|execa\w*|spawn|spawnSync|fork|system|popen\w*|qx|launchPath|executableURL)\b\s*[(=]?\s*(?:URL\s*\(\s*fileURLWithPath:\s*)?(?:" + _STR + r"|(\$\w+))", re.S)
_GETATTR = re.compile(r"\bgetattr\s*\((?![^,()]+,\s*(['\"])(?!system|popen|exec|spawn)\w+\1\s*[,)])|\b(?:globals|vars|locals)\s*\(\s*\)\s*[\[.]|__builtins__|__dict__\s*\[")
_HOLE = re.compile(r"\$[\w{@*]|[\x04\x05]")   # 무엇이 될지 모르는 값. \x05: 따옴표 안에서 돌린 명령의 결과, \x04: 이 명령이 스크립트에 넘긴 모르는 값
PICTURES = {b"\x89PNG", b"\xff\xd8\xff\xe0", b"\xff\xd8\xff\xe1", b"%PDF", b"RIFF"}   # 이름만 나온 그림·문서는 앞만 본다
COMPILERS = {"swiftc", "clang", "clang++", "cc", "gcc", "g++", "c++", "rustc", "go"}   # -o 뒤가 묶어 만들 프로그램이다
_NEXT = re.compile(r"""[\\'"$`;|&\n(#{]""")
_ANSI = re.compile(r"'((?:\\.|[^'\\])*)'", re.S)


def _said(text, lang):
    """셸도 파이썬도 아닌 코드 글(node·perl·ruby·swift …)이 글자로 적어 시키는 명령들. 끼워 넣은 값은 모르는 값으로 남긴다."""
    out = re.findall(r"`((?:\\.|[^`\\\n])*)`", text) if lang in ("perl", "ruby") else []
    for m in _CALL.finditer(text):
        if lang not in ("perl", "ruby") and not re.match(r"\w+\s*(?:[(=]|`)", m[0]):   # 글 속의 spawn "…"
            continue
        s = re.sub(r"[$#]\{[^{}]*\}", "$_any", next(x for x in m.groups() if x))
        more = re.match(r"\s*,\s*\[([^\]]*)\]", text[m.end():])
        out.append(s if not more else " ".join('"%s"' % re.sub(r"[$#]\{[^{}]*\}", "$_any", x) for x in [s] + ["".join(y) for y in re.findall(_STR, more[1])]))
    return out


def _lang(p):
    """파일 이름으로 본 말. 끝 이름이 없으면 셸 스크립트일 수 있다."""
    end = os.path.splitext(p)[1][1:].lower()
    return _LANG.get(end, "other" if end else "shell")


def _remark(s, i):
    """s[i] 의 # 이 주석의 시작인가(따옴표 밖일 때)."""
    return not i or s[i - 1] in " \t\n;&|" or s[i - 1] in "()" and s[i + 1:i + 2] in ("", " ", "\t", "\n")


def _close(s, i):
    """s[i:] 에서 $( 를 닫는 괄호의 자리. 없으면 -1"""
    n, q = 1, False
    while i < len(s):
        c = s[i]
        if c == "\\":
            i += 1
        elif c == "'" and not q or c == "#" and not q and _remark(s, i):
            i = s.find("'" if c == "'" else "\n", i + 1)
            if i < 0:
                return -1
        elif c == '"':
            q = not q
        elif s.startswith("$(", i) and q:
            i = _close(s, i + 2)
            if i < 0:
                return -1
        elif c == "(" and not q:
            n += 1
        elif c == ")" and not q:
            n -= 1
            if not n:
                return i
        i += 1
    return -1


def _inside(line, deep=0):
    """"…$(명령)…" 처럼 따옴표 안에서 도는 명령과 `명령` 을 그 줄 앞으로 꺼내 다른 명령처럼 보게 한다. 결과는 모르는 값(\\x05)이다.
    주석은 뺀다(속의 ' 하나가 뒤 명령을 통째로 가린다). 셈 $(( )) 는 0 으로, $'…' 는 보통 따옴표로 바꾼다."""
    out, start, i, q = [], 0, 0, False   # start: 지금 명령이 시작한 자리
    while True:
        m = _NEXT.search(line, i)
        if not m:
            return "".join(out) + line[i:]
        out.append(line[i:m.start()])
        i, c, end = m.end(), m[0], -1
        if c == "\\":
            out.append(line[i - 1:i + 1])
            i += 1
            continue
        if c == "#" and not q and _remark(line, i - 1):
            i = line.find("\n", i)
            if i < 0:
                return "".join(out)
            continue
        if c == "'" and not q:
            j = line.find("'", i)
            if j >= 0:
                out.append(line[i - 1:j + 1])
                i = j + 1
                continue
        elif c == '"':
            q = not q
        elif c == "`":
            end = next((x.start() for x in re.finditer(r"(?<!\\)`", line[i:])), -1)
            end, body = end + i if end >= 0 else -1, i
        elif c == "$" and line.startswith("((", i):
            j = _close(line, i + 1)
            if j > 0 and line[j - 1] == ")" and not re.search(r"\$\(|`", line[i:j]):
                out.append("0")
                i = j + 1
                continue
        elif c == "$" and not q and line.startswith("'", i):
            m = _ANSI.match(line, i)
            if m:
                out.append("\x05" if re.search(r"\\[^nrt\\'\"]", m[1]) else shlex.quote(re.sub(r"\\(.)", lambda x: {"n": "\n", "t": "\t", "r": "\r"}.get(x[1], x[1]), m[1])))
                i = m.end()
                continue
        elif c == "$" and q and line[i:i + 1] == "(":
            end, body = _close(line, i + 1), i + 1
        if end >= 0 and deep < 5:
            out.insert(start, "\n( " + _inside(line[body:end], deep + 1) + " )\n")
            start += 1
            out.append("\x05")
            i = end + 1
            continue
        out.append(c)
        if not q and (c in ";|&\n(" or c == "{" and re.fullmatch(r"(?:.*[\s)])?\{\s", line[max(0, i - 2):i + 1], re.S)):   # f(){ 의 속은 { 뒤부터다. 그 앞에 꺼내 두면 함수를 못 알아본다
            start = len(out)


def _pwd(text):
    """$(cd X && pwd) 는 X, $(pwd) 는 지금 폴더다."""
    text = re.sub(r"\$\(\s*pwd(?:\s+-P)?\s*\)|`pwd`", "$PWD", text)
    return re.sub(r"\$\(\s*cd\s+(?:--\s+)?([\"']?)([^\"'`;&|()<>\n]+?)\1\s*(?:>\s*/dev/null\s*(?:2>&1\s*)?)?&&\s*pwd(?:\s+-P)?\s*\)", lambda m: m[2], text)


def _zero(text, d):
    """셸 스크립트 글에서 제 폴더를 뜻하는 말($(dirname "$0") · ${0%/*} · ${0:A:h})을 그 자리로 바꾼다."""
    text = re.sub(r"\$\{0(?::[aAP])?((?::h)+)\}|\$0(?::[aAP])?((?::h)+)", lambda m: d + "/.." * (len(m[1] or m[2]) // 2 - 1), text)
    return _pwd(re.sub(r"\$\(\s*dirname\s+(?:--\s+)?[\"']?\$\{?(?:0|BASH_SOURCE(?:\[0\])?)\}?[\"']?\s*\)|\$\{(?:0|BASH_SOURCE(?:\[0\])?)%/\*\}", lambda _: d, text))


def _ours(p):
    """plop 의 화면 찍기·웹 보기 도구(창 조회용 osascript·웹 click 이 들어 있다)나 시험을 글자까지 그대로 베낀 것인가."""
    d, f = os.path.split(os.path.realpath(p))
    mine = os.path.join(HERE, os.path.basename(d), f)
    if os.path.basename(d) != "tests" and (os.path.basename(d), f) != ("tools", "appshot.mjs"):
        return False
    with suppress(OSError):
        if filecmp.cmp(os.path.join(d, f), mine, shallow=False):
            return True
    import permissions
    return permissions.kept(os.path.join(d, f), os.path.basename(d) + "/" + f)


def _bare(w):
    """; | & < > ( ) 줄바꿈으로만 된 낱말"""
    return bool(w) and not w.strip(";|&<>()\n")


LATER = ["받을값%d" % i for i in range(1, 10)]
_BACK = ("run", "prev", "head", "lead", "wrap", "test", "calls", "nest", "argv", "deep", "loose", "code_text")   # 끼운 몸통이 끝나면 되돌리는 것
_OWN = ("names", "alts", "packs", "here", "back", "lost", "ways")   # 다른 셸에서 돈 것이면 이것도
_MANY = re.compile(r"\$(?:\{([@*]|\w+)(?:\[[@*]\])?(?::(\d+))?\}|([@*]|[A-Za-z_]\w*))")   # 여러 낱말로 펼쳐질 수 있는 것
_VAR = re.compile(r"\$(?:\{(\w+)(?::?-([^{}$`]*))?\}|(\d|[A-Za-z_]\w*))")
_PUT = re.compile(r"(\w+)(\[[^\]]*\])?(\+?)=", re.S)


class _Walk:
    """명령을 돌리지 않고 낱말대로 따라가며, 돌리는 스크립트 파일의 글(out)을 모으고 속을 못 본 것이 있나(dark)를 가린다.

    변수·묶음·받은 값($1)과 옮긴 폴더를 따라간다. 함수, <<'끝' 으로 적은 스크립트, 있는 셸 스크립트, 글로 준 명령(eval·bash -c)은 부르는 자리에 몸통을 끼워 같은 눈으로 본다.
    있는 스크립트는 세 겹까지 보고, 그 속의 모르는 값은 묻지 않는다."""

    def __init__(self, cmd, wd, was=None):
        self.cmd, self.wd = cmd, wd
        self.here = was if was and os.path.isdir(was) else wd or os.getcwd()
        self.ways = []   # 옮긴 폴더가 몇 가지로 갈리면 그 모두
        self.back = (self.here, False, [])
        self.names = {"HOME": os.path.expanduser("~"), "PWD": self.here, "TMPDIR": os.environ.get("TMPDIR", "/tmp")}   # 이 명령 안에서 정한 변수
        self.fresh, self.alts, self.packs = {}, {}, {}   # 아직 정하는 중인 것(X=1 명령 꼴이면 버린다) · 값이 몇 가지로 갈리는 변수(모두 글자로 적힌 것) · 묶음(X=(a b))
        self.out, self.dark, self.seen, self.left, self.room = [], False, set(), BIG, ROOM
        self.notes, self.funcs, self.made, self.ran = [], {}, {}, set()   # 그대로 준 글(받는 프로그램, 적을 파일, 덧붙이나, 글) · 함수 몸통 · 이 명령이 적은 파일 → (글, 그때 폴더) · 그 가운데 부른 것
        self.turns, self.kept, self.calls, self.argv = [], [], [], None   # 끼운 몸통마다 (받은 값, 제 셸인가, 겹, 폴더, 앞에 붙은 변수) · 되돌릴 것 · 열린 괄호 · 받은 값(모르면 None)
        self.wrote, self.put, self.built = [], [], set()   # 이 명령이 적어 넣는 파일 · 다른 데서 가져와 담는 자리 · 묶어 만든 프로그램(적힌 글 그대로)
        self.gits, self.first = 0, _lead(cmd)   # 지금까지 나온 git 의 수 · 그 가운데 앞에서 믿을 수 있는 것
        self.run, self.still, self.lost, self.osa = True, True, False, False   # 돌릴 것의 자리인가 · 아직 아무것도 만들지 않았나 · 옮긴 폴더를 모르나 · 명령에 나오는 파일을 모두 읽나
        self.prev = self.head = self.lead = self.wrap = ""   # 앞 낱말 · 지금 명령의 프로그램 · 그 앞에서 파일을 받아 돌리는 것(bash·python3 …) · 다른 프로그램을 감싸 돌리는 것(timeout·xargs …)
        self.deep = self.nest = self.k = self.pipe = 0   # 있는 스크립트 속 몇 겹인가 · if·반복문 몇 겹인가 · 지금 낱말 · 지금 파이프의 첫 낱말
        self.test = self.calm = None   # [[ ]] 안이면 그때의 괄호 깊이
        self.loose = self.code_text = False   # 함수 몸통 안인가(갈래 안에서 불렸을 수 있다) · 셸이 아닌 글 속인가
        self.fed = False   # 읽은 글이 돌리는 것에 흘러갈 수 있나
        self.lines = []
        self.words = self.take(cmd) + ["\n"]
        while self.k < len(self.words):
            self.step(self.words[self.k])
            self.k += 1
            if self.k == len(self.words):
                self.rest()
        if re.search(r"\b(?:python[\d.]*|node|ruby|perl)\b", cmd):
            self.dark = self.named("\n".join(self.lines)) or self.dark

    # ---------- 글을 낱말로
    def body(self, text, lang, argv=()):
        """적거나 준 글(<<'끝')이 시키는 것의 낱말들. 시키는 것이 없으면 [], 다 알아볼 수 없으면 글의 낱말 그대로(모르는 값이 돌릴 자리에 오면 묻는다)."""
        if lang == "shell":
            return self.take(text)
        if lang == "python":
            import pylook
            s = pylook.read(text, [pylook.UNK if _HOLE.search(x) else x for x in argv or ()])
            said = self.take("\n".join(x for x in s.runs if x != pylook.UNK).replace(pylook.ANY, "X")) if s else []
            if s and not s.hidden and pylook.UNK not in s.runs and not _GETATTR.search(text) and all(pylook._RUN.fullmatch(n) or not _RUNS[lang].fullmatch(n) for n, _ in s.made):
                return said
            return said + ["\n"] + self.take(text, True)
        return self.take("\n".join(_said(text, lang))) + ["\n"] + self.take(text, True) if lang not in _RUNS or _RUNS[lang].search(text) else []

    def take(self, text, code=False):
        """글을 낱말로. code: 셸이 아닌 글이라 ` 와 # 을 셸처럼 읽지 않는다."""
        def note(m):
            by = (_PIPED.match(m[5]) or m)[1] if m[1] == "cat" else m[1]
            to = by == "cat" and (_TEE.search(m[5]) or _TO.search(m[2] + " " + re.split(r"\||;|&&", m[5])[0]))
            self.notes.append((by, re.sub("[\"']", "", to[1]) if to else "|" * ("|" in m[5]), ">>" in m[2] + m[5], m[6]))
            return m[0][:m.start(6) - m.start()] + "\x02%d\n" % (len(self.notes) - 1)
        line, at = _pwd(re.sub(r"[\x01-\x07]", "", text.replace("\\\n", " "))), 0
        while True:   # 앞에 있는 것부터: 파이썬 글 속에 글자로 적힌 git commit <<'끝' 을 진짜로 보고 그 글을 잘라 내지 않게
            talk, said = _TALK.search(line, at), _NOTE.search(line, at)
            m = min((x for x in (talk, said) if x), key=lambda x: x.start(), default=None)
            if not m:
                break
            put = m[1] + m[4] if m is talk else note(m)
            line, at = line[:m.start()] + put + line[m.end():], m.start() + (len(m[1]) if m is talk else len(put))
        line = _WHICH.sub(r"\1", line)
        line = re.sub(r"\$\(\s*mktemp\b[^()$`]*\)", "/tmp/방금만든빈폴더", line)
        line = re.sub(r"\bfor\s*\(\(\s*(\w+)[^;\n]*;[^;\n]*;[^;\n]*?\)\)", r"for \1 in $_any", line)   # for ((i=0; i<n; i++))
        line = re.sub(r"(^|[;&|{\n]|\b(?:if|while|until|then|do|else)\b|!)(\s*)\(\((?!.*\$\()(?:[^()\n]|\([^()\n]*\))*\)\)", r"\1\2:", line)   # (( a < b ))
        line = re.sub(r"\$\{\([^()\n]*\)", "\x05{", re.sub(r"\$(?:\{=(\w+)\}|=(\w+))", lambda m: "${%s}" % (m[1] or m[2]), line))   # zsh: ${=X} 는 빈칸으로 나눈 X, ${(…)X} 는 모르는 값
        line = line if code else _inside(line)
        # 홑따옴표 안의 $ 와 앞에 역슬래시가 붙은 $ 는 펼치지 않는 $ 라 표시해 둔다
        line = re.sub(r"""\\\$|\\.|"(?:\\.|[^"\\])*"|'[^']*'""", lambda m: m[0].replace("$", "\x01") if m[0][0] == "'" else m[0].replace("\\$", "\x01"), line, flags=re.S)
        if line.count("for") <= 50:   # 더 많으면 펼치지 않고, 남은 변수를 모르는 것으로 본다
            for _ in range(3 if line.count("for") > 1 else 1):   # 겹친 for 는 안쪽부터
                line = re.sub(r"\bfor\s+(\w+)\s+in\s+([\w./:@%+,~ -]+)[;\n]\s*do\b((?:(?!\bfor\s+\w+\s+in\b).)*?)\bdone\b", _unroll, line, flags=re.S)
            line = re.sub(r"\bfor\s+(\w+)\s+in\s+([\w./:@%+,~*?\"' -]+)[;\n]\s*do\b(.*?)\bdone\b", _known, line, flags=re.S)
        line = _WHICH.sub(r"\1", line)   # for sh in bash zsh; do p=$(command -v $sh)
        try:
            lex = shlex.shlex(line, posix=True, punctuation_chars=";|&<>()\n")   # 줄바꿈도 새 명령의 시작
            lex.whitespace_split, lex.commenters, lex.whitespace = True, "", " \t\r"
            words = list(lex)
        except ValueError:
            words = [w.strip("'\"") for w in re.findall(r"[;|&<>()\n]+|[^\s;|&<>()]+", line)]
        self.dark = self.dark or bool(GITENV.search(line) and re.search(r"\bgit\b", line))
        # osa: osascript 를 쓰거나, 파일을 bash·python 에 흘려 넣어 돌릴 때
        self.osa = self.osa or any(os.path.basename(w) == "osascript" for w in words) or "\x02" in line and bool(re.search(r"\}\s*>>?\s*[^\s&;|<>()]", line)) or bool(re.search(r"\|\s*(?:\S*/)?(?:bash|sh|zsh|python3?|node|ruby|perl)(?:\s+-)?\s*(?:$|[\n;&|)])|\b(?:bash|sh|zsh|source|python3?|node|ruby|perl)\s+(?:-\S+\s+)*<\(", line))
        self.fed = self.fed or bool(_FED.search(line))
        self.lines.append(line)
        if code:   # 적힌 파일은 그대로 읽어 보되, 셸 변수처럼 생긴 글은 묻지 않는다
            self.turns.append((None, True, 1, None, {}, True))
            words = ["\x06%d" % (len(self.turns) - 1), *words, "\n", "\x07"]
        return words

    # ---------- 값
    def fill(self, w):
        def one(m):
            a = m[1] or m[3]
            if a.isdigit() and a != "0" and self.argv is not None:
                got = self.argv[int(a) - 1] if int(a) <= len(self.argv) else ""
            else:
                got = self.names.get(a)
            return m[0] if got is None or got == "$" + a and m[2] is not None else "${%s}" % a if got == "$" + a else got or m[2] or ""
        w = _VAR.sub(one, w)
        return re.sub(r"\$(?:[@*]|\{[@*]\})", lambda _: " ".join(self.argv), w) if self.argv is not None else w

    def forms(self, w):
        """값이 갈리는 변수가 든 낱말이 될 수 있는 글 모두. 하나라도 모르면 []."""
        got = [w]
        for a in dict.fromkeys(x or y for x, y in re.findall(r"\$(?:\{(\w+)\}|(\w+))", w)):
            if a not in self.alts:
                return []
            got = [re.sub(r"\$(?:\{" + a + r"\}|" + a + r"\b)", lambda _: v, x) for x in got for v in self.alts[a]]
            if len(got) > MANY:
                return []
        return [] if any(_HOLE.search(x) for x in got) else got

    def spread(self, w):
        """"$@" · "${묶음[@]}" · $묶음 이 펼쳐지는 낱말들. 그런 것이 아니거나 모르면 None"""
        m = _MANY.fullmatch(w)
        a = m and (m[1] or m[3])
        got = None if not m else self.argv if a in ("@", "*") else self.packs.get(a)
        return got if got is None or not m[2] else got[max(0, int(m[2]) - (a in ("@", "*"))):]

    def give(self, w):
        """받은 값으로 넘길 낱말: 그 자리의 변수를 풀어 적는다. 모르는 것은 \\x04(스크립트 속에서 넘긴 것이면 \\x05)"""
        w = self.fill(w)
        if not _HOLE.search(w) and "{}" not in w:
            return w
        ways = self.forms(w) if "{}" not in w else []
        if not ways:
            return "\x05" if self.deep else "\x04"
        self.alts["_a%d" % len(self.alts)] = ways
        return "${_a%d}" % (len(self.alts) - 1)

    def shut(self, j):
        """괄호가 열린 j 에서 그것을 닫는 낱말의 자리"""
        n = 0
        while j + 1 < len(self.words) and self.words[j + 1] != "\x07":
            if _bare(self.words[j]):
                n += self.words[j].count("(") - self.words[j].count(")")
                if n <= 0:
                    break
            j += 1
        return j

    def args(self, j):
        """j 부터 이 명령이 받는 낱말들(어디까지인지 모르면 None)과 끝 자리"""
        out = []
        while j < len(self.words) and self.words[j][:1] not in ("\x02", "\x06", "\x07"):
            w = self.words[j]
            if not _bare(w):
                out += self.spread(w) or [] if self.spread(w) is not None else [self.give(w)]
            elif w in _INTO:   # 다시 보내기: 받을 파일까지 건너뛴다
                j += 1
            elif w[0] == "(" and self.words[j - 1].endswith("$") and out:
                j = self.shut(j)
                out[-1] = "\x05" if self.deep else "\x04"
                if self.words[j:j + 1] and self.words[j].strip("()"):
                    return out, j + 1
            else:
                return None if "(" in w else out, j
            j += 1
        return out, j

    def wide(self, vals):
        """{a,b} 와 * 를 지금 있는 것으로 펼친 이름들. 모르면 None"""
        for _ in range(3):
            vals = [y for x in vals for m in [re.search(r"\{([^{}]*,[^{}]*)\}", x)] for y in ([x[:m.start()] + z + x[m.end():] for z in m[1].split(",")] if m else [x])]
        out = []
        for x in vals:
            for y in self.forms(x) or [x]:
                if re.search(r"[$`{}\x04\x05]", y):
                    return None
                if not re.search(r"[*?\[]", y):
                    out.append(y)
                    continue
                for d in self.ways or [self.here]:
                    far = os.path.join(d, os.path.expanduser(y))
                    root = os.path.dirname(re.split(r"[*?\[]", far)[0])
                    try:
                        new = [p for p in self.wrote if _HOLE.search(p) or fnmatch.fnmatch(p, far)]   # 방금 적은 것은 글을 아는 것만
                        if self.lost or not (self.still and self.nest < 2 or self.quiet()) or any(p not in self.made for p in new) or any((x + "/").startswith(root + "/") or (root + "/").startswith(x + "/") for x in self.put):
                            return None
                        out += glob.glob(far)[:MANY + 1] + new
                    except re.error:   # [::-1] 같은 글
                        return None
        return out if len(out) <= MANY else None

    def listing(self, i, j):
        """낱말 i~j 의 ls·grep -l·echo 가 내놓을 이름들. 뒤에서 거르면 실제보다 많다. 모르면 None"""
        parts, k = [[]], i
        while k < j:
            w = self.words[k]
            if w == "|":
                parts.append([])
            elif w == ">" and self.words[k + 1:k + 2] == ["/dev/null"]:
                k += 1
            elif _bare(w):
                return None
            else:
                got = self.spread(w)
                parts[-1] += [self.fill(w)] if got is None else got
            k += 1
        first = [*itertools.dropwhile(lambda x: x in ("do", "then", "else", "{", "!", "time"), (x for x in parts[0] if x != "2"))] or [""]
        opts, names = [x for x in first[1:] if x[:1] == "-"], [x for x in first[1:] if x[:1] != "-"]
        if any(not p or p[0] not in ("grep", "egrep", "sort", "head", "tail", "uniq", "cat") and p != ["tr", "\\n", " "] or any(re.match(r"-\w*o", x) for x in p[1:]) for p in parts[1:]):
            return None
        if first[0] in ("which", "find") and not any(x in ("-exec", "-execdir", "-ok") for x in first):
            names = [b for a, b in zip(first, first[1:]) if a == "-name"] if first[0] == "find" else names
            return self.same(names)
        if first[0] == "grep" and any(re.match(r"-\w*l|--files-with", x) for x in opts) and not any(re.match(r"-\w*[rRo]|--(?:incl|excl|rec|dereference)", x) for x in opts):
            names = names[1:]
        elif first[0] not in ("ls", "echo"):
            return None
        got = self.wide(names or ["."] * (first[0] == "ls"))
        got = got or self.same(names) or got
        if got is None or first[0] != "ls" or "-d" in opts:
            return got
        if self.ways:
            return None
        return [y for x in got for p in [os.path.join(self.here, os.path.expanduser(x))] for y in (sorted(os.listdir(p))[:MANY] if os.path.isdir(p) else [x])]

    def same(self, names):
        """어느 자리의 것이든 python3 는 python3 다."""
        got = [_VER.sub(r"\1", devkit.name(x).rstrip("*")) for x in names]
        return got if got and all(x in RUNNERS for x in got) else None

    def quiet(self):
        """이 명령이 읽기만 하는가(만드는 것이 없으면 지금 본 파일·저장소가 돌 때도 그대로다)."""
        if self.calm is None:
            import permissions
            self.calm = not self.deep and permmode.effective() == "super" and permissions.readonly(self.cmd)
        return self.calm

    def unknown(self, a):
        self.names[a] = "$" + a
        self.alts.pop(a, None)
        self.packs.pop(a, None)

    def keep(self):
        for a, v in self.fresh.items():
            got = self.listing(self.k + 1, self.shut(self.k)) if v == "$" and self.words[self.k:self.k + 1] and self.words[self.k][:1] == "(" else None
            if got is not None:   # X=$(ls a*) 는 이름들의 묶음
                self.unknown(a)
                self.packs[a] = got
                if len(got) <= 60:
                    self.alts[a] = got or ["/dev/null"]
            elif v.endswith("$") or "`" in v or a in self.packs:   # 명령의 결과($( ))는 모르는 것
                self.unknown(a)
            elif self.names.get(a, v) == v:
                self.names[a] = v
            else:
                if self.names[a] != "$" + a:
                    self.alts[a] = [self.names[a]]
                if a in self.alts:
                    self.alts[a] = [*dict.fromkeys(self.alts[a] + [v])]
                    if len(self.alts[a]) > 60:
                        del self.alts[a]
                self.names[a] = "$" + a
        self.fresh.clear()

    def pack(self, a, more):
        """X=( … ) 와 X+=( … ). 안의 낱말은 돌리는 것이 아니다. 속의 $( ) 만 명령으로 남긴다."""
        j, end, vals, inner = self.k + 2, self.shut(self.k + 1), [], []
        while j < end:
            w = self.words[j]
            if _bare(w):
                if w[0] == "(" and self.words[j - 1].endswith("$"):
                    shut = self.shut(j)
                    got = self.listing(j + 1, shut) if self.words[j - 1] == "$" else None
                    vals[-1:] = ["\x05"] if got is None else got
                    inner += ["\n", "("] + self.words[j + 1:shut] + [")", "\n"]
                    j = shut
            else:
                got = self.spread(w)
                got = [self.give(w)] if got is None else got
                vals += got if "".join(got)[:1] in ("\x04", "\x05") else self.wide(got) or got
            j += 1
        old = self.packs.get(a) if more else [] if self.nest < 1 or a not in self.packs and a not in self.names else self.packs[a] + ["\n"] if a in self.packs else None
        tail = self.words[end].lstrip(")") if end < len(self.words) else ""
        self.words[self.k:end + 1] = [""] + inner + [tail] * bool(tail)
        self.fresh.pop(a, None)
        self.unknown(a)
        if old is not None:
            self.packs[a] = old + vals

    def loop(self, j):
        """for X in 값들: 될 수 있는 값을 모두 적어 둔다."""
        a, vals = self.words[j], []
        if self.words[j + 1:j + 2] == ["in"]:
            j += 2
            while j < len(self.words):
                w = self.words[j]
                if _bare(w):
                    if w[0] != "(" or not self.words[j - 1].endswith("$"):
                        break
                    shut = self.shut(j)
                    got = self.listing(j + 1, shut) if self.words[j - 1] == "$" else None
                    vals[-1:] = ["\x05"] if got is None else got
                    j = shut
                    if self.words[j:j + 1] and self.words[j].strip("()"):
                        break
                else:
                    got = self.spread(w)
                    x = self.fill(w)
                    vals += got if got is not None else [z for y in self.forms(x) or [x] for z in y.split() + [y] * bool(self.find(y))] if re.fullmatch(r"\$\{?\w+\}?", w) else [x]
                j += 1
        else:
            vals = ["\x05"] if self.argv is None else self.argv
        old = self.alts.get(a) or [self.names.get(a)] * (self.names.get(a, "$" + a) != "$" + a)
        got = self.wide(vals)
        self.unknown(a)
        if got is not None:
            self.alts[a] = [*dict.fromkeys(old + (got or ["/dev/null"]))]

    # ---------- 몸통 끼우기
    def enter(self, words, argv=None, own=True, deep=0, here=None, at=None):
        """몸통 낱말을 at 자리(없으면 바로 다음)에 끼운다. own: 다른 셸에서 도는 것이라 그 안의 변수와 폴더가 밖에 남지 않는다."""
        self.room -= len(words)
        if self.room < 0 or len(self.kept) > 12:
            self.dark = True
            return
        if argv is not None and "shift" in words and {"while", "until"} & set(words):   # 돌면서 하나씩 꺼내 쓰는 값
            argv = None
        self.turns.append((argv, own, deep, here, dict(self.fresh) if own else {}, False))
        at = self.k + 1 if at is None else at
        self.words[at:at] = ["\x06%d" % (len(self.turns) - 1), *words, "\n", "\x07"]

    def rest(self):
        """부르지 않은 함수와 적기만 한 스크립트도 한 번 본다. 받을 값($1)은 돌릴 때 다시 보니, 다른 데 나오지 않는 이름이면 묻지 않는다."""
        self.k -= 1
        for f, bodies in self.funcs.items():
            for b, deep in bodies if f not in self.ran else ():
                self.enter(b, None if len(re.findall(r"(?<![\w-])" + re.escape(f) + r"(?![\w-])", self.cmd)) > 1 else LATER, deep=deep)
        for p, (text, here) in self.made.items():
            name = os.path.basename(p)
            if p not in self.ran and (_lang(p) != "data" or self.cmd.count(name) > 1):
                rest = re.sub(r"(?:>>?\s*|\btee\s+(?:-a\s+)?|\b(?:chmod|cat|ls|wc|head|tail|stat|(?:ba|z)?sh\s+-n)\b[^\n;&|<>]*?)[\"']?[^\s;&|<>\"']*" + re.escape(name), "", self.cmd.replace("\\\n", " ").replace(text, ""))
                self.enter(self.body(_zero(text, os.path.dirname(p)), _lang(p)), None if name in rest else LATER, here=here)
        self.ran.update(self.funcs, self.made)
        self.k += 1

    def outer(self):
        """지금 자리가 { … } > 파일 의 속이면 그 파일"""
        n = 0
        for j in range(self.k, len(self.words) - 2):
            n += (self.words[j] == "{") - (self.words[j] == "}")
            if n < 0:
                return self.words[j + 2] if self.words[j + 1] in (">", ">>") else ""
        return ""

    def mark(self, w):
        """끼운 몸통의 처음(\\x06번호)과 끝(\\x07), 그대로 준 글(\\x02번호)."""
        self.keep()
        if w == "\x07":
            self.__dict__.update(self.kept.pop())
        elif w[0] == "\x06":
            argv, own, deep, here, env, code = self.turns[int(w[1:])]
            self.kept.append({a: dict(v) if isinstance(v, dict) else v for a in _BACK + _OWN * own for v in [getattr(self, a)]})
            self.argv, self.calls, self.run, self.nest, self.test, self.prev, self.head, self.lead, self.wrap = argv, [], True, 0, None, "", "", "", ""
            self.loose, self.code_text = not own, code
            self.deep += deep
            self.here = here or self.here
            for a, v in env.items():
                self.unknown(a)
                self.names[a] = v
        else:
            by, to, more, text = self.notes[int(w[1:])]
            if by == "cat" and not to:
                to = self.outer()
                more = more or bool(to)
            if to.strip("|"):
                p = self.path(self.fill(to))
                self.made[p] = (self.made.get(p, ("",))[0] * more + text, self.here)
                self.ran.discard(p)
            elif by != "cat" or to or any(_RUNS_ANY.search(x) for x in self.lines):   # 보여 주기만 하는 글은 넘어간다
                self.enter(self.body(text, {"cat": "shell", "node": "js", "python3": "python"}.get(by, by)))
                self.still = self.still and by == "cat"

    # ---------- 파일
    def path(self, w):
        return w if _HOLE.search(w) else os.path.normpath(os.path.join(self.here, os.path.expanduser(w)))

    def find(self, w, *more):
        return next((x for x in (os.path.join(b, os.path.expanduser(w)) for b in (self.here, *self.ways, self.wd or self.here, *more)) if os.path.isfile(x)), "")

    def read(self, p, at, argv=None, own=True, to=None):
        """파일 하나를 읽어 out 에 더한다. → 속을 다 못 봤나"""
        key = (p, *(argv or ()))
        if p in self.seen and (not argv or key in self.seen):
            return False
        again = p in self.seen
        if not again and _ours(p):   # plop 자체 화면 찍기·웹 보기 도구와, 원본 그대로인 plop 시험은 외부 전송 스크립트가 아니다
            return False
        self.seen.update((p, key))
        if len(self.seen) > FILES * 2:
            return True
        try:
            with open(p, "rb") as f:
                b = f.read((BIG if again else self.left) + 1)
        except OSError:
            return at
        if b[:4] in MACHO:   # 묶인 프로그램은 스크립트가 아니다. 그림·PDF 앞머리는 믿지 않는다(GIF89a=1 로 시작하는 셸 스크립트도 돈다)
            return False
        if not at and (b[:4] in PICTURES or b[4:8] == b"ftyp"):
            b = b[:4000]
        text, miss = b.replace(b"\0", b"").decode("utf-8", "replace"), False
        if not again:
            miss = (b[:4] == b"Fasd" or len(b) > self.left) and (at or self.osa)   # 묶인 스크립트(.scpt)이거나 끝까지 못 읽음
            self.left = max(0, self.left - len(b))
            self.out.append(text)
        shell = p.endswith((".sh", ".command")) or bool(re.match(r"#!.*\b(?:ba|z)?sh\b", text))
        if at and self.deep < 3 and not shell:
            miss = self.named(text, os.path.dirname(p)) or miss
        if at and self.deep < 3 and shell and len(text) < LONG:
            self.enter(self.take(_zero(text, os.path.dirname(os.path.realpath(p)))), argv, own, 1, at=to)
        return miss

    def named(self, text, *more):
        """다른 것을 돌리는 코드에 이름이 적힌 스크립트(있는 것만)도 읽는다. → 속을 다 못 봤나"""
        miss = False
        for x in list(dict.fromkeys(_SCRIPT_NAME.findall(text)))[:40] if _CODE_RUNS.search(text) else []:
            p = self.find(x, *more)
            miss = bool(p) and self.read(p, True) or miss
        return miss

    # ---------- 낱말 하나씩
    def cut(self, w):
        """; | & ( ) < > 줄바꿈: 명령이 끝나거나 갈라지는 자리"""
        self.keep()
        if self.prev == "cd":   # cd 만 적으면 집으로
            self.go("~")
        if self.run and self.lead and self.wrap == "xargs":   # … | xargs python3 : 앞에서 흘려준 이름들을 돌린다
            self.poured()
        self.lead = self.wrap = ""
        self.head = self.head if w in _INTO else ""
        if re.search(r"[;\n&]|\|\|", w) and w not in _INTO:
            self.pipe = self.k + 1
        if w in (">", ">>", ">|", "&>"):
            self.wrote.append(self.path(self.fill((self.words[self.k + 1:self.k + 2] or ["$?"])[0])))
        arg = not self.run and self.prev != "in"   # 돌릴 자리가 아닌 데서 열린 괄호. 닫은 뒤에도 돌릴 자리가 아니다(case 갈래의 a) 와 f ( ) 는 뒤가 명령이다)
        shut = False
        for ch in w:
            if ch == "(":
                self.calls = self.calls + [(arg, self.here, self.lost, self.ways, self.pipe)]
                self.pipe = self.k + 1
            elif ch == ")":
                shut, self.here, self.lost, self.ways, self.pipe = self.calls[-1] if self.calls else (False, self.here, self.lost, self.ways, self.pipe)   # 괄호 안의 cd 는 밖에 남지 않는다
                self.calls = self.calls[:-1]
        self.stand()
        if not w.strip("("):
            self.run = not arg or self.prev.endswith("$")   # 함수 호출 괄호 foo("a.db") 는 서브셸이 아니다(명령 자리나 $(...) 만)
        elif not w.strip(")"):
            self.run = not shut or not self.prev.strip("(")
        else:   # 적어 넣을 파일과 읽기만 하는 도구에 준 글은 돌리는 것이 아니다
            self.run = w not in (">", ">>", ">&", "&>", ">|", "<<") and not (w == "(<" and self.words[self.k - 1].endswith("$")) and not (w in ("<", "<<<") and (self.head in ("read", "wc", "shasum", "md5", "cksum") or (self.head in PLAIN or self.prev in ("done", "fi", "esac", "}")) and not self.fed))
        self.prev = w

    def poured(self):
        """xargs 가 앞에서 받은 이름들을 돌린다. 무엇인지 모르면 속을 못 본 것이다."""
        end = next((j for j in range(self.k, self.pipe, -1) if self.words[j - 1] == "|"), 0)
        got = self.listing(self.pipe, end - 1) if end else None
        if got is None:
            self.dark = self.dark or not self.deep
        for x in got or ():
            p = self.find(x)
            self.dark = bool(p) and self.read(p, True) or self.dark

    def more(self):
        """xargs 가 뒤에 이름을 더 붙이나(-I 면 정한 자리에만 넣는다)."""
        return self.wrap == "xargs" and not any(x[:2] == "-I" for x in itertools.takewhile(lambda x: not _bare(x), reversed(self.words[:self.k])))

    def go(self, w, lost=False, ways=()):
        """폴더를 옮긴다. 모르는 폴더에서 그 아래로 가면 여전히 모른다. ways: w 가 될 수 있는 것 모두"""
        was = (self.here, self.lost, self.ways)
        if w == "-":
            self.here, self.lost, self.ways = self.back
        else:
            to = [*dict.fromkeys(os.path.normpath(os.path.join(d, os.path.expanduser(x))) for d in self.ways or [self.here] for x in ways or [w])]
            self.lost = lost or len(to) > MANY or self.lost and not os.path.isabs(os.path.expanduser(w))
            self.here, self.ways = to[0], to * (1 < len(to) <= MANY)
        self.back = was
        self.stand()

    def stand(self):
        """$PWD 는 지금 폴더다."""
        self.names["PWD"] = "$PWD" if self.lost or self.ways else self.here
        self.alts["PWD"] = [] if self.lost else self.ways

    def define(self):
        """f(){ … } · function f { … }: 몸통을 떼어 두었다가 부르는 자리에서 본다."""
        j = self.k + (self.words[self.k] == "function")
        b = next((i for i in range(j + 1, min(j + 4, len(self.words))) if self.words[i].strip("()\n")), 0)
        if self.words[b:b + 1] != ["{"]:
            return False
        n, end = 0, b
        while end < len(self.words):
            n += (self.words[end] == "{") - (self.words[end] == "}")
            if not n:
                break
            end += 1
        if end == len(self.words):
            return False
        f = self.words[j]
        self.funcs[f] = (self.funcs.get(f, []) if self.nest else []) + [(self.words[b + 1:end], self.deep)]
        self.ran.discard(f)
        self.k, self.run, self.prev = end, False, "}"
        return True

    def code(self, w):
        """python3 -c '글' · perl -e '글' · bash -c '글': 글로 준 코드"""
        said = self.words[self.k + 1] if self.k + 1 < len(self.words) else ""
        self.dark = self.dark or not self.deep and bool(re.fullmatch(r"\$\{?\w+\}?|\x05", self.fill(said)))   # 글이 통째로 모르는 값
        if self.lead in SHELLS:
            given, end = self.args(self.k + 2)
            self.dark = self.dark or not self.deep and "\x05" in said
            self.enter(self.take(self.fill(said).replace("\x01", "$")), given[1:] if given is not None and not self.more() else None, at=end)
        elif self.lead.startswith("python"):
            import pylook
            s = pylook.read(self.fill(said).replace("\x01", "$"))
            self.enter(self.take("\n".join(x for x in s.runs if x != pylook.UNK).replace(pylook.ANY, "X") if s else ""), at=self.args(self.k + 2)[1])
        elif self.lead:
            self.enter(self.take("\n".join(_said(self.fill(said).replace("\x01", "$"), self.lead))), at=self.args(self.k + 2)[1])
        self.still = self.still and self.lead in SHELLS
        if self.lead not in SHELLS and "argv" in said.lower():   # perl -e 'alarm 5; exec @ARGV' python3 a.py: 뒤에 돌릴 것이 온다
            import permissions
            self.run = bool(permissions.HANDS.search(said))
        else:
            self.run = False
        self.lead, self.wrap, self.prev = "", "argv" * self.run, "code"
        self.k += 1

    def git(self):
        self.gits += 1
        opts = _gitopts([self.fill(x) for x in self.words[self.k + 1:self.k + 60]])
        holes = any(_HOLE.search(x) and not self.forms(x) for x in opts)
        if _tame(self.args(self.k + 1)[0]):   # 어느 저장소든 다른 것을 돌릴 수 없는 말
            return
        sets = [opts]
        for i, x in enumerate(opts):
            if _HOLE.search(x):
                sets = [o[:i] + [os.path.expanduser(y)] + o[i + 1:] for o in sets for y in self.forms(x) or [x]][:61]
        self.dark = self.dark or (self.lost or holes) and not self.deep or len(sets) * len(self.ways) > 60 or len(sets) > 60
        for here, opts in itertools.islice(itertools.product(self.ways or [self.here], sets), 61):
            opts = [x.replace("\x01", "$") for x in opts]
            calm = self.gits <= self.first
            if (calm, here, *opts) in self.seen:   # 앞서 믿었어도 그 뒤에 무엇을 만들었으면 다시 본다
                continue
            self.seen.add((calm, here, *opts))
            hooks, conf, lost = _git(here, opts)
            self.dark = self.dark or bool(lost) and not (lost == "none" and not self.deep and (_reads(self.cmd) or all(re.fullmatch(r"[\w./:@%+,=~ -]*", x) for x in opts) and self.quiet() or calm))
            self.out.append(conf)
            end = self.args(self.k + 1)[1]
            if self.deep < 3:   # 설정에 적힌 프로그램이 스크립트면 그 속도
                self.enter(self.take("\n".join(x.split("=", 1)[-1].lstrip("!") for x in conf.splitlines())), deep=1, at=end)
            for h in hooks:
                self.dark = self.read(h, True, to=end) or self.dark

    def step(self, w):
        k, words = self.k, self.words
        if w[:1] in ("\x02", "\x06", "\x07") and w:
            return self.mark(w)
        if self.test == len(self.calls):   # [[ a && b ]] 의 낱말은 명령이 아니다. 속의 $( ) 는 명령이다
            if w == "]]":
                self.test, self.prev = None, w
                return
            if _bare(w) and re.search(r"[;\n]", w):
                self.test = None
            elif not (w.startswith("(") and self.prev.endswith("$")):
                self.prev = w
                return
        if _bare(w):
            return self.cut(w)
        got = self.spread(w)
        if got is not None and self.room > 0:
            self.room -= len(got) + 1
            words[k:k + 1] = got
            self.k -= 1
            return
        raw, w = w, self.fill(w)
        more = self.forms(w) if _HOLE.search(w) else []
        hole = not more and bool(not self.deep and _HOLE.search(w) or "\x04" in w) and not any(raw == x or "$" in x and raw.endswith("/" + x) for x in self.built)   # 무엇이 될지 모르는 변수가 남았다
        if self.prev == "-o" and self.head in COMPILERS:
            self.built.add(raw)
        w = w.replace("\x01", "$")
        if self.prev in ("cd", "pushd") and (w[:1] != "-" or w == "-"):
            self.go(w, hole, more)
        elif self.prev == "cd":
            return
        if self.prev == "for" and re.fullmatch(r"\w+", w):
            self.loop(k)
        elif self.head == "read" and re.fullmatch(r"\w+", w):
            self.unknown(w)
        put = self.run and _PUT.match(raw)
        if put:
            if raw.endswith("=") and words[k + 1:k + 2] and words[k + 1][:1] == "(":
                return self.pack(put[1], put[3])
            if put[3] and put[1] in self.packs:
                self.packs[put[1]] = self.packs[put[1]] + [self.give(raw[put.end():])]
            elif put[2] or put[3]:   # 뒤에 이어 붙인 값은 따라가지 않는다
                self.unknown(put[1])
            else:
                self.fresh[put[1]] = self.fill(raw[put.end():])
                if not (self.nest or self.calls or self.loose or self.prev.strip(";\n")):   # 갈래도 괄호도 아닌 곳에서 새로 정하면 옛 값은 없다
                    for x in (self.names, self.alts, self.packs):
                        x.pop(put[1], None)
            self.prev = "="
            return
        if w in ("--pre", "-exec", "-execdir", "-ok") or w.startswith("--pre="):   # 다음 낱말을 돌리는 것
            self.run, self.prev, w = True, "", w[6:]
            if not w or w[0] not in "./~":
                return
        if self.run and self.head in ("export", "local", "declare", "typeset", "readonly") and w[:1] != "-":
            return
        if self.run and not self.code_text and (raw == "function" or re.fullmatch(r"\(\)\n*", "".join(words[k + 1:k + 2]))) and self.define():
            return
        if self.run and raw in self.funcs and not self.code_text:
            given, end = self.args(k + 1)
            self.ran.add(raw)
            for body, _ in self.funcs[raw]:
                self.enter(body, None if self.more() else given, False, at=end)
            self.run, self.head, self.prev = False, raw, raw
            return
        if self.run and any(" " in x for x in more) and re.fullmatch(r"\$\{?\w+\}?", raw):
            end = self.args(k + 1)[1]
            for x in more:
                self.enter([*x.split(), *words[k + 1:end]], self.argv, at=end)
            self.run = False
            return
        if self.run and more:   # 갈리는 값마다 본다. 돌리는 프로그램이 섞였으면 그 뒤도 돌릴 자리다
            other = [x for x in more if devkit.name(x) not in RUNNERS]
            given, end = self.args(k + 1)
            for x in other:
                p = self.find(x)
                self.dark = p and self.read(p, True, given, to=end) or self.dark or not self.deep and (self.lost and "/" in x or devkit.name(x) == "git" or " " in x)
            w = next((x for x in more if x not in other), more[0])
        elif self.run and raw != w and " " in w and re.fullmatch(r"\$\{?\w+\}?", raw):   # C="bash a.sh"; $C
            words[k:k + 1] = w.split()
            self.k -= 1
            return
        script = self.run and self.prev == "osascript"
        at, name = self.run, _VER.sub(r"\1", devkit.name(w))
        if at and name == "[[":
            self.test, self.prev, self.run = len(self.calls) if "]]" in words[k:k + 60] else None, w, False
            return
        if at:
            self.head = name
            self.nest = max(0, self.nest + (name in ("if", "while", "until", "for", "case", "select", "{")) - (name in ("fi", "done", "esac", "}")))
        if self.prev == "osascript" and (w.startswith("-") and len(w) > 1 or w in ("JavaScript", "AppleScript")):   # 옵션 뒤에도 돌릴 파일 자리
            self.run = w != "-e"
            self.prev = "osascript" if self.run else ""
            return
        before, self.prev = self.prev, name
        if at and name == "shift" and self.argv is not None:
            n = int(words[k + 1]) if words[k + 1:k + 2] and words[k + 1].isdigit() else 1
            self.argv = None if self.nest or before in ("&&", "||") else self.argv[n:]
        elif at and name == "set" and "--" in words[k + 1:k + 4]:
            given = self.args(words.index("--", k) + 1)[0]
            m = re.fullmatch(r"\$\{(\w+)\}", given[0]) if given and len(given) == 1 else None
            if m and m[1] in self.alts:   # set -- $줄: 갈리는 줄마다 몇째 낱말인지로 나눈다
                rows, given = [x.split() for x in self.alts[m[1]]], []
                for i in range(max(map(len, rows))):
                    self.alts["_a%d" % len(self.alts)] = [*dict.fromkeys(r[i] if i < len(r) else "" for r in rows)]
                    given.append("${_a%d}" % (len(self.alts) - 1))
            self.argv = None if before in ("&&", "||") else given
        elif at and name == "popd":
            self.go("-")
        if at and (name in RUNNERS or w.startswith("-")):
            self.lead = name if name in SCRIPTS else self.lead
            self.wrap = ("xargs" if name == "parallel" else name) if name in WRAPS else self.wrap
            if name in ("eval", "trap"):
                given, end = self.args(k + 1)
                said = " ".join(self.fill(x) for x in itertools.takewhile(lambda x: not _bare(x), words[k + 1:k + 1 + (60 if name == "eval" else 1)]))
                self.dark = self.dark or not self.deep and "\x05" in said
                self.enter(self.take(said.replace("\x01", "$")), self.argv, False, at=end)
                self.run = False
            elif w.startswith("-") and _CODE.get(self.lead, _NONE).fullmatch(w):
                self.code(w)
            else:   # node --check 는 돌리지 않고 문법만 본다
                look = w == "--check" or w == "-n" and self.lead in SHELLS
                self.run = w not in ("-e", "-c", "-m", "-") and not look
                self.head = "wc" if look else self.head   # 뒤에 < 로 준 파일도 돌리지 않는다
            return
        if not w or len(w) > 500:
            self.run = False
            return
        file = self.find(w) if at or self.osa else ""
        if at and (self.wrap or self.lead) and not file and self.path(w) not in self.made:
            if self.value(w, hole, before):
                return
            if w == "{}" and self.lead:
                self.poured()
        self.run = False
        self.still = self.still and (not at or name in CALM or name == "git" and words[k + 1:k + 2] and words[k + 1] in ("status", "log", "diff", "show", "rev-parse", "branch", "ls-files", "grep", "archive") or self.brings(name) or self.follows(w, file))
        if at and name == "git":
            self.git()
        elif at or self.osa:
            self.launch(w, at, file, hole, script)
        self.fresh.clear()

    def brings(self, name):
        """파일을 담는 자리를 알 수 있는 명령(tar -C 자리 · cp a 자리)인가. 그러면 그 자리를 적어 둔다."""
        a = self.args(self.k + 1)[0] or []
        to = a[a.index("-C") + 1:][:1] if name == "tar" and "-C" in a else a[-1:] if name in ("cp", "mv", "ditto", "rsync", "ln") else []
        if not to or _HOLE.search(to[0]) or self.lost or self.ways:
            return False
        self.put.append(self.path(to[0]))
        return True

    def follows(self, w, file):
        """속까지 따라가는 셸 스크립트인가."""
        with suppress(OSError):
            if file:
                with open(file, "rb") as f:
                    return file.endswith((".sh", ".command")) or bool(re.match(rb"#!.*\b(?:ba|z)?sh\b", f.read(200)))
        return self.path(w) in self.made and self.tongue(self.path(w)) == "shell"

    def tongue(self, p):
        """이 명령이 적은 파일 p 를 어느 말로 읽나."""
        return "python" if self.lead.startswith("python") else {"node": "js", "tsx": "js", "perl": "perl", "ruby": "ruby", "swift": "swift"}.get(self.lead) or ("shell" if self.lead in SHELLS or _lang(p) == "data" else _lang(p))

    def value(self, w, hole, before):
        """감싸는 것(timeout·xargs …)이나 python3 의 옵션 값, 숫자인가. 그러면 그 뒤가 돌릴 자리다."""
        if self.wrap and re.fullmatch(r"[\d.]+[smhd]?|run|exec|dlx|x|tool", w):
            return True
        if before[:1] != "-" and not (self.wrap and hole):
            return False
        return any(devkit.name(x) in RUNNERS or shutil.which(x) for x in (self.args(self.k + 1)[0] or [])[:4]) or not hole and "/" not in w and not shutil.which(w)

    def launch(self, w, at, file, hole, script):
        """돌릴 자리에 온 파일(또는 osascript 를 쓰는 명령에 나온 파일)"""
        p = self.path(w)
        given, end = self.args(self.k + 1) if at else (None, None)
        given = ["\x05" if self.deep else "\x04"] * 9 if at and (given is None or self.more()) else given
        if at and p in self.made:   # 이 명령이 방금 적은 스크립트
            text, _ = self.made[p]
            self.ran.add(p)
            self.enter(self.body(_zero(text, os.path.dirname(p)), self.tongue(p), given), given, self.lead not in ("source", "."), at=end)
        if file:
            for x in [x for d in self.ways for x in [os.path.join(d, os.path.expanduser(w))] if os.path.isfile(x)] or [file]:
                self.dark = self.read(x, at, given, self.lead not in ("source", "."), end) or self.dark
        else:
            self.dark = self.dark or at and p not in self.made and (hole or self.lost and not self.deep and bool("/" in w or self.lead) and not os.path.isabs(os.path.expanduser(w))) or script and not _written(self.cmd, w)   # osascript 가 돌릴 파일이 안 보이면 속을 모르는 것


def _files(cmd, wd, was=None):
    """명령이 돌리는 스크립트 파일의 글. → (글, 속을 못 보는 스크립트가 있나, 끝난 폴더). was: 앞 명령이 옮겨 간 폴더"""
    try:
        x = _Walk(cmd, wd, was)
        return "\n".join(x.out), x.dark, x.here
    except Exception as e:   # 어떤 오류든 속을 못 본 것이다
        oops.note(e)
        return "", True, was or wd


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
