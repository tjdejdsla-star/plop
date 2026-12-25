"""Exceptions at plop's approval boundary, independent of macOS permissions."""
import os
import re
import shlex
import tempfile
import config
import permissions

import oldnames

BLOCK = {"keybox", "lifeline"}
CONFIRM = {
    "secret": "비밀번호나 인증 정보가 담긴 파일이에요. 꼭 필요한 범위인지 확인해 주세요.",
    "system": "관리자 권한이나 보안 설정이 바뀔 수 있어요.",
    "send": "외부에 전송하거나 공개하면 되돌리기 어려워요. 대상과 내용을 확인해 주세요.",
    "outbox": "상대에게 바로 전달돼요. 받는 사람과 내용을 확인해 주세요.",
    "servers": "운영 중인 서비스에 영향을 줄 수 있어요.",
    "delete": "원본을 되돌리지 못할 수 있어요. 지울 대상을 확인해 주세요.",
}
IMPORTANT = "중요한 작업"
_PURCHASE = re.compile(r"(?i)(?:^|[._/\s:-])(?:charge|pay|purchase|transfer_funds|send_money|confirm_payment|create_payment|submit_order|place_order|checkout_session)(?:$|[._/\s:-])|결제하기|송금하기|주문 확정|구매 확정")
_DANGER = re.compile(r"(?i)(?:^|[\s;&|/])(?:sudo|diskutil\s+(?:erase|partition)\w*|mkfs(?:\.\w+)?|shutdown|reboot|tccutil\s+reset|terraform\s+destroy|git\s+(?:push|clean)|npm\s+publish|kubectl\s+delete|drop\s+(?:table|schema|database)|truncate\s+table)(?:\s|$)")
# Also handle developer tools whose command name alone is ordinary. A local
# build, emulator start, dependency update or deployment preview needs no tap.
_RELEASE = re.compile(
    r"(?i)(?:^|[\s;&|/])(?:"
    r"gh\s+(?:repo\s+(?:delete|rename|transfer)|release\s+(?:create|delete|upload)|pr\s+merge|api\b[^\n;&|]*\s(?:--method|-X)\s*(?:POST|PUT|PATCH|DELETE))|"
    r"(?:vercel|netlify|netlify-cli)(?:@[\w.^~-]+)?\s+deploy|firebase\s+hosting:channel:deploy|"
    r"(?:netlify|netlify-cli)\b[^\n;&|]*\s--prod(?:uction)?|vercel\s+--prod(?:uction)?|"
    r"(?:firebase|wrangler|fly(?:ctl)?|sls|serverless|gcloud\s+(?:app|run|functions)|supabase\s+functions)\s+(?:deploy|delete|publish|destroy)|"
    r"aws\s+(?:s3\s+(?:rm|rb|mv)|[a-z0-9-]+\s+(?:delete|terminate|destroy)-[\w-]+)|"
    r"(?:terraform|tofu)\s+(?:apply|destroy)|"
    r"kubectl\s+(?:apply|replace|delete|patch|scale)|"
    r"docker\s+(?:(?:image\s+|compose\s+)?push|(?:buildx\s+)?build\b[^\n;&|]*\s--push(?:=true)?|(?:system|volume)\s+prune|compose\s+down\b[^\n;&|]*\s(?:-v|--volumes))|"
    r"(?:pnpm|yarn|bun|cargo)\s+publish|twine\s+upload|"
    r"xcodebuild\b[^\n;&|]*\s-uploadToAppStore|simctl\s+(?:erase|delete)|"
    r"(?:prisma\s+migrate\s+reset|supabase\s+db\s+(?:reset|push)|rails\s+db:(?:drop|reset))"
    r")(?:\s|$|[;&|])")
