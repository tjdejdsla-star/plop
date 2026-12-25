"""Super 의 두 번째 눈: permissions 가 조심할 종류(관리자·비밀·운영 서버·지우기·보내기)로 본 명령을 한 번 더 자세히 본다.

첫 번째 눈은 이름이 보이기만 해도 그 종류로 친다. Super 에서는 그것이 모두 사람 카드가 되어, 시험 돌리기·상태 읽기·자기가 만든 임시 폴더
비우기까지 물었다. 여기서는 명령이 정말 하는 일을 모아 보고(돌리는 프로그램, 셸 변수의 값, 글로 적은 파이썬, 돌리는 스크립트 속) 이럴 때만 그대로 둔다:
 - 지우기: 자기가 만든 임시 자리나 다시 만들어지는 찌꺼기가 아닌 것을 지운다
 - 비밀: 열쇠나 비밀번호가 든 파일을 열거나 옮긴다(이름만 보는 것은 아니다). 키 보관소를 여는 것은 말없이 막고, 그 도우미의 서명이나 기록을 보는 것은 아니다
 - 운영 서버: 그 폴더를 고치거나 그 안에서 무언가를 돌린다(보기와 밖으로 복사해 오기는 아니다)
 - 관리자: plop 이 쓰고 있는 기록·설정·권한 코드를 고치거나 plop 에 바꾸는 요청을 보낸다, sudo·보안·자동 실행 등록, 넓게 잡아 끄기,
   Mac 을 켤 때 읽는 파일과 AI 의 규칙 파일
 - 보내기: 이 컴퓨터 밖으로 나간다
값을 알 수 없으면 묻는 쪽으로 둔다.
shortcut: 일부러 글자를 쪼개 숨긴 것은 못 본다(sendgate 와 같은 한계).
"""
import fnmatch
import json
import os
import re
import subprocess
import time
from contextlib import suppress

import config
import devkit
import oldnames
import oops
import permissions as P
import pylook
from pylook import TMP, UNK

# 코드 글이 무언가를 바꾸는 흔적(파이썬은 pylook 이 읽는다. 이것은 읽지 못한 글과 다른 말로 쓴 코드에만 쓴다)
CODE_WRITE = re.compile(
    r"open\s*\([^)\n]*[,(]\s*(?:mode\s*=\s*)?\\?['\"][rbt]*[wax+]|write_text|write_bytes|\.write\w*\s*\(|\.dump\s*\(|\bshutil\.|"
    r"\bos\.(?:rename|replace|remove|unlink|makedirs|mkdir|chmod|rmdir|link|symlink|system|popen|exec\w*|spawn\w*)\b|subprocess|Popen|"
    r"writeFile|appendFile|createWriteStream|copyFile|\bfs\.(?:rename|cp|mkdir|rm|unlink|symlink|write)|child_process|\bexec(?:File)?Sync|\bspawn|"
    r"\.(?:execute|executescript|executemany|commit|save)\s*\(|\bStore\s*\(")
SHELL_WRITE = P.SELF_WRITE
_QUIET_OUT = re.compile(r"\d?>\s*&\s*\d|&?\d?>>?\s*/dev/null")
# 보기(GET)가 아니라 바꾸는 요청을 보내는 흔적
POSTS = re.compile(
    r"method\s*[=:]\s*\\?[\"'`](?:POST|PUT|PATCH|DELETE)|\b(?:requests|axios|httpx|session|client|http|request)\.(?:post|put|patch|delete)\s*\(|"
    r"\b(?:urlopen|Request)\s*\([^\n]*\bdata\s*=|\bRequest\s*\(\s*[^,\n]+,\s*(?!headers|timeout|method|\*\*)|"
    r"\.request\s*\(\s*\\?[\"'](?:POST|PUT|PATCH|DELETE)|-X\s*(?:POST|PUT|PATCH|DELETE)|\s--(?:data|json|form)\b|\s-[dF]\s|sendBeacon", re.I)
_SENDS = {"-d", "--data", "--data-binary", "--data-raw", "--data-urlencode", "-F", "--form", "-T", "--upload-file", "--json"}
_KEPT = {"-o", "--output", "-w", "--write-out", "-m", "--max-time", "--connect-timeout", "--retry", "--retry-delay", "-D", "--dump-header", "-c", "--cookie-jar"}  # 값이 바깥으로 나가지 않는 curl 옵션
_TOLD = {"-H", "--header", "-A", "--user-agent", "-e", "--referer", "-b", "--cookie"}   # 부르는 주소가 아닌 값
# 묻는 프로그램이지만 이렇게 부르면 보기만 한다
LOOKS = {"security": {"find-identity", "find-certificate", "cms", "list-keychains", "show-keychain-info", "verify-cert"},
         "spctl": {"-a", "--assess", "--status"}, "csrutil": {"status"}, "crontab": {"-l"}, "nvram": {"-p"}, "scutil": {"--get", "--dns", "--proxy"},
         "launchctl": {"getenv", "error", "managername", "managerpid", "manageruid", "version", "hostinfo"}, "defaults": {"export"},
         "diskutil": {"apfs", "ap", "cs", "activity"}, "systemsetup": set(), "dscl": set()}
_NAMES = {"ls", "stat", "du", "df", "find", "mkdir", "wc", "md5", "md5sum", "shasum", "sha256sum", "basename", "dirname", "realpath", "readlink", "tree", "file"}
_GIT_NAMES = {"status", "ls-files", "check-ignore", "branch", "remote", "worktree", "rev-parse", "describe", "tag"}
_COPIES = {"cp", "rsync", "ditto", "tar", "zip"}
_ASIDE = ("--exclude", "--include", "--filter", "--exclude-dir", "--exclude-from")   # 이 뒤의 값은 다루는 것이 아니다
_IN = r"(?:[^()]|\((?:[^()]|\([^()]*\))*\))*"
_HEREDOC = re.compile(r"<<-?[ \t]*([\"'\\]?)([\w가-힣]+)[\"']?([^\n]*)\n((?:.*?\n)??)[ \t]*\2[ \t]*(?=[\n)]|\Z)", re.S)
_BIT = r"""(?:"(?:\\.|\$\(%s\)|[^"\\])*"|'[^']*'|\$\(%s\)|`[^`]*`|\$\{[^}]*\}|\\.|[^\s;&|()'"`\\])""" % (_IN, _IN)
_WORDS = re.compile(_BIT + "+")
_SET = re.compile(r"(?:^|[\s;&|({])(?:(?:export|local|readonly|declare|typeset)\s+(?:-\w+\s+)*)?([A-Za-z_]\w*)(\+?)=(\(%s\)|%s*)" % (_IN, _BIT))
_FOR = re.compile(r"\bfor\s+(\w+)()\s+in\s+((?:%s|[ \t])*)" % _BIT)
# 끄기: 번호를 적은 글, 번호를 가리키는 조각, 이 명령이 띄운 것의 번호를 적어 두는 자리
_KILL = re.compile(r"(?:^|(?<=[\s;&|({`'\"/]))kill(?=[\s;&|)]|$)((?:[ \t]+(?!\d?[<>])%s+)*)" % _BIT)
_ID = re.compile(r"\$\((%s)\)|`([^`]*)`|\$\{?([A-Za-z_]\w*)(?:\[[@*]\]|:?-)?\}?|\$[!$]|%%\w*|\b(\d+)\b" % _IN)
_NOTED = re.compile(r"\becho\s+[\"']?(?:\$[!$]|\$\{?(\w+)\}?)[\"']?\s*>>?\s*(%s+)" % _BIT)
_READ = re.compile(r"([^;\n{]*)\|\s*while\s+(?:IFS=\S*\s+)?read\s+(?:-r\s+)?(\w+)")
_OS_KILL = re.compile(r"psutil|os\.kill(?:pg)?\((?!\s*(?:os\.getpgid\(\s*)?\w+\.pid\b)(?![^\n]*,\s*0\s*\))")   # p.pid 는 이 코드가 띄운 것, 0 은 살아 있는지 보기
_TOOLS = re.compile(r"^/(?:usr|bin|sbin|opt|System|Library|Applications)/|/(?:node_modules|site-packages|\.?venv|\.cargo|\.nvm|\.local|\.pyenv|\.rbenv|\.gem|\.bun|\.deno)/")   # 깔려 있는 도구
_TONGUES = {"sh": "sh", "bash": "bash", "zsh": "zsh", "command": "sh", "py": "python3", "js": "node", "mjs": "node", "cjs": "node", "rb": "ruby", "pl": "perl", "php": "php",
            "applescript": "osascript", "scpt": "osascript"}
