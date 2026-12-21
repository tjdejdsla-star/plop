"""Exceptions at plop's approval boundary, independent of macOS permissions."""
import os
import re
import shlex
import tempfile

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


def _important_command(cmd):
    if not any(pattern.search(cmd) for pattern in _RELEASE_ACTIONS):
        return False
    import permissions
    parsed = permissions.scan(cmd)
    if not parsed or not parsed.get("progs"):
        return True
    if parsed.get("heredoc") or ("|" in cmd and any(p in permissions.SHELLS for p, _ in parsed["progs"])):
        return True
    # A commit message, search query or printed example isn't a deployment.
    # Subcommands and chained programs are separately included in scan().
    for program, args in parsed["progs"]:
        if program in {"echo", "printf", "rg", "grep", "cat", "less"}:
            continue
        if (program == "xcrun" and len(args) == 3 and args[:2] == ["simctl", "shutdown"]
                and re.fullmatch(r"booted|[0-9a-fA-F-]{36}", args[-1])):
            continue  # shutting down one simulator does not shut down the Mac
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


def check(cat, name="", ti=None, cwd=None):
    """Return (decision, reason). Never promote an operating system refusal."""
    ti = ti if isinstance(ti, dict) else {}
    if cat in BLOCK:
        return "block", None
    cmd = str(ti.get("command") or "")
    if cat in ("secret", "system"):
        from super_routine import routine
        if routine(cat, name, ti, cwd) and not _important_command(cmd):
            return "allow", None
    if cat == "servers":
        import permissions
        if not permissions.every_stop(cat, name, ti, level="auto"):
            return "allow", None
    if cat == "delete" and name == "Bash" and cleanup(cmd, cwd):
        return "allow", None
    if cat in CONFIRM:
        if cat in ("system", "secret") and re.search(r"(?i)(?:\bhub\.db\b|/data/[\w.*-]+\.db\b)", cmd):
            return "ask", "플롭의 실제 작업 기록을 직접 열어요."
        return "ask", CONFIRM[cat]
    if _PURCHASE.search(name) or (cat in ("apps", "press", "tools") and
            _PURCHASE.search(" ".join(str(ti.get(k) or "") for k in ("action", "label", "title", "target")))):
        return "ask", "결제나 송금은 금액과 대상을 직접 확인해야 해요."
    if _TOOL_CHANGE.search(name):
        return "ask", "원본이나 다른 사람의 접근 권한에 영향을 줄 수 있어요. 대상을 확인해 주세요."
    if cmd and (name == "Bash" or str(name).startswith("mcp__")) and _important_command(cmd):
        return "ask", "시스템이나 외부 서비스에 영향을 줄 수 있는 명령이에요."
    return "allow", None


def important_text(kind, text):
    import permissions
    return kind in ("Mac에서 직접", "보내기") or permissions._every_text_hit(text) or bool(
        _DANGER.search(text) or _RELEASE.search(text) or _UPLOAD.search(text) or _ARCHIVE.search(text) or _PURCHASE.search(text) or re.search(
            r"관리자 권한|보안 설정|권한 변경|강제 종료|배포|외부 공개|공개 링크|메일 발송|서버 재시작|송금", text))