# Explicit project release commands. Only evaluate real program arguments,
# not quoted documentation, commit messages or the word 'deploy' in a path.
_UPLOAD = re.compile(
    r"(?i)(?:^|[\s;&|/])(?:"
    r"clasp(?:@[\w.^~-]+)?\s+(?:push|deploy|redeploy|undeploy|version|create-version|(?:create|update|delete)-deployment)|"
    r"(?:npm\s+run(?:-script)?|(?:pnpm|yarn|bun)(?:\s+run)?|make)\s+(?:deploy|publish|release)(?:[:-](?:prod(?:uction)?|live|public|staging))?|"
    r"wrangler\s+pages\s+(?:deploy|publish|project\s+delete)|"
    r"(?:altool|notarytool)\s+(?:--upload-app|submit)|"
    r"fastlane\s+(?:pilot\s+upload|deliver|upload_to_(?:testflight|app_store))"
    r")(?:\s|$|[;&|])")


_CLASP_FLAGS = re.compile(r"(?i)(?:^|[\s;&|/])clasp(?:@[\w.^~-]+)?\s+-")


_VERCEL = re.compile(r"(?i)(?:^|[\s;&|/])(?:vercel|vc)(?:@[\w.^~-]+)?(?=\s|$|[;&|])")
_ARCHIVE = re.compile(r"(?i)(?:^|[\s;&|/])xcodebuild\b[^\n;&|]*\s-exportArchive(?:\s|$|[;&|])")
_RELEASE_ACTIONS = (_DANGER, _RELEASE, _UPLOAD, _CLASP_FLAGS, _VERCEL, _ARCHIVE)


def _publishes_project(program, tokens):
    """Vercel publishes a preview even without a subcommand. A build stays local."""
    if program in {"npx", "pnpm", "yarn", "bunx", "bun", "npm"}:
        pos = next((i for i, arg in enumerate(tokens)
                    if not arg.startswith("-") and arg not in {"dlx", "x", "exec"}), None)
        if pos is None:
            return False
        program, tokens = tokens[pos], tokens[pos + 1:]
    if not _VERCEL.fullmatch(os.path.basename(program)):
        return False
    if any(arg in ("-h", "--help", "-v", "--version") for arg in tokens):
        return False
    if tokens[:1] == ["env"]:
        return len(tokens) > 1 and tokens[1] not in {"ls", "list", "help"}
    if tokens and tokens[0] in {"build", "dev", "pull", "inspect", "logs", "ls", "list", "whoami", "help", "link", "open"}:
        return False
    return True


def _important_command(cmd, cwd=None):
    if not any(pattern.search(cmd) for pattern in _RELEASE_ACTIONS):
        return False
    parsed, unread = permissions.scan(cmd), []
    if not parsed or not parsed.get("progs") or parsed.get("heredoc"):
        try:   # text written to a file or edited by a script is not run
            import super_look
            ran, unread = super_look.programs(cmd, config.work_dir(), cwd)
        except Exception:
            return True
        parsed = {"progs": ran}
    if any(pattern.search(text) for text in unread for pattern in _RELEASE_ACTIONS):
        return True
    if "|" in cmd and any(p in permissions.SHELLS and ("-s" in a or all(x.startswith(("-", "/dev/")) for x in a)) for p, a in parsed["progs"]):
        return True
    # A commit message, search query or printed example isn't a deployment.
    # Subcommands and chained programs are separately included in scan().
    for program, args in parsed["progs"]:
        if program in {"echo", "printf", "rg", "grep", "cat", "less"}:
            continue
        if program == "xcrun" and len(args) == 3 and args[0] == "simctl" and args[1] in ("shutdown", "erase", "delete") and args[2].lower() not in ("all", "unavailable"):
            continue  # one simulator is a test device, not the Mac and not an original
        if program in ("npx", "wrangler", "npm", "pnpm") and "--dry-run" in args:
            continue
        if program == "git" and permissions._git_args(args)[:1] == ["commit"]:
            continue
        tokens = [word if not any(c.isspace() for c in word) else "_" for word in args]
        line = " ".join([program, *tokens])
        if _publishes_project(program, tokens):
            return True
        if any(pattern.search(line) for pattern in (_DANGER, _RELEASE, _UPLOAD, _ARCHIVE)):
            return True
        if _CLASP_FLAGS.search(line):
            # A project/config parameter can come before the actual action.
            for pos, word in enumerate([program, *tokens]):
                if re.fullmatch(r"clasp(?:@[\w.^~-]+)?", os.path.basename(word), re.I):
                    if any(_UPLOAD.fullmatch("clasp " + arg) for arg in tokens[pos:] if not arg.startswith("-")):
                        return True
        # Keep the conservative match for embedded shell/code and SQL strings.
        if "_" in tokens and any(pattern.search(" ".join(args)) for pattern in _RELEASE_ACTIONS):
            return True
    return False