_PART = re.compile(r"""'([^']*)'|\$\((%s)\)|`([^`]*)`|\$\{(\w+)(?::?[-=]([^}]*))?([^}]*)\}|\$(\w+|[@*#?$!-])|(")|\\(.)|([^'$`"\\]+|\$|')""" % _IN, re.S)
# 비밀 낱말이 보이지만 비밀이 아닌 것: 코드 속 환경값, 보기 파일, Gemini 가 일하는 자리, 옵션 이름
_FINE = re.compile(r"\b(?:process|import\.meta|Deno|Bun)\.env\b|\.env\.(?:example|sample|template|dist)\b|(?:^|\s)--?[A-Za-z][\w-]*"
                   r"|\.gemini/(?:antigravity(?:-cli)?/(?:brain|builtin|bin)|skills)(?=/|$)"
                   r"|(?:/private)?/etc/ssl/cert\.pem\b|\bcacert\.pem\b|\bca-(?:bundle|certificates)\.(?:pem|crt)\b")
_SOURCE = re.compile(r"\.(?:sh|swift|py|js|mjs|cjs|jsx|ts|tsx|css|scss|html?|md|svg|png|jpe?g|webp|gif|c|cc|cpp|h|m|mm|kt|java|rs|go|rb|pl|php|xib|storyboard|xcstrings|vue|svelte)$", re.I)
_VAULT = re.compile(r"\.ssh\b|\.aws\b|\.gnupg|\.cloudflared|\.gemini\b|keychain|/\.?secrets?(?:/|$)", re.I)
_DB = re.compile(r"(?:%s|\w+\.db)(?:-wal|-shm)?$" % oldnames.DB_RE)
_DB_TEXT = re.compile(oldnames.DB_RE)
_ONLY_SEES = re.compile(r"\s*(?:--[^\n]*\n\s*)*(?:select\b(?!.*\b(?:load_extension|writefile|edit)\s*\()|values\b|explain\b|with\b(?!.*\b(?:insert|update|delete|replace)\b\s)"
                        r"|pragma\s+(?:[\w.]+(?:\s*\([^()]*\))?\s*$|(?:query_only|busy_timeout|cache_size|mmap_size|temp_store)\s*=))", re.I | re.S)
_ONLY_SHOWS = re.compile(r"\s*\.(?:headers?|mode|tables?|schema|fullschema|indexes|indices|width|separator|nullvalue|timeout|timer|databases|dbinfo|show|dump|echo|bail|quit|exit|print|help|eqp|changes|parameter)\b")
_SAFE_DB = re.compile(r"-(?:readonly|json|csv|line|box|column|html|markdown|table|list|quote|tabs|header|noheader|batch|bail|separator|newline|nullvalue|cmd)$")
# plop 폴더 안에서 이름만으로 적은 자리(cd 로 들어가 있거나 거기서 도는 코드)
_REL = re.compile(r"[\"'`(\s](?:\./)?(?:data(?:/(?!verify/box-\d)|[\"'`]\s*,)|(?:permissions|autoallow|remember|approve)\.py\b)")
_SUB = re.compile(r"\$\(%s\)|`[^`]*`" % _IN)
_RUN_BY = re.compile(r"(?:GIT_|MAN)?(?:PAGER|EDITOR|SSH_COMMAND|EXTERNAL_DIFF|SEQUENCE_EDITOR|ASKPASS)|VISUAL|BROWSER|BASH_ENV|LESSOPEN|PROMPT_COMMAND")   # 다른 프로그램이 불러 돌리는 환경값
_SHUT = re.compile(r"/\.(?:ssh|aws|gnupg|cloudflared|gemini|secrets?)/|/Keychains/", re.I)   # 열쇠가 모인 자리
_FROM = re.compile(r"""(?<![<>&\d])<[ \t]*(?![<(&])("[^"\n]*"|'[^'\n]*'|[^\s;&|<>()"']+)""")   # < 파일
_INSIDE = re.compile(r"/internal\b(?!/(?:hooks|oops)\b)")   # plop 의 안쪽 통로: 폰 연결, 허락, 일 기록
_OWN = re.compile(r"/(?:tests/\w+\.py|tools/(?:appshot\.mjs|simshot\.sh|newapp/newapp\.sh)|server\.py)$")   # 속을 다시 읽지 않아도 되는 plop 자신의 것: 시험, 찍기, 새 앱 만들기, 사본으로 켜는 서버
_rx, _cfg = {}, {}


# ---------- 자리
def _box(p):
    """plop 이 그 일에 살펴보라고 준 자리(data/verify/box-<번호>) 안인가."""
    return any(re.match(re.escape(d) + r"/verify/box-\d+(?:/|$)", p) for d in P._plop_data_dirs())


def _real(p):
    try:
        return os.path.realpath(os.path.expanduser(str(p).replace(UNK, "?")))
    except (TypeError, ValueError):
        return ""


def _guard(p):
    """plop 이 쓰고 있는 기록·설정·권한 코드·숨은 파일인가."""
    p = _real(p)
    return not p or P._plop_guard(p) and not _box(p)


def _places():
    """글에서 그런 자리를 가리키는 길을 찾는 정규식."""
    key = tuple(sorted(P.PLOP_DIRS))
    if key not in _rx:
        data = P._plop_data_dirs()
        forms = lambda ds: "|".join(sorted({re.escape(f) for d in ds for f in P._plop_forms(d) if f}, key=len, reverse=True)) or r"(?!)"
        _rx[key] = re.compile(r"(?:%s)(?![\w.-])(?!/verify/box-\d)|(?:%s)/(?:(?:permissions|autoallow|remember|approve)\.py\b|\.[A-Za-z])" % (
            forms(data), forms(d for d in P.PLOP_DIRS if d not in data)))
    return _rx[key]


def _sys(path, arg=False):
    """정말 Mac 이나 AI 의 동작이 바뀌는 자리인가. 저장소 안의 작업 자리(.claude/worktrees)와 AI 의 메모·기록은 아니다.
    arg: 쓰는 자리가 아니라 프로그램에 넘긴 이름. 스킬을 읽고 돌리는 것, 관리자만 고칠 수 있는 폴더를 읽는 것은 아니다."""
    p = re.sub(r"/\.claude/worktrees/[^/]+", "", _real(path))
    if re.search(r"/\.claude/projects/", p):
        return False
    if arg and re.search(r"/\.claude/(?:skills|plugins)/|^/(?:System|Library|private/etc|etc)(?:/|$)", p):
        return False
    return P._sys_path(p, strict=not arg)


def _temp(p):
    """임시 자리 안인가. 그 폴더를 통째로(/tmp/*) 가리키면 아니다."""
    m = re.match(r"(?:/private)?/(?:tmp|var/tmp|var/folders/[^/]+/[^/]+/[A-Z])/([^/]+)", p)
    return bool(m) and not m[1].startswith("*")


def _gone(p):
    """지금 없는 것인가. 이름을 다 알 때만. 볼 수 없는 자리는 없는 것이 아니다."""
    if re.search(r"[*?\[{%s]" % UNK, p):
        return False
    try:
        os.lstat(p)
    except (FileNotFoundError, NotADirectoryError):
        return True
    except OSError:
        pass
    return False


def _over(pid):
    """그 번호의 프로그램이 없는가. 신호를 보내지 않고 있는지만 묻는다."""
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return True
    except (OSError, OverflowError):
        pass
    return False


def _born(p, since):
    """그때 뒤에 새로 생긴 것인가."""
    with oops.quiet():
        s = os.lstat(p)
        return bool(since) and getattr(s, "st_birthtime", s.st_ctime) >= since
    return False


def _records(p):
    """plop 이 쓰고 있는 작업 기록(자료 파일)인가."""
    p = _real(p)
    return bool(_DB.search(p)) and any(p.startswith(d + os.sep) for d in P._plop_data_dirs()) and not _box(p)


def _config_plain():
    """plop 설정 파일에 열쇠 값이 적혀 있지 않은가(열쇠는 키 보관소에 있다). 적혀 있거나 읽지 못하면 비밀 파일로 본다."""
    path = os.path.join(config.DATA, "config.json")

    def bad(name, v):
        if isinstance(v, dict):
            return any(bad(k, x) for k, x in v.items())
        if isinstance(v, list):
            return any(bad(name, x) for x in v)
        return isinstance(v, str) and len(v) >= 12 and bool(re.search(r"key|token|secret|pass|auth|cookie", name, re.I)) and not re.search(r"_(?:file|name|path|env)$", name)
    try:
        at = os.stat(path).st_mtime
        if _cfg.get("at") != at:
            with open(path, encoding="utf-8") as f:
                _cfg.update(at=at, plain=not bad("", json.load(f)))
        return _cfg["plain"]
    except (OSError, ValueError):
        return False


def _hides(word):
    """비밀 파일을 가리키는 낱말인가. 이름에 비밀 낱말이 든 코드 파일, 보기 파일, 환경값 이름은 아니다. 작업 기록은 records 가 따로 본다."""
    w = _FINE.sub(" ", str(word or "").replace(UNK, "?")).strip()
    for h in [m[0] for m in P.SECRET_FILE.finditer(w)] if re.search(r"[\s()\[\]{};]", w) else [w]:
        if not P.SECRET.search(_DB_TEXT.sub("", h)) or _SOURCE.search(h) and not _VAULT.search(os.path.dirname(h)):
            continue
        if re.fullmatch(r"[\w-]+", h) and not os.path.lexists(h):   # 파일이 아니라 그냥 낱말(token, max_tokens)
            continue
        return True
    return False


def _shut(p):
    """열쇠가 모인 자리 안의 것인가. cd 로 들어가 이름만 적었거나, .. 로 돌아 나왔거나, 바로 가기로 이은 것도 본다."""
    return not p.startswith(UNK) and len(p) < 1000 and bool(_SHUT.search(_FINE.sub(" ", _real(p) + "/")))


def _up(p):
    """그것이 든 폴더. 모르면 모르는 채로"""
    return UNK if p.startswith(UNK) else os.path.dirname(p) or "."


def _cut(v, how):
    """${X…} 의 뒷부분을 값에 대 본 것: ${0:h} · ${f%.*} · ${p##*/} · ${r/a/b} · ${X[1]}. 모르면 UNK"""
    m = re.fullmatch(r"\[[@*\d]+\]|(?::[aAP])*(:[htre])|(##?|%%?)([^$`]+)|(//?)([^/$`*?\[]+)(?:/([^$`]*))?", how)
    if not m or how[0] == "[":
        return v if m else UNK
    if m[1] == ":h" or how == "%/*":
        return _up(v)
    if UNK in v:
        return UNK
    if m[1]:
        return os.path.basename(v) if m[1] == ":t" else os.path.splitext(v)[m[1] == ":e"].lstrip("." * (m[1] == ":e"))
    if m[4]:
        return v.replace(m[5], m[6] or "", 1 if m[4] == "/" else -1)
    cuts = range(len(v) + 1) if m[2] in ("#", "%%") else range(len(v), -1, -1)
    k = next((k for k in cuts if fnmatch.fnmatchcase(v[:k] if m[2][0] == "#" else v[k:], m[3])), None)
    return v if k is None else v[k:] if m[2][0] == "#" else v[:k]


def _sends(args):
    """curl 이 무언가를 보내는가(보기만 하는 GET 이 아닌가)."""
    return any(a.split("=", 1)[0] in _SENDS or re.match(r"^-(?:X(?:POST|PUT|PATCH|DELETE)|[dF].)", a) or a in ("POST", "PUT", "PATCH", "DELETE") for a in args)


def _tongue(path, text):
    """./x.sh 처럼 바로 부른 파일을 돌리는 프로그램: 첫 줄(#!), 끝 이름, 둘 다 없으면 셸. 글이 아니면 None"""
    if "\0" in text[:4096] or "\ufffd" in text[:200]:
        return None
    m = re.match(r"#!\s*(?:\S*/env\s+(?:-\S+\s+)*)?(\S+)", text)
    return re.sub(r"(?<=python)[\d.]+$", "3", os.path.basename(m[1])) if m else _TONGUES.get(path.rsplit(".", 1)[-1].lower(), "sh")


def _same(name, text, old, argv, env):
    """앞 판(old)에서 고친 것이 지우기와 시키는 명령에는 손대지 않았나. 그러면 그 지우기는 이 일이 쓴 것이 아니다."""
    if old is None or old == text:
        return old is not None
    if name not in ("python", "python3") or len(text) + len(old) > 400000:
        return False
    a, b = (pylook.read(x, argv, dict(env)) for x in (text, old))
    return bool(a and b) and not a.hidden and sorted(a.deletes) == sorted(b.deletes) and sorted(a.runs) == sorted(b.runs)


def _numbers(argv):
    """번호를 찾아 주는 보기 명령(pgrep, lsof -t)을 지금 돌려 본 답. 모르면 None"""
    with oops.quiet():
        got = subprocess.run(argv, capture_output=True, text=True, timeout=5)
        if got.returncode in (0, 1) and not re.search(r"[^\d\s]", got.stdout):
            return [int(x) for x in got.stdout.split()]
    return None


def _last(text):
    """이어 붙인 명령에서 맨 끝 것만"""
    return re.split(r"&&|\|\||\b(?:do|then|else)\s", text)[-1].strip()


def _may_end(pid):
    """꺼도 되는 번호인가: 벌써 끝났거나, Claude·plop·바깥 연결·운영 서버가 아닌 프로그램"""
    info = P._ps(pid)
    return not P._life_proc(pid) and not P._blocked(info[1]) if info else _over(pid)


def _allowed_call(path):
    """맡긴 일이 plop 에 보내도 되는 주소인가(서버가 정해 둔 것과 같은 목록)."""
    with oops.quiet():
        import localpeer
        return bool(localpeer.JOB_OK.match(path.split("?", 1)[0]))
    return False


def _posts(code):
    """이 코드 글이 plop 에 바꾸는 요청을 보낼 수 있는가(파이썬이 아니거나 읽지 못한 글)."""
    if not P._self_hit(code) or not POSTS.search(code):
        return False
    paths = [p for h in P.SELF for p in re.findall(re.escape(h) + r"(/[\w/.-]*)", code)] + re.findall(r"[\"'`](/[a-z][\w/.-]*)[\"'`]", code)
    return not (paths and all(_allowed_call(p) for p in paths))


def _plain(args):
    return [a for a in args if not a.startswith("-")]


def read(text):
    """→ (글, 읽은 것). 그대로 읽지 못하면 함수 머리 · trap · for ((…)) 를 풀어 적은 글로. 함수 속은 한 번 돈 것으로 본다."""
    def open_up(s):
        s = re.sub(r"(?m)(^|[;&|{(]|\s)(?:function\s+[\w-]+\s*(?:\(\))?|[A-Za-z_][\w-]*\s*\(\))\s*(?=\{)", r"\1", s)
        s = re.sub(r"\bfor\s*\(\([^\n]*?\)\)", "while true", s)
        return re.sub(r"\btrap\s+(?:'([^']*)'|\"([^\"]*)\"|(\w+)|-)(?:\s+(?:[A-Z]+\d*|\d+))+", lambda m: (m[1] or m[2] or m[3] or ":"), s)
    got = P.scan(text, loose=True)
    if got is None:
        out, at = [], 0
        for m in _HEREDOC.finditer(text):
            out += [open_up(text[at:m.start()]), m[0]]
            at = m.end()
        text = "".join(out) + open_up(text[at:])
        got = P.scan(text, loose=True)
    return text, got