RECORDS = "plop 의 실제 작업 기록을 직접 열어요."
RECORDS_TOLD = "작업 기록: 읽기 전용으로 여는 길을 알려 줌"
RECORDS_SAY = ("plop 이 쓰고 있는 작업 기록을 고칠 수 있게 열려고 했어요. 보기만 할 때는 읽기 전용으로 여세요. 묻지 않고 바로 돼요: "
               "sqlite3 -readonly <길> \"SELECT …\", 파이썬은 sqlite3.connect(\"file:<길>?mode=ro\", uri=True). "
               "지금 상태는 http://127.0.0.1:8787/state, 일 하나는 /jobs/<번호> 로도 볼 수 있어요. "
               "plop 코드로 돌려 보려면(store.Store) 임시 폴더로 사본을 떠서 그것을 여세요. "
               "정말 기록을 고쳐야 하는 일이면 같은 명령을 한 번 더 하세요. 그때는 사용자에게 물어요.")
PAGE = "실제로 쓰고 있는 plop 화면을 눌러요."
PAGE_TOLD = "plop 화면: 누르지 않고 보는 길을 알려 줌"
PAGE_SAY = ("사용자가 쓰고 있는 진짜 plop 화면을 누르거나 바꾸려고 했어요. 보기만 하는 것은 묻지 않고 바로 돼요: 찍기 도구의 사진, --text, --perf, "
            "값만 읽는 --js(querySelector 로 찾아 글·크기·색을 읽기). 눌러 보며 확인하려면 진짜 대신 "
            "web/index.html 을 --fixture workbench 로 열거나(서버에 붙지 않아요), 빈 자료 폴더로 다른 포트에 켠 사본 서버를 누르세요. "
            "꼭 진짜 화면을 눌러야 하는 일이면 같은 명령을 한 번 더 하세요. 그때는 사용자에게 물어요.")
PLOP = "맡긴 일이 plop 에 바꾸는 요청을 보내요."
PLOP_TOLD = "plop 서버: 맡긴 일이 직접 바꾸지 않는 길을 알려 줌"
PLOP_SAY = ("맡긴 일에서는 돌고 있는 plop 서버에 바꾸는 요청을 보낼 수 없어요. 사용자가 허락해도 서버가 거절해요. 보기(GET)는 그대로 돼요. "
            "서버 코드를 고쳐 다시 켜야 하면 끝맺는 말에 `다시 켜기: 필요` 한 줄을 넣으세요. 다른 일이 없을 때 plop 이 스스로 켜요. "
            "일을 맡기거나 멈추는 것은 plop 도구로 하고, 눌러 보는 시험은 빈 자료 폴더로 다른 포트에 켠 사본에서 하세요.")
TELL = {RECORDS: (RECORDS_TOLD, RECORDS_SAY), PAGE: (PAGE_TOLD, PAGE_SAY), PLOP: (PLOP_TOLD, PLOP_SAY)}   # 처음 한 번은 묻지 않고 될 길을 알려 주는 것
NEVER = {PLOP}   # 허락해도 되지 않는 것: 몇 번을 해도 묻지 않고 길만 알려 준다
CHECK_TOLD = "확인 중: 묻지 않고 다른 길을 알려 줌"
CHECK_SAY = ("결과를 확인하는 동안에는 사용자에게 묻지 않아서 이 동작은 하지 않았어요. 까닭: %s "
             "속이 다 보이는 명령은 묻지 않고 바로 돼요. 돌려 봐야 아는 자리(mktemp, 변수에 담은 폴더)로 가서 프로그램을 돌리지 말고, "
             "검토 상자 안에 이름을 정한 폴더를 만들어 전체 경로를 그대로 적고, 한두 가지씩 나눠서 다시 해 보세요. "
             "그래도 안 되면 다른 길로 보고, 볼 길이 없으면 그 기준만 '확인 못 함'으로 적으세요.")