# ---------- 명령 하나가 하는 일
class Look:
    """steps: [(프로그램, 인자, 그때 있을 수 있는 폴더들)]. pys·codes: 돌리는 코드(끝 칸은 디스크에 있던 스크립트의 길). kids: 또 돌리는 셸 글(스크립트, 파이썬이 시키는 명령)."""

    def __init__(self, text, res, work_dir, cwd=None, job=None, argv=(), env=None, deep=0, fresh=True, sure=None):
        self.text, self.res, self.base, self.job, self.argv, self.deep, self.fresh = text, res, cwd or work_dir or "/", job, list(argv), deep, fresh
        self.vars, self.env, self.steps, self.pys, self.codes, self.kids, self.made, self.given, self.path, self.own = {}, dict(env or {}), [], [], [], [], {}, "", None, []
        self.puts = []
        self.sets = {}                       # 이름마다 값을 넣은 자리들
        self.pids, self.fed = False, False   # 끄게 될 번호들(kills) · 셸이 받아 돌리는 글을 모르는가
        self.moves, self.past = None, None   # 다른 데서 옮겨 온 것들(이 명령에서, 이 일의 앞 명령에서)
        self.sure, self.guess = bool(cwd) if sure is None else sure, set()   # 도는 폴더를 아는가 · 모를 때 그 폴더로 따진 길들
        if res is None:
            return
        self.docs = [self._doc(m) for m in _HEREDOC.finditer(text)]
        body = self.body = _HEREDOC.sub(lambda m: m[3], text)
        tools = set(re.findall(r"(?:^|[\s;&|{(])(?:function\s+)?([A-Za-z_][\w-]*)\s*\(\)\s*\{", body))
        self.calls_in, self.shifts, self.busy = [args for name, args in res["progs"] if name in tools], bool(re.search(r"\bshift\b", body)), 0
        for m in sorted(list(_SET.finditer(body)) + list(_FOR.finditer(body)), key=lambda m: m.start()):
            self.sets.setdefault(m[1], []).append(m)
            self.given += "\n" + m[0]
        for name in self.sets:
            for v in self.value(name) if _RUN_BY.fullmatch(name) or self.value(name) is None else ():
                self._kid(v, [self.base])
        here, seen, held, spots = [self.base], [self.base], [], []
        turns = sorted(res["turns"], key=lambda t: t[0])
        for i, ((name, args), head) in enumerate(zip([*res["progs"], (":", [])], [*(res.get("heads") or []), ":"])):
            while turns and turns[0][0] == i:   # ( ) 안에서 옮긴 폴더는 나오면 앞의 것으로 돌아간다. $( ) 는 어디쯤에서 도는지 몰라 지나온 폴더를 모두 본다
                way = turns.pop(0)[1]
                if way == "out":
                    here = held.pop() if held else here
                else:
                    held.append(here)
                    here = seen[:pylook.MANY] if way == "sub" else here
            spots.append(here)
            if name in ("cd", "pushd", "popd"):
                here = list(dict.fromkeys(self.at(h, v) for h in here for v in self.fill((_plain(args) or ["~" if name == "cd" else UNK])[0])))[:pylook.MANY]
                seen += [h for h in here if h not in seen]
                continue
            for one, more, at in self._named(head, args) if "$" in head else [(name, args, head)]:
                self.steps.append((one, more, here))
                if "/" not in at:   # PATH 앞에 넣은 폴더에 같은 이름의 것이 있으면 그것이 돈다
                    at = next((f for v in self.vars.get("PATH", ()) for d in v.split(":") if d and UNK not in d for f in [self.at(here[0], os.path.join(d, one))]
                               if f in self.made or not _TOOLS.search(f) and os.path.isfile(f)), at)
                with oops.quiet():
                    self._inner(one, more, here, at, (name, args))

        self.puts = [(w, spots[k]) for w, k in zip(res["writes"], res["spots"])]   # 적는 파일과 그때의 폴더들

    # ----- 값과 자리
    def _named(self, head, args):
        """이름이 변수에 든 프로그램($X, "$@"): 될 수 있는 값마다 (프로그램, 인자, 적힌 이름). 모르는 이름은 적힌 그대로 둔다."""
        out = []
        for ws in [self.argv] if head in ("$@", "$*") and self.argv else [w for v in self.fill(head) for w in ([v], v.split())]:
            ws = [head] if any(UNK in os.path.basename(w) for w in ws[:1]) else ws
            ws = ws + args
            while ws and re.match(r"[A-Za-z_]\w*=|$", ws[0]):   # 값이 없거나 앞에 붙는 환경값뿐이면 그다음 낱말이 이름이다
                ws = ws[1:]
            got = {"progs": [], "heads": [], "writes": [], "words": [], "vars": set(), "tainted": set(), "kids": set(), "loose": True}
            with suppress(P._No, IndexError):
                P._add(got, ws, 3)
            out += [x for x in ((n, a, h) for (n, a), h in zip(got["progs"], got["heads"])) if x not in out]
        return out or [(devkit.name(head), args, head)]

    def value(self, name):
        if name in ("0", "BASH_SOURCE"):   # 도는 스크립트 자신
            return self.env.get("0") or [UNK]
        if name.isdigit() or name == "@":   # 스크립트가 받은 값, 또는 이 글의 함수가 받은 값
            k, got, self.busy = int(name) - 1 if name != "@" else 0, [], self.busy + 1
            for c in [self.argv, *(self.calls_in if self.busy < 3 else [])]:
                c = [v for a in c for v in (self.fill(a)[:1] if c is not self.argv else [a])]
                got += [" ".join(c)] if name == "@" and c else c[k:None if self.shifts else k + 1] if name != "@" else []
            self.busy -= 1
            return list(dict.fromkeys(got)) or [UNK]
        if name in self.sets and name not in self.vars:
            old = self.vars[name] = []
            for m in self.sets[name]:
                many = m.re is _FOR or m[3][:1] == "("
                vals = [x for w in _WORDS.findall(m[3].strip("()")) for v in self.fill(w.replace("*", UNK)) for x in (v.split() if "$@" in w else [v])] if many else self.fill(m[3])
                if m[2] and not many:   # X+=글: 앞 값 뒤에 붙는다
                    vals = pylook._mix(old or [""], vals)
                old += [v for v in vals if v not in old][:pylook.MANY]
        return self.vars.get(name) or self.env.get(name) or {"HOME": [os.path.expanduser("~")], "TMPDIR": ["/tmp"], "PWD": ["."]}.get(name) or [UNK]

    def fill(self, word):
        """낱말 하나가 될 수 있는 값들. 모르는 조각은 UNK"""
        parts = []
        for m in _PART.finditer(str(word)):
            lit, sub, tick, name, other, cut, short, quote, esc, rest = m.groups()
            if name or short:
                got = self.value(name or short)
                if cut:
                    got, cut = [_cut(v, cut) for v in got], ""
                parts.append(self.fill(other) if other is not None and got == [UNK] else got)
            elif sub is not None or tick is not None:
                parts.append(self._ran((sub or tick or "").strip()))
            elif not quote:
                parts.append([lit if lit is not None else esc or rest])
        return pylook._mix(*parts)

    def _ran(self, cmd):
        """$( ) 의 결과 가운데 알 수 있는 것"""
        if re.match(r"mktemp\b|python3?\s+-c\s+[\"'][^\n]*\bprint\s*\(\s*(?:tempfile\.)?(?:mkdtemp|mktemp|gettempdir)\s*\(", cmd):
            return [TMP]
        if cmd == "pwd":
            return ["."]
        cmd = _QUIET_OUT.sub("", cmd).strip()
        m = re.fullmatch(r"cd\s+(?:-\w*\s+)*(%s+)\s*(?:&&|;)\s*pwd(?:\s+-P)?|(?:realpath|readlink\s+-f|echo)\s+(%s+)" % (_BIT, _BIT), cmd)
        if m:
            return self.fill(m[1] or m[2])
        m = re.fullmatch(r"dirname\s+(?:--\s+)?(%s+)" % _BIT, cmd)
        return [_up(v) for v in self.fill(m[1])] if m else [UNK]

    def at(self, here, value):
        """here 에 있을 때 이 값이 가리키는 온전한 길. 모르면 UNK"""
        v = os.path.expanduser(value)
        if v.startswith(UNK) or not v.startswith("/") and str(here).startswith(UNK):
            return UNK
        p = os.path.normpath(os.path.join(here, v))
        if not self.sure and not v.startswith("/") and (here == self.base or here in self.guess):
            self.guess.add(p)
        return p

    def paths(self, words, here):
        return [self.at(h, v) for w in words for v in self.fill(w) for h in here]

    # ----- 안에서 또 도는 것
    def _doc(self, m):
        """<<'끝' … 끝 하나: 받는 프로그램과 인자, > 로 적는 파일, 글"""
        head = re.split(r"[\n;({]|&&|\|\|?|\b(?:do|then|else)\s", self.text[:m.start()])[-1]
        got = P.scan(head + " " + re.split(r"[;|]|&&", m[3])[0], loose=True) or {"progs": [("", [])], "writes": []}
        body = m[4] if m[1] else re.sub(r"\$\{?(\w+)\}?|\$\(%s\)" % _IN, lambda x: "\0" + (x[1] or ""), m[4])   # 따옴표 없는 끝 표시: 글 속의 $X 도 풀린다
        return {"prog": got["progs"][-1] if got["progs"] else ("cat", []), "writes": got["writes"], "body": body, "open": not m[1]}

    def _said(self, name, args):
        """이 프로그램에 <<'끝' 으로 준 글(한 번씩만)"""
        for d in self.docs:
            if d["prog"] == (name, args) and not d.get("used"):
                d["used"] = True
                if d["open"]:
                    d["body"] = re.sub("\0(\\w*)", lambda m: self.value(m[1])[0] if m[1] else UNK, d["body"])
                return d
        return None

    @staticmethod
    def _orders(name, args):
        """프로그램에 글로 건넨 명령들"""
        if name == "git":
            return [b.partition("=")[2].lstrip("!") for a, b in zip(args, args[1:]) if a == "-c"]
        if name in ("awk", "gawk", "mawk"):
            return [re.sub(r"\\\\(.)", r"\\1", s) for a in args if not P._awk_reads(a) for s in re.findall(r'"((?:\\\\.|[^"\\\\])*)"', a)]
        return [a.lstrip("+:!") for a in args if re.match(r"\+?:?!", a)] if name in ("vim", "vi", "nvim", "ex", "view") else []

    def _inner(self, name, args, here, head, said):
        for text in self._orders(name, args):
            self._kid(text, here)
        doc = self._said(*said)
        env = {**self.env, **self.vars}
        if name == "sqlite3":
            for m in re.finditer(r"(?m)^\s*\.(?:shell|system)\s+(.+)|^\s*\.(?:once|output|import|read)\s+[\"']?\|\s*(.+)", "\n".join([*args, doc["body"] if doc else ""])):
                self._kid(m[1] or m[2].rstrip("\"'"), here)
        if name in ("cat", "tee") and doc:
            for w in doc["writes"] + (_plain(args) if name == "tee" else []):
                for p in self.paths([w], here):
                    self.made[p] = doc["body"]
            return
        if name not in P.CODERS and name not in P.SHELLS:
            if doc:
                self.codes.append((name, doc["body"], here, True, None))
            elif "/" in head:
                self._file("", head, here, [self.fill(a)[0] for a in args], env)
            return
        k = next((i for i, a in enumerate(args) if re.fullmatch(r"-[a-zA-Z]*[ce]|--eval|-m", a)), None)
        if k is not None and args[k] == "-m" or name in P.SHELLS and k is not None:
            return   # -m 은 묶음 이름, bash -c 의 속은 scan 이 이미 꺼내 두었다
        if name in P.SHELLS and re.match(r"-[a-z]*n", (args or [""])[0]):
            return   # 문법만 보고 돌리지 않는다
        if k is not None:
            self._code(name, args[k + 1] if k + 1 < len(args) else "", here, [self.fill(a)[0] for a in args[k + 2:]], env, True)
            return
        rest = _plain(args)
        if doc and (not rest or "-" in args or "-s" in args):
            self._code(name, doc["body"], here, [self.fill(a)[0] for a in rest], env, True)
        elif rest:
            self._file(name, rest[0], here, [self.fill(a)[0] for a in rest[1:]], env)
        else:
            self.fed = self.fed or name in P.SHELLS

    def _file(self, name, word, here, argv, env):
        """돌리는 스크립트 파일: 이 명령이 방금 적은 것이거나 디스크에 있는 것. name 이 없으면(./x.sh) 무엇이 돌리는지 파일을 보고 안다"""
        for p in dict.fromkeys(self.paths([word], here)):
            env = {**env, "0": [p]}
            if p in self.made:
                self._code(name or _tongue(p, self.made[p]), self.made[p], here, argv, env, True)
                continue
            if not name and _TOOLS.search(p):
                continue
            if _OWN.search(p) and P._own_tool(p):
                self.own.append((p, env))
                continue
            with oops.quiet():
                if UNK not in p and os.path.isfile(p) and os.path.getsize(p) <= 512 * 1024:
                    with open(p, encoding="utf-8", errors="replace") as f:
                        text = f.read()
                    if name or _tongue(p, text):
                        by = name or _tongue(p, text)
                        fresh = time.time() - os.path.getmtime(p) < P.SCRIPT_FRESH and not P._own_tool(p) and not _same(by, text, P.was(p, self.job), argv, env)
                        self._code(by, text, here, argv, env, fresh, p)

    def _code(self, name, code, here, argv, env, fresh, path=None):
        if name in P.SHELLS:
            return self._kid(code, here, argv, env, fresh, path)
        if name not in ("python", "python3"):
            return self.codes.append((name, code, here, fresh, path))
        seen = pylook.read(code, argv, {k: v for k, v in env.items()}) if len(code) < 200000 else None
        self.pys.append((seen, code, here, fresh, path))
        for run in dict.fromkeys(seen.runs if seen else []):
            if run != UNK:
                self._kid(run, here, (), env, fresh, path)

    def _kid(self, text, here, argv=(), env=None, fresh=True, path=None):
        if self.deep < 3 and len(self.kids) < 24:
            self.kids.append(Look(*read(text), here[0], None, self.job, argv, env, self.deep + 1, fresh, self.sure or here[0] != self.base and here[0] not in self.guess))
            self.kids[-1].path = path

    # ----- 끄기
    def kills(self):
        """번호가 글로 적혀 있지 않은 끄기(kill $(cat x.pid) · kill $P · … | xargs kill)가 지금 끄게 될 번호들. 하나라도 모르면 None"""
        if self.pids is False:
            self.pids = []
            steps = [(args, here) for name, args, here in self.steps if name == "kill" and "-0" not in args]
            said = [([t for _, t in P._tokens(m[1], [], True)], m) for m in _KILL.finditer(self.body)]
            here = list(dict.fromkeys(h for _, hs in steps for h in hs))
            for args, _ in steps:
                got = [self._ids(self._aimed(m), here) for words, m in said if words == args]
                self.pids = None if self.pids is None or not got or None in got else self.pids + sum(got, [])
        return self.pids

    def _aimed(self, m):
        """kill 뒤에 적은 글(신호 하나는 뺀다). 없으면 앞에서 xargs 로 넘긴 것"""
        rest = re.sub(r"^\s*-(?:\d+|[A-Z]+\d*|[sn]\s+\w+)(?=\s|$)", "", m[1]).strip()
        x = not rest and re.search(r"([^;\n{]*)\|\s*xargs(?:\s+-\w+(?:\s+\d+)?)*\s+$", self.body[:m.start()])
        return "$(%s)" % _last(x[1]) if x else rest

    def _ids(self, raw, here, seen=()):
        """끄라고 적은 글이 가리키는 번호들. 이 명령이 띄운 것($! · %1)은 뺀다. 모르는 조각이 있으면 None"""
        out = [] if raw or seen else None
        for cmd, tick, name, num in _ID.findall(raw):
            got = [int(num)] if num else self._finds(cmd or tick, here) if cmd or tick else []
            if name and name not in seen:
                said = [m[3] for rx in (_SET, _FOR) for m in rx.finditer(self.body) if m[1] == name] + ["$(%s)" % _last(m[1]) for m in _READ.finditer(self.body) if m[2] == name]
                each = [self._ids(x, here, (*seen, name)) for x in said]
                got = None if not said or None in each else sum(each, [])
            if got is None:
                return None
            out += got
        return None if _ID.sub("", raw).strip(" \t\n\"'()") else out

    def _finds(self, cmd, here):
        """번호를 찾는 말(cat x.pid · lsof -t · pgrep · jobs -p)이 지금 내놓는 번호들. 모르면 None"""
        cmd = re.sub(r"\s*\d?>\s*/dev/null|\s*\|\|\s*(?:true|:)\s*$", "", cmd)
        m = re.fullmatch(r"\s*(?:(cat|pgrep|(?:/usr/sbin/)?lsof|jobs)(?=\s)|<)((?:%s|[ \t])*?)(?:\s*\|\s*(?:head|tail|sort|uniq|tr)\b[^|;&<>$`(]*)*" % _BIT, cmd)
        words = _WORDS.findall(m[2]) if m else []
        if not words or m[1] == "jobs":
            return [] if words == ["-p"] else None
        if m[1] in (None, "cat"):
            return self._noted(self.paths(words, here), here)
        args = [v.replace(UNK, ".*") if m[1] == "pgrep" else v for w in words for v in self.fill(w)]   # 모르는 조각은 무엇이든: 넓게 찾아 모두 확인한다
        if any(UNK in a for a in args) or m[1] != "pgrep" and any(re.match(r"[-+]\w*[rDFKk]", a) for a in args):
            return None
        return _numbers(["pgrep", *args] if m[1] == "pgrep" else ["/usr/sbin/lsof" if os.path.exists("/usr/sbin/lsof") else "lsof", "-nP", *args])

    def _noted(self, files, here):
        """번호를 적어 둔 파일들 속 번호. 이 명령이 다른 것을 적는 파일이면 None"""
        own, left, out = [], list(self.puts), []
        for m in _NOTED.finditer(self.body):
            hit = next((x for x in left if self.fill(x[0]) == self.fill(m[2])), None) if not m[1] or m[1] in self.res["kids"] else None
            if hit:
                left.remove(hit)
                own += self.paths([hit[0]], hit[1])
        puts = [q for w, hs in self.puts for q in self.paths([w], hs)]
        for p in files:
            if UNK in p or "*" in p or puts.count(p) > own.count(p):
                return None
            if p not in own and not (_gone(p) and p not in self.guess):   # 아직 없으면 끌 번호도 없다
                with open(p, encoding="utf-8", errors="replace") as f:
                    text = f.read(4000)
                if re.search(r"[^\d\s]", text):
                    return None
                out += map(int, text.split())
        return out

    def ends(self):
        """코드나 셸에 준 글 속에서, 자기가 띄우지 않은 것을 끄는가"""
        return bool(self.fed and P.KILL_WORD.search(self.text)) or any(
            (_OS_KILL if seen and not seen.hidden else P.CODE_KILL).search(code) for seen, code, _, _, path in self.pys if not path) or any(
            n in P.CODERS and P.CODE_KILL.search(code) for n, code, _, _, path in self.codes if not path) or any(
            P.lifeline(k.res, k.res["progs"], k.text, k) if k.res else bool(P.KILL_WORD.search(k.text)) for k in self.kids if not k.path)

    # ----- 지우기
    def mine(self, path):
        """지워도 되는 자리인가: 지금 없는 것, 임시 자리, 이 일이 받은 자리와 작업실에 새로 만든 것, 다시 만들어지는 찌꺼기."""
        if path.startswith(UNK):
            return False
        sure = path not in self.guess
        if sure and _gone(path) and not any(n == "mv" for n, _, _ in self.steps):
            return True
        real, shop = _real(path), _real(os.path.join(config.work_dir(), config.workshop())) + os.sep
        if _temp(real) or _box(real) or self.job and real.startswith(shop) and (
                re.search(r"(?<!\d)%s(?!\d)" % self.job, real[len(shop):]) or sure and real[len(shop):].count(os.sep) and _born(path, P.SINCE(self.job))):
            return not self._taken(real)
        from super_check import _BUILDS
        parts = real.split(os.sep)
        top = next((i for i, x in enumerate(parts) if x in _BUILDS), None)   # 이름은 찌꺼기여도 저장소면 아니다
        return top is not None and not any(os.path.lexists(os.path.join(d, m)) for d in (path, real, os.sep.join(parts[:top + 1])) for m in (".git", ".hg", ".svn")) and not self._taken(real)

    def _moved(self, before=False):
        """다른 데서 옮겨 온 것들의 지금 자리. before: 벌써 돌린 명령이면 옮긴 것이 그 자리에 있고, 이 일이 만든 것인지 태어난 때로 안다."""
        if self.moves is None:
            self.moves = []   # mine 이 다시 물어도 돌지 않게
            pairs = [(a, b) for n, args, here in self.steps if n == "mv" for h in here for a in self.paths(_plain(args)[:-1], [h]) for b in self.paths(_plain(args)[-1:], [h])]
            pairs += [(self.at(h, a), self.at(h, b)) for seen, _, here, _, _ in self.pys if seen for h in here for a, b in seen.moves]
            since = P.SINCE(self.job) if before else None
            old = lambda p: os.path.lexists(p) and not _born(p, since)
            for a, b in pairs:
                if self.mine(a) or not before and a not in self.guess and _gone(a) or before and UNK in b:
                    continue
                name = "" if UNK in a else os.path.basename(a)
                to = UNK if UNK in b else _real(os.path.join(b, name) if name and os.path.isdir(b) and (not before or os.path.lexists(os.path.join(b, name))) else b)
                if not before or (old(to) if name else os.path.isdir(to) and any(old(os.path.join(to, x)) for x in os.listdir(to))):
                    self.moves.append(to)
        return self.moves

    def _taken(self, real):
        """옮겨 온 원본인가. 임시 자리로 옮긴 뒤 지우면 원본을 지우는 것이다."""
        if self.past is None:
            self.past = []
            for raw in P.MOVES(self.job) if self.job else ():
                with oops.quiet():
                    cmd = json.loads(raw)["command"]
                    old = Look(*read(cmd), self.base, None, self.job)
                    old.past = []
                    self.past += old._moved(before=True)
        return any(t == UNK or (t + os.sep).startswith(real.rstrip(os.sep) + os.sep) or real.startswith(t + os.sep) for t in self._moved() + self.past)

    def _repo(self, args, here):
        """git 이 도는 폴더들과, 앞 옵션을 뗀 인자"""
        for a, b in zip(args, args[1:]):
            if a == "-C":
                here = self.paths([b], here)
        return here, P._git_args(args)

    def _found(self):
        """xargs rm, find -exec rm {} 처럼 앞에서 찾은 것을 받을 때 그 자리들. 무엇이 찾는지 모르면 UNK"""
        finds = [(a, h) for n, a, h in self.steps if n == "find"]
        if not finds or any(n not in P.QUIET and n not in ("find", "xargs", "sort", "head", "tail", "wc", "rm") for n, _, _ in self.steps):
            return [UNK]
        return [p for a, h in finds for p in self.paths(self._roots(a), h)]

    @staticmethod
    def _roots(args):
        k = next((i for i, a in enumerate(args) if a[:1] in "-(!" and a not in ("-L", "-H", "-P", "-E", "-x")), len(args))
        return _plain(args[:k]) or ["."]

    def _rubs(self, name, args, here):
        """이 프로그램이 되돌릴 수 없게 지우는 자리들"""
        rest = _plain(args)
        slots = {"{}"} | {b for n, xs, _ in self.steps if n == "xargs" for a, b in zip(xs, xs[1:]) if a in ("-I", "-J", "--replace")}
        if name in ("rm", "unlink", "shred", "srm", "trash"):
            if any(s in w for w in rest for s in slots):
                return self._found()
            split = [x for w in rest if "$" in w for v in self.fill(w) if " " in v for x in v.split()]   # 따옴표 없는 $X 는 bash 에서 빈칸마다 다른 이름이 된다
            return self.paths(rest, here) + [self.at(h, x) for x in split for h in here] if rest else self._found()
        if name == "truncate":
            return self.paths(rest[-1:], here)
        if name == "find" and "-delete" in args:
            return self.paths(self._roots(args), here)
        if name == "rsync" and not any(re.match(r"-\w*n|--dry-run", a) for a in args):
            out = self.paths(rest[:-1], here) if "--remove-source-files" in args else []
            if any(a.startswith("--delete") for a in args) and not (len(rest) > 1 and all(v.rstrip("/").endswith(".app") for a in rest[-2:] for v in self.fill(a))):   # 앱을 새 판으로 바꿔 넣는 것은 설치
                out += self.paths(rest[-1:], here)
            return out
        if name == "git":
            repo, sub = self._repo(args, here)
            rest = _plain(sub)
            if rest[:1] == ["clean"] and not any(re.match(r"-\w*n|--dry-run", a) for a in sub) or rest[:1] == ["reset"] and "--hard" in sub or (
                    rest[:1] in (["checkout"], ["restore"]) and ("." in sub or "--" in sub) and ("--staged" not in sub or "--worktree" in sub)):
                return repo
            if rest[:2] in (["stash", "drop"], ["stash", "clear"]) or rest[:1] == ["branch"] and {"-D", "-d", "--delete"} & set(sub):
                own = self.job and rest[0] == "branch" and all(re.search(r"(?<!\d)%s(?!\d)" % self.job, b) for b in rest[1:])
                return [UNK for p in repo if not own and not _temp(_real(p))]   # 가지와 접어 둔 것은 저장소 모두의 것이다
        return []

    def deletes(self):
        if self.res is None:
            return self.fresh and bool(P.RM_WORD.search(self.text))
        for name, args, here in self.steps:
            if not all(self.mine(p) for p in self._rubs(name, args, here)):
                return True
        for seen, code, here, fresh, path in self.pys:
            if fresh and (P.DEL_CODE.search(code) if seen is None or seen.hidden else not all(self.mine(self.at(h, p)) for p in seen.deletes for h in here)):
                return True
        return any(fresh and P.DEL_CODE.search(code) for n, code, _, fresh, _ in self.codes if n in P.CODERS) or any(k.fresh and k.deletes() for k in self.kids)

    # ----- 비밀 파일
    def secret(self):
        if P._plop_secret(self.text) and not _config_plain():
            return True
        if self.res is None:
            return _hides(self.text + " ")
        feeds = [x for x in re.split(r"[;\n]|&&|\|\|", self.text) if re.search(r"\bxargs\b|-exec(?:dir)?\b|\bwhile\b.*\bread\b|\bfor\b", x)]   # 찾은 이름을 넘겨 여는 자리
        for name, args, here in self.steps:
            if name in P.QUIET:
                continue
            only = name in _NAMES or name == "git" and self._repo(args, here)[1][:1] and self._repo(args, here)[1][0] in _GIT_NAMES
            if any((_hides(v) or any(_shut(self.at(h, v)) for h in here)) and not (only and not any(w in x for x in feeds)) for w in self._opened(name, args) for v in self.fill(w)):
                return True
        if any(_hides(v) or any(_shut(self.at(h, v)) for h in {self.base, *(h for _, _, hs in self.steps for h in hs)}) for m in _FROM.finditer(self.body) for v in self.fill(m[1])):
            return True
        if any(_hides(v) for w, _ in self.puts for v in self.fill(w)):
            return True
        for seen, code, here, fresh, path in self.pys:
            if path:   # 디스크에 있는 스크립트가 여는 것은 보지 않는다(명령에 적은 글만)
                continue
            files = seen and seen.reads + seen.writes + [d for d, _ in seen.dbs]
            if any(_hides(p) or any(_shut(self.at(h, p)) for h in here) for p in files or []) or (seen is None or seen.hidden or any(p.startswith(UNK) for p in files)) and _hides(code + " "):
                return True
        return any(_hides(code + " ") or _SHUT.search(_FINE.sub(" ", code)) for n, code, _, _, path in self.codes if not path and n not in ("git", "gh")) or any(k.secret() for k in self.kids if not k.path)

    @staticmethod
    def _opened(name, args):
        """열어 볼 수 있는 인자들: 찾을 글, 빼라고 적은 것, 코드 글은 아니다"""
        out, skip, script = [], False, name in ("grep", "egrep", "fgrep", "rg", "ag", "awk", "sed", "jq")
        for k, a in enumerate(args):
            if skip or a.startswith(_ASIDE):
                skip = not skip and "=" not in a
            elif script and a in ("-e", "--regexp", "--expression"):
                skip, script = True, False
            elif name in P.CODERS and k and re.fullmatch(r"-[a-zA-Z]*[ce]|--eval", args[k - 1]):
                continue
            elif script and not a.startswith("-"):
                script = not a   # sed -i '' 의 빈 글은 대본이 아니다
            else:
                out.append(a.split("=", 1)[1] if a.startswith("--") and "=" in a else a)
        return out

    def keys(self):
        """키 보관소를 여는가: 도우미를 돌리거나 바꿔치기하거나, 코드로 꺼내거나, 남의 코드를 끼워 넣는다. 도우미의 서명·기록·이름을 보는 것은 아니다."""
        if self.res is None or re.search(r"\bxargs\b|\s-exec|\b(?:while|for|eval|source)\b", self.text):   # 찾은 이름을 넘겨받아 돌릴 수 있다
            return True
        moves = self.pys or self.codes or any(w != "/dev/null" for w in self.res["writes"]) or any(n == "tee" for n, _, _ in self.steps)   # 읽은 속을 다른 이름으로 옮길 수 있다
        fine = 0   # 글에 나온 것이 모두 보기만 하는 자리에 있을 때만 지나간다
        for name, args, here in self.steps:
            if (name in P.QUIET or name == "strings" or P._read_prog(name, args) and (name in _NAMES or not moves)
                    or name == "codesign" and not {"-s", "--sign", "--remove-signature"} & set(args) or name == "spctl" and args[:1] and args[0] in LOOKS[name]):
                fine += sum(name in _NAMES or "Keychains" not in m[0] for a in args for m in P.KEYBOX.finditer(a))   # 열쇠고리 파일은 이름만 볼 수 있다
        return fine < len(P.KEYBOX.findall(self.text))

    # ----- 운영 서버
    def servers(self):
        names = [re.escape(b) for b in map(str, config.get().get("blocked_dirs") or []) if b.strip()]
        rx = re.compile(r"(?<![\w.-])(?:%s)(?![\w-])" % "|".join(names) if names else r"(?!)")   # 이름의 일부로 든 것(f_seac-host.txt)은 그 폴더가 아니다
        hit = lambda s: bool(rx.search(str(s)))
        if self.res is None:
            return hit(self.text)
        if not hit(self.text) and not hit(self.base) and not any(hit(v) for vs in self.vars.values() for v in vs):
            return False
        if any(hit(p) for w, hs in self.puts for p in self.paths([w], hs) + [w]):
            return True
        for name, args, here in self.steps:
            inside, sub = any(hit(h) for h in here), args
            if name == "git":
                repo, sub = self._repo(args, here)
                inside = inside or any(hit(h) for h in repo)
            if P._read_prog(name, args) or name in LOOKS and args[:1] and args[0] in LOOKS[name]:
                continue
            if name in P.WEB and not _sends(args) and not {"-O", "--remote-name", "-J", "--remote-header-name", "--output-dir"} & set(args) and not any(
                    hit(p) for a, b in zip(args, args[1:]) if a in _KEPT for p in self.paths([b], here)):
                continue
            if name in P.CODERS and (any(re.fullmatch(r"-[a-zA-Z]*[ce]|--eval|-", a) for a in args) or not _plain(args)):
                continue   # 글로 적은 코드는 아래에서
            if name == "sqlite3" and self._sees(args):
                continue
            words = _plain(sub)
            to = [b for a, b in zip(args, args[1:]) if a in ("-o", "--output")] if name == "patch" else words if name in ("mkdir", "touch", "tee") else (
                words[-1:] if name in _COPIES | {"scp"} and len(words) > 1 and "--remove-source-files" not in args else [])
            if to:
                if any(hit(p) or p.startswith(UNK) for p in self.paths(to, here)):
                    return True
                continue   # 밖에 적거나 밖으로 복사해 온다
            if inside or any(hit(v) for a in self._opened(name, sub) for v in self.fill(a)):
                return True
        for seen, code, here, fresh, path in self.pys:
            inside = any(hit(h) for h in here)
            if not inside and not hit(code) and not any(hit(v) for vs in self.vars.values() for v in vs):
                continue
            if seen is None or seen.hidden:
                if P.WRITE_CODE.search(code):
                    return True
                continue
            puts = seen.writes + seen.deletes + seen.posts + [d for d, ro in seen.dbs if not ro and not all(_ONLY_SEES.match(q) for q in seen.sql)]
            if any(p.startswith(UNK) or hit(p) or any(hit(self.at(h, p)) for h in here) for p in puts):
                return True
        if any((hit(code) or any(hit(h) for h in here)) and P.WRITE_CODE.search(code) for n, code, here, _, _ in self.codes if n in P.CODERS):
            return True
        return any(k.servers() for k in self.kids)

    # ----- 작업 기록
    def _sees(self, args, more=""):
        """sqlite3 명령이 보기만 하는가"""
        fed = bool(re.search(r"\bsqlite3\b[^\n;|&]*<(?!<)", self.text))   # 파일로 준 SQL 은 무엇인지 모른다
        if "-readonly" in args or any("mode=ro" in a or "immutable=1" in a for a in args):
            return not fed and not P.SQL_OUT.search("\n".join([*args, more]))
        rest, skip = [], False
        for a in args:
            if skip:
                skip = False
            elif a.startswith("-"):
                if not _SAFE_DB.match(a.replace("--", "-", 1)):
                    return False
                skip = a.lstrip("-") in ("separator", "newline", "nullvalue", "cmd")
                if skip and a.lstrip("-") == "cmd":
                    skip = False
            else:
                rest.append(a)
        lines = [x for a in rest[1:] + [more] for x in ([a] if a.lstrip().startswith(".") and "\n" not in a else re.split(r";|\n(?=\s*\.)", a)) if x.strip()]
        return bool(lines) and not fed and all(_ONLY_SEES.match(x) or _ONLY_SHOWS.match(x) for x in lines)

    def records(self):
        """plop 이 쓰고 있는 작업 기록을 바꿀 수 있는가. 보기만 하는 SQL 이면 아니다."""
        for name, args, here in self.steps:
            if name != "sqlite3":
                continue
            db = next((a for a in _plain(args)), "")
            if any(_records(p) or p.startswith(UNK) and _DB_TEXT.search(self.text) for v in self.fill(db) for p in [self.at(h, re.sub(r"^file:|\?.*$", "", v)) for h in here]):
                piped = [a for n, xs, _ in self.steps if n in ("echo", "printf", "cat") for a in xs] if re.search(r"\|\s*sqlite3", self.text) else []
                if not self._sees(args, "\n".join([c for n, c, _, _, _ in self.codes if n == "sqlite3"] + piped)):
                    return True
        for seen, code, here, fresh, path in self.pys:
            if seen is None:
                if _DB_TEXT.search(code) and CODE_WRITE.search(code):
                    return True
                continue
            only = all(_ONLY_SEES.match(q) for q in seen.sql) and not seen.hidden
            real = lambda p: any(_records(self.at(h, p)) for h in here) or p.startswith(UNK) and p != TMP and bool(_places().search(code + self.given) or _DB_TEXT.search(code))
            if any(real(p) for p, ro in seen.dbs if not ro) and not only:
                return True
            for call, first in seen.made:   # plop 의 기록 꾸러미로 열면 표를 고칠 수 있다
                if call.rsplit(".", 1)[-1] == "Store" and (any(real(p) for p in first) or not first and any(P._plop_path(h) for h in here) and "PLOP_DATA" not in self.vars):
                    return True
        return False

    # ----- 관리자
    def calls(self):
        """plop 에 바꾸는 요청을 보내는가. 상태를 읽거나 화면을 여는 것은 아니다."""
        for name, args, here in self.steps:
            if name not in P.WEB or not _sends(args):
                continue
            for v in [v for p, a in zip([""] + args, args) if p not in _TOLD for v in self.fill(a) if P._self_hit(v) or v.startswith(UNK) and P._self_hit(self.text)]:
                if UNK in v or not _allowed_call(re.sub(r"^(?:https?://)?[^/]*", "", v)):
                    return True
        for seen, code, here, fresh, path in self.pys:
            if seen is None:
                if _posts(code):
                    return True
                continue
            for u in seen.posts:
                if P._self_hit(u) and not _allowed_call(re.sub(r"^(?:https?://)?[^/]*", "", u)) or u.startswith(UNK) and P._self_hit(code + self.given):
                    return True
        return any(_posts(code) for _, code, _, _, _ in self.codes)

    def inside(self):
        """plop 의 안쪽 통로를 부르는가. 읽기만 해도 폰 연결 정보가 나오고, 서버는 맡긴 일이 보낸 것도 받는다."""
        hit = P._self_hit(self.text + self.given)
        if self.res is None:
            return hit and bool(_INSIDE.search(self.text))
        return any(_INSIDE.search(v) and (P._self_hit(v) or v.startswith(UNK)) for n, args, _ in self.steps if n in P.WEB for a in args for v in self.fill(a)) or any(
            _INSIDE.search(c) and (hit or P._self_hit(c)) for c in [x[1] for x in self.pys + self.codes])

    def changes(self):
        """plop 이 쓰고 있는 기록·설정·권한 코드를 바꿀 수 있는가. 읽기만 하거나, 빼라고 적었거나(--exclude), 코드가 읽기만 하면 아니다."""
        rx = _places()
        if any(os.path.basename(p) == "server.py" and "PLOP_DATA" not in env for p, env in self.own):   # 자료 자리를 따로 주지 않고 plop 을 하나 더 켠다
            return True
        if any(w != "/dev/null" and (rx.search(v) or any(_guard(self.at(h, v)) for h in hs if not h.startswith(UNK))) for w, hs in self.puts for v in self.fill(w) if not v.startswith(UNK)):
            return True
        for name, args, here in self.steps:
            if name in P.QUIET or P._read_prog(name, args) or name == "sqlite3":
                continue
            plain, skip = [k for k, a in enumerate(args) if not a.startswith("-")], False
            for k, a in enumerate(args):
                if skip or a.startswith(_ASIDE):
                    skip = not skip and "=" not in a
                    continue
                if name in P.CODERS and k and re.fullmatch(r"-[a-zA-Z]*[ce]|--eval", args[k - 1]):
                    continue
                word = a.split("=", 1)[1] if a.startswith("-") and "=" in a else a
                for v in self.fill(word):
                    ps = [] if v.startswith(UNK) or a.startswith("-") and "=" not in a or len(v) > 400 else [self.at(h, v) for h in here]
                    if not rx.search(v) and not any(_guard(p) for p in ps if not p.startswith(UNK)):
                        continue
                    whole = any(_real(p) in P._plop_data_dirs() for p in ps)   # 자료 폴더를 통째로 옮기면 열쇠까지 나간다
                    if name in _COPIES and not whole and plain and k != plain[-1]:
                        continue
                    return True
        for seen, code, here, fresh, path in self.pys:
            named = rx.search(code) or any(P._plop_path(h) for h in here if not h.startswith(UNK)) and _REL.search(code)
            if seen is None:
                if named and CODE_WRITE.search(code):
                    return True
                continue
            puts = seen.writes + seen.deletes
            if any(not p.startswith(UNK) and any(_guard(self.at(h, p)) for h in here if not h.startswith(UNK)) for p in puts) or (
                    named and (seen.hidden or any(p.startswith(UNK) for p in puts))):
                return True
        return any((rx.search(code) or any(P._plop_path(h) for h in here if not h.startswith(UNK)) and _REL.search(code)) and CODE_WRITE.search(code)
                   for n, code, here, _, _ in self.codes if n in P.CODERS)

    def presses(self):
        """찍기 도구로 사용자가 쓰고 있는 plop 화면을 누르거나 바꾸는가. 열어서 찍고 값만 읽는 것은 아니다."""
        import super_routine as R
        for name, args, here in self.steps:
            if (name == "appshot" or name == "node" and args and args[0].endswith("tools/appshot.mjs")) and any(P._self_hit(v) for a in args for v in self.fill(a)):
                if any(f == "--js" and not R._inspect(v) or f == "--steps" and not R._steps(v) for f, v in zip(args, args[1:])):
                    return True
        return False

    def stops(self):
        """Mac 의 설정·보안을 바꾸거나 남의 프로그램을 끄는 것이 섞였는가. 자기가 띄운 것 끄기, 번호나 이름을 콕 집어 끄기, 앱 설정 값은 아니다."""
        for name, args, here in self.steps:
            if name not in P.SYSTEM and name not in ("launchctl", "defaults") or P._read_prog(name, args):
                continue
            if name in LOOKS and (args[:1] and args[0] in LOOKS[name] and "delete" not in args or args[:1] and args[0].startswith("-get") or any(a in ("-read", "-list") for a in args)):
                continue
            if name == "kill" and ("-0" in args or self.kills() is not None and all(map(_may_end, self.kills()))) or name == "pkill" and P.kin(args, self.res["kids"]):
                continue   # 살아 있는지 보기만 하거나, 무엇을 끄는지 알고 꺼도 되는 것
            if name == "chmod":
                rest = _plain(args)
                if len(rest) > 1 and rest[0] not in ("777", "666") and not any(p.startswith(UNK) or _guard(p) or _sys(p) for p in self.paths(rest[1:], here)):
                    continue
            if not P._tweak(self.res, [(name, args)]):
                return True
        return False

    def system(self):
        if self.res is None:   # 읽어 낼 수 없는 글: 이름과 바꾸는 흔적이 함께 보이면
            t = self.text
            return bool(re.search(r"(^|[\s;&|(])(sudo|chown|pkill|killall|launchctl|kill)\s", t) or _posts(t)
                        or self.inside() or _places().search(t) and (CODE_WRITE.search(t) or SHELL_WRITE.search(_QUIET_OUT.sub("", t))))
        if self.inside() or self.records() or self.calls() or self.changes() or self.stops() or self.presses():
            return True
        for name, args, here in self.steps:
            if name in P.QUIET or P._read_prog(name, args):
                continue
            if name in P.FILERS:
                targets, _ = P._file_targets({"progs": [(name, args)], "writes": []}, here[0])
                if any(_sys(t) for t in targets or []):
                    return True
            elif any(v.startswith(("~", "/")) and UNK not in v and _sys(v, arg=True) for a in args for v in self.fill(a)):
                return True
        if any(_sys(p) for w, hs in self.puts for p in self.paths([w], hs) if not p.startswith(UNK) and p != "/dev/null"):
            return True
        if any(_sys(self.at(h, p)) for seen, _, here, fresh, _ in self.pys if seen and fresh for p in seen.writes for h in here if not self.at(h, p).startswith(UNK)):
            return True
        return any(k.system() for k in self.kids)

    # ----- 보내기
    def local(self):
        """웹으로 보내는 것이 모두 이 컴퓨터 안인가. 문 번호는 몰라도 된다."""
        near = re.compile(r"^(?:https?://)?(?:127\.0\.0\.1|localhost|0\.0\.0\.0|\[::1\])(?::(?:\d+|%s))?(?:[/?]|$)" % UNK)
        webs = [(a, h) for n, a, h in self.steps if n in P.WEB]
        return bool(webs) and all(any(near.match(v) for w in a for v in self.fill(w))
                                  and not any(re.match(r"https?://", v) and not near.match(v) for w in a for v in self.fill(w)) for a, _ in webs)

    def carries(self):
        """바깥 주소를 부르면서 알 수 없는 값을 실어 보내는가. 받아서 적을 파일 이름과 기다릴 시간은 나가지 않는다."""
        for name, args, here in self.steps:
            if name in P.WEB:
                skip = False
                for a in args:
                    if skip or a in _KEPT:
                        skip = not skip
                        continue
                    if any(UNK in v.replace(TMP, "") for v in self.fill(a)):
                        return True
        return False