_DB_FILE = re.compile(r"(?i)(?:[^\s\"'\x60;|&<>()=,{}\[\]?]*/)?%s(?![\w.-])" % oldnames.DB_RE)
_DB_LOOK = {"ls", "du", "wc", "file", "test", "echo", "printf", "sqlite3", "cp"}
_DB_ELSE = {"env", "xargs", "eval", "sudo", "node", "deno", "bun", "ruby", "perl", "php", "osascript", "swift", "awk",
            "sh", "bash", "zsh", "dash", "ksh"}
_DB_CHANGE = re.compile(r"(?i)\battach\b|\bStore\s*\(|\bshutil\b|\bsubprocess\b|\bopen\s*\(|\bPath\s*\(|write_(?:text|bytes)|\bos\.(?:system|popen|exec\w*|spawn\w*|remove|unlink|rename|replace|truncate)\b"
                        r"|executescript|\bctypes\b|\b(?:exec|eval|__import__|importlib)\b|\.(?:restore|import|read|load|shell|system|excel|once|output|open)\b")


def _records_only_read(cmd, cwd):
    """The command opens plop's records only for reading, and is not important in any other way."""
    total, opens = len(_DB_FILE.findall(cmd)), re.findall(r"\bconnect\s*\(([^\n]*)", cmd)
    if not total or _DB_CHANGE.search(cmd) or any("mode=ro" not in rest for rest in opens):
        return False
    parsed = permissions.scan(cmd)
    if not parsed or any(_DB_FILE.search(w) for w in parsed["writes"]) or any(n in _DB_ELSE for n, _ in parsed["progs"]):
        return False
    python = False
    for name, args in parsed["progs"]:
        if name in ("python", "python3"):
            python = True
            continue
        at = [i for i, a in enumerate(args) if _DB_FILE.search(a)]
        if at and (name not in _DB_LOOK or (name == "cp" and at != [len(args) - 2]) or (
                name == "sqlite3" and ("-readonly" not in args and "mode=ro" not in args[at[0]] or permissions.SQL_OUT.search("\n".join(args))))):
            return False
        total -= sum(len(_DB_FILE.findall(args[i])) for i in at)
    if total > 0 and not (python and opens):   # 남은 것은 파이썬 글 속: 읽기 전용 connect 로만 열 때
        return False
    plain = _DB_FILE.sub("/tmp/plop-records.sqlite", cmd)   # 자료 파일만 빼고 보면 어떤 명령인가
    cat = permissions.classify("Bash", {"command": plain}, config.work_dir(), cwd=cwd)[0]
    return check(cat, "Bash", {"command": plain}, cwd)[0] == "allow"


_TOOL_CHANGE = re.compile(
    r"(?i)(?:^|[._/-])(?:(?:delete|destroy|permanently_delete|erase|remove)_(?:records?|files?|folders?|repository|repos?|projects?|messages?|accounts?|databases?|tables?|users?|resources?)|"
    r"grant_access|set_permissions|make_public|share_publicly|invite_users?|send_(?:message|email|draft)|deploy_production|publish_release)(?:$|[._/-])")
_BUILDS = {"__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".swiftpm-cache", ".tsbuildinfo",
           ".parcel-cache", ".next", ".turbo", "DerivedData", ".build", "node_modules"}


def cleanup(command, cwd):
    """Allow one literal cache target, never patterns, roots, scripts or links."""
    if not isinstance(cwd, str) or not os.path.isabs(cwd) or re.search(r"[$*?;<>&|\x00\n\x60{}~\[\]]", command):
        return False
    try:
        parts = shlex.split(command)
    except ValueError:
        return False
    if len(parts) < 2 or parts[0] not in ("rm", "/bin/rm", "rmdir", "/bin/rmdir", "unlink"):
        return False
    if not all(re.fullmatch(r"-[frR]+|--", word) for word in parts[1:-1]):
        return False
    target = parts[-1].rstrip("/")
    if not target or target.startswith("-") or {"..", "."} & set(target.removeprefix("./").split("/")):
        return False
    absolute = os.path.abspath(os.path.join(cwd, target))
    path = os.path.realpath(absolute)
    if (os.path.islink(absolute) or path == os.path.realpath(cwd)
            or any(os.path.lexists(os.path.join(path, marker)) for marker in (".git", ".hg", ".svn"))):
        return False
    base = os.path.basename(absolute)
    if os.path.dirname(path) == os.path.realpath(cwd) and base in _BUILDS:
        return True
    # The shared workshop/tmp can contain several independent projects.
    # Its name alone is never sufficient to treat the whole tree as disposable.
    return (os.path.dirname(path) == os.path.realpath(tempfile.gettempdir())
            and bool(re.fullmatch(r"plop-[-\w]{6,}", base)))


def _calls_plop(cmd, cwd):
    """A job may read the running server, never change it: the server refuses."""
    try:
        import super_look
        return super_look.calls_plop(cmd, config.work_dir(), cwd)
    except Exception:
        return False


def check(cat, name="", ti=None, cwd=None):
    """Return (decision, reason). Never promote an operating system refusal."""
    ti = ti if isinstance(ti, dict) else {}
    if cat in BLOCK:
        return "block", None
    cmd = str(ti.get("command") or "")
    if cat in ("secret", "system"):
        from super_routine import routine
        if routine(cat, name, ti, cwd) and not _important_command(cmd, cwd):
            return "allow", None
    if cat == "servers":
        if not permissions.every_stop(cat, name, ti, level="auto"):
            return "allow", None
    if cat == "delete" and name == "Bash" and cleanup(cmd, cwd):
        return "allow", None
    if cat in CONFIRM:
        if cat in ("system", "secret") and re.search(r"(?i)(?:\b%s\b|/data/[\w.*-]+\.db\b)" % oldnames.DB_RE, cmd):
            return ("allow", None) if name == "Bash" and _records_only_read(cmd, cwd) else ("ask", RECORDS)
        if name == "Bash" and "tools/appshot.mjs" in cmd and permissions._self_hit(cmd):
            return "ask", PAGE
        if cat == "system" and name == "Bash" and permissions._self_hit(cmd) and _calls_plop(cmd, cwd):
            return "ask", PLOP
        return "ask", CONFIRM[cat]
    if _PURCHASE.search(name) or (cat in ("apps", "press", "tools") and
            _PURCHASE.search(" ".join(str(ti.get(k) or "") for k in ("action", "label", "title", "target")))):
        return "ask", "결제나 송금은 금액과 대상을 직접 확인해야 해요."
    if _TOOL_CHANGE.search(name):
        return "ask", "원본이나 다른 사람의 접근 권한에 영향을 줄 수 있어요. 대상을 확인해 주세요."
    if cmd and (name == "Bash" or str(name).startswith("mcp__")) and _important_command(cmd, cwd):
        return "ask", "시스템이나 외부 서비스에 영향을 줄 수 있는 명령이에요."
    return "allow", None


def important_text(kind, text):
    return kind in ("Mac에서 직접", "보내기") or permissions._every_text_hit(text) or bool(
        _DANGER.search(text) or _RELEASE.search(text) or _UPLOAD.search(text) or _ARCHIVE.search(text) or _PURCHASE.search(text) or re.search(
            r"관리자 권한|보안 설정|권한 변경|강제 종료|배포|외부 공개|공개 링크|메일 발송|서버 재시작|송금", text))