def _see(command, work_dir, cwd=None, job=None):
    return Look(*read(P._plain_tools(command)), work_dir, cwd, job)


def calls_plop(command, work_dir, cwd=None, job=None):
    """plop 에 바꾸는 요청을 보내는 명령인가(맡긴 일이 보내면 서버가 거절한다)."""
    see = _see(command, work_dir, cwd, job)
    return bool(see.res) and (see.calls() or any(k.res and k.calls() for k in see.kids))


def programs(command, work_dir, cwd=None):
    """이 명령에 적힌 것 가운데 정말 돌리는 것. → ([(프로그램, 인자)], 다 읽지 못한 글들)
    파일로 적는 글(cat > 파일 <<끝)과 파이썬이 바꿀 글은 빼고, 셸이나 파이썬에 준 글 속에서 또 돌리는 것은 더한다."""
    ran, unread = [], []

    def walk(k):
        if k.res is None:
            unread.append(k.text)
            return
        for name, args, _ in k.steps:
            args = [_SUB.sub("$()", a) for a in args]
            code = next((i + 1 for i, a in enumerate(args) if name in P.CODERS and re.fullmatch(r"-[a-zA-Z]*[ce]|--eval", a)), None)
            ran.append((name, args if code is None else args[:code] + args[code + 1:]))
        unread.extend(c for seen, c, _, _, path in k.pys if not path and (seen is None or seen.hidden or UNK in seen.runs))
        unread.extend(c for n, c, _, _, path in k.codes if not path and n not in ("git", "gh", "cat", "tee", ""))
        for kid in k.kids:
            if not kid.path:
                walk(kid)
    walk(_see(command, work_dir, cwd))
    return ran, unread
