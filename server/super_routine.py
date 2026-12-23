"""Narrow second pass for Super's system/secret warnings.

Match the complete invocation. A harmless word, file extension or localhost
address alone never authorizes the rest of a command. No command is executed.
"""
import ast
import json
import os
import re
from urllib.parse import urlsplit

import oldnames
import permissions as perm


def _path(name, cwd):
    return os.path.abspath(os.path.join(cwd or "/", os.path.expanduser(name)))


def _scratch(path):
    """Gemini stores ordinary artifacts and credentials under the same parent."""
    path = os.path.expanduser(path)
    base = os.path.expanduser("~/.gemini/antigravity-cli/brain/")
    if not path.startswith(base) or os.path.realpath(path) != path:
        return False
    rel = path[len(base):]
    return (not perm.SECRET.search(rel) and not perm.SECRET_FILE.search(rel)
            and bool(re.fullmatch(r"[\w-]+/scratch/(?:[\w-]+/)*[\w-][\w .-]*\.(?:png|jpe?g|webp|gif|heic|mp4|mov|pdf|txt|md|log|svg)", rel, re.I)))


def _artifact(name, cwd):
    """A captured image or a design-token source file is not a login token."""
    if _scratch(name):
        return True
    if not name or not cwd or ".." in name.split("/") or not os.path.isabs(cwd):
        return False
    p = _path(name, cwd)
    parent, leaf = os.path.split(p)
    return bool(re.fullmatch(r"(?:[\w-]+[.-])?(?:design[-_]?)?tokens(?:\.[\w-]+)?\.(?:css|scss|less|sass|swift)", leaf, re.I)
                and not perm.SECRET.search(re.sub("tokens", "", leaf, flags=re.I))
                and not perm.SECRET.search(parent) and not perm._sys_path(p) and not perm._plop_guard(p)
                and not perm._blocked(p) and not os.path.islink(p) and os.path.realpath(parent) == parent)


def _ordinary(path, cwd):
    """An output must not redirect through a link to a protected location."""
    if not path or (not os.path.isabs(path) and not cwd) or re.search(r"[\x00$*?{}<>|\x60\[\]]", path) or ".." in path.split("/"):
        return False
    p = _path(path, cwd)
    if _scratch(p):
        return True
    for candidate in (p, os.path.realpath(p)):
        if (perm.SECRET.search(candidate) or perm.SECRET_FILE.search(candidate)
                or perm._sys_path(candidate) or perm._plop_guard(candidate)
                or perm._blocked(candidate)):
            return False
    return not os.path.islink(p)


def _local(url, preview=False):
    parts = urlsplit(url)
    if parts.scheme != "http" or not re.fullmatch(r"(?:localhost|127\.0\.0\.1|\[::1\]):[0-9]{1,5}", parts.netloc):
        return False
    if parts.netloc not in perm.SELF and not preview:
        return False
    return (0 < parts.port <= 65535
            and parts.query in ("", "desktop=1", "desktop=0")
            and bool(re.fullmatch(r"/?(?:health|state|desktop|workbench|jobs(?:/\d+(?:/file)?)?)?", parts.path)))


def _query(args):
    args = [a for a in args if not re.fullmatch(r"-[sSfIq]+|--(?:silent|show-error|fail|head|fail-with-body)", a)]
    if len(args) == 1:
        return _local(args[0])
    # /workfolders is a lookup. /workfolders/remember changes a selection.
    if (len(args) == 3 and args[0] == "--json" and urlsplit(args[2]).path == "/workfolders" and args[2].endswith("/workfolders")
            and _local(args[2][:-len("workfolders")]) and args[1].startswith("{")):
        data = json.loads(args[1])
        return isinstance(data, dict) and not data.keys() - {"text", "project", "query", "browse", "thread", "room"}
    return False


# The normal shell reader cannot see that Python is just formatting JSON.
# Parse its syntax without importing or evaluating the user's code.
_FUNCS = {"print", "len", "str", "list", "tuple", "dict", "int", "bool", "set", "any", "all",
          "max", "min", "sum", "sorted", "enumerate", "range", "isinstance", "type", "repr"}
_METHODS = {"get", "items", "values", "keys", "split", "join", "strip", "lower", "upper",
            "startswith", "endswith", "append", "read", "readline"}
_ATTRS = {"sys.stdin", "json.load", "json.loads", "json.dumps", "os.walk", "os.path",
          "os.path.basename", "os.path.dirname", "os.path.splitext", "os.path.join", "os.path.exists",
          "os.path.isdir", "os.path.isfile", "os.path.getsize", "urllib.request", "urllib.request.urlopen"}


def _local_get(call, tree):
    if len(call.args) != 1 or any(k.arg != "timeout" for k in call.keywords):
        return False
    url = call.args[0]
    if isinstance(url, ast.Constant) and isinstance(url.value, str):
        return _local(url.value)
    # for path in ['/desktop', '/workbench']: urlopen('http://localhost:…' + path)
    if (isinstance(url, ast.BinOp) and isinstance(url.op, ast.Add) and isinstance(url.right, ast.Name)
            and isinstance(url.left, ast.Constant) and isinstance(url.left.value, str)):
        var = url.right.id
        writes = [n for n in ast.walk(tree) if isinstance(n, ast.Name) and n.id == var and isinstance(n.ctx, ast.Store)]
        for loop in ast.walk(tree):
            if (isinstance(loop, ast.For) and writes == [loop.target] and isinstance(loop.iter, (ast.List, ast.Tuple))
                    and call in ast.walk(loop) and not loop.orelse):
                return all(isinstance(v, ast.Constant) and isinstance(v.value, str)
                           and _local(url.left.value + v.value) for v in loop.iter.elts)
    return False


def _formatter(code):
    tree = ast.parse(code)
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            if any(a.asname or a.name not in {"sys", "json", "os", "os.path", "urllib.request"} for a in node.names):
                return False
        elif isinstance(node, (ast.ImportFrom, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef,
                               ast.Delete, ast.Lambda, ast.With, ast.NamedExpr)):
            return False
        elif isinstance(node, ast.Attribute):
            module = isinstance(node.value, ast.Name) and node.value.id in {"sys", "json", "os", "urllib"}
            if not isinstance(node.ctx, ast.Load) or ((module or node.attr not in _METHODS) and ast.unparse(node) not in _ATTRS):
                return False
        elif isinstance(node, ast.Name):
            if (node.id.startswith("__") or node.id in {"open", "eval", "exec", "compile", "globals", "locals", "getattr"}
                    or (node.id in _FUNCS and isinstance(node.ctx, ast.Store))):
                return False
        elif isinstance(node, ast.Call):
            fn = node.func
            if isinstance(fn, ast.Attribute):
                if fn.attr == "urlopen" and not _local_get(node, tree):
                    return False
            elif not isinstance(fn, ast.Name) or fn.id not in _FUNCS:
                return False
    return True


def _child(args, parsed, cmd):
    """Only a PID captured immediately after starting this command's own child."""
    if len(args) == 2 and args[0] in ("-INT", "-TERM", "-SIGINT", "-SIGTERM"):
        args = args[1:]
    if len(args) != 1:
        return False
    var = re.fullmatch(r"\$(?:\{(\w+)\}|(\w+))", args[0])
    if not var:
        return False
    name = var[1] or var[2]
    if name not in parsed["kids"] or len(re.findall(r"\b" + name + r"\s*=", cmd)) != 1:
        return False
    match = re.search(r"(?<![&>])&\s*" + name + r"=\$!(?=\s|;|$)", cmd)
    return bool(match and not re.search(r"\bkill\b[^;\n]*\$\{?" + name + r"\b", cmd[:match.start()]))


def _simulator(args):
    if len(args) < 3 or args[0] != "simctl" or not re.fullmatch(r"booted|[0-9A-Fa-f-]{36}", args[2]):
        return False
    return ((args[1] in {"boot", "bootstatus", "shutdown"} and len(args) <= 4)
            or (args[1] == "io" and len(args) >= 5 and args[3] in {"screenshot", "recordVideo"}))


# appshot runs arbitrary JavaScript. Only recognize inspection and navigation,
# never an API call, a form, an approval or a change of browser storage.
_DOM_METHODS = {
    "querySelector", "querySelectorAll", "getElementById", "getAttribute", "hasAttribute",
    "getBoundingClientRect", "getComputedStyle", "stringify", "slice", "trim", "includes", "find",
    "filter", "map", "join", "from", "keys", "values", "entries", "matches", "toFixed", "round",
    "if", "return", "click", "viewOpen", "setTimeout",
}
_ACTION = re.compile(
    r"(?i)allow|approve|permission|deny|confirm|grant|credential|auth|token|password|secret|"
    r"postmessage|messagehandler|submit|pay(?:ment)?\b|publish|deploy|delete|clear|remove|send(?:\b|_)|"
    r"reject|cancel|shutdown|restart|설정 변경|허용|승인|결제|송금|삭제|발송|권한 변경")
_NAV = re.compile(r"""data-(?:do|act)=['"]?(?:page|thread|look|tab|view|preview|panel|project|wbProject|back)\b""")


def _inspect(js):
    if (_ACTION.search(js) or re.search(
            r"(?i)\\|\x60|\$|://|(?:/api|/internal|/asks?)/|\.cookie|storage|location\s*=|"
            r"\b(?:fetch|eval|constructor|prototype|__proto__|function|import|xhr|xmlhttprequest|"
            r"navigator|globalThis|new|history|open|alert|WebSocket|beacon)\b|"
            r"\]\s*\(|\+\+|--|[+*/-]=|(?<![=!<>])=(?!=|>)[^;]*\b(?:fetch|eval)\b", js)):
        return False
    if re.search(r"\bclick\b", js) and (not _NAV.search(js) or re.search(r"\]\s*,", js)):
        return False
    if "viewOpen" in js and not re.search(r"""src\s*:\s*['"]/jobs/\d+/file['"]""", js):
        return False
    if re.search(r"(?<![=!<>])=(?!=|>)", re.sub(
            r"""'[^']*'|"[^"]*"|\b(?:let|const|var)\s+\w+\s*=""", "", js)):
        return False
    return all(word in _DOM_METHODS for word in re.findall(r"\b(\w+)\s*(?:\?\.)?\s*\(", js))


def _steps(text):
    for item in re.split(r";\s*(?=(?:wait|click|tap|type|key|scroll|url|js|launch|swipe|open)\b)", text):
        words = item.strip().split(None, 1)
        if len(words) < 2:
            return False
        action, value = words
        if action == "wait" and value.isdigit():
            continue
        if action == "js" and _inspect(value):
            continue
        if action == "click" and _NAV.search(value) and not _ACTION.search(value) and not re.search(r"[,;:>~+]", value):
            continue
        return False
    return True


def _shot(args, cwd):
    if len(args) < 3:
        return False
    path = _path(args[0], cwd)
    original = os.path.join(perm.SELF_DIR, "tools", "appshot.mjs")
    if not (os.path.realpath(path) == path and os.path.isfile(path) and
            (path == original or (path.endswith("/tools/appshot.mjs") and
             re.search(r"/plop-고치기사본/\d+/%s/tools/appshot\.mjs$" % oldnames.BOX_RE, path) and
             os.path.getsize(path) == os.path.getsize(original) and perm._own_tool(path)))):
        return False
    if args[1] == "보기":
        url, flags = args[2], args[3:]
    elif len(args) >= 6 and args[2] in ("전", "후", "영상") and args[4] == "web" and _ordinary(args[1], cwd):
        url, flags = args[5], args[6:]
    else:
        return False
    if not (_local(url, preview=True) or (not urlsplit(url).scheme and
            urlsplit(url).path.endswith((".htm", ".html")) and _ordinary(urlsplit(url).path, cwd))):
        return False
    it = iter(flags)
    for flag in it:
        if flag == "--perf":
            continue
        value = next(it, "")
        if not value:
            return False
        if flag in ("--steps", "--js"):
            if not (_steps(value) if flag == "--steps" else _inspect(value)):
                return False
        elif flag == "--fixture":
            if value != "workbench" or not _path(url, cwd).endswith("/web/index.html") or urlsplit(url).scheme:
                return False
        elif flag == "--png":
            if not value.endswith(".png") or not _ordinary(value, cwd):
                return False
        elif flag == "--theme" and value in ("light", "dark"):
            continue
        elif flag not in ("--w", "--h", "--wait", "--text", "--dpr", "--secs") or not re.fullmatch(r"\d+(?:\.\d+)?", value):
            return False
    return True


def _patch_check(parsed, cmd, cwd):
    """Validate a local patch and its metadata without applying it."""
    if (parsed["writes"] or parsed["vars"] or parsed["kids"] or parsed["tainted"]
            or re.search(r"[$\x60|;<>\\{}\n*?()]|(?<!&)&(?!&)|\b\w+=", cmd)):
        return False
    checked = False

    def patch(arg):
        if arg.startswith("-") or ".." in arg.split("/") or not arg.endswith((".diff", ".patch")):
            return False
        p = _path(arg, cwd)
        if os.path.realpath(p) != p:
            return False
        # fixws saves the applied source diff alongside protected job state.
        if os.path.basename(os.path.dirname(p)) == "fixws" and re.fullmatch(r"[0-9]+\.diff", os.path.basename(p)):
            return os.path.dirname(os.path.dirname(p)) in perm._plop_data_dirs()
        return _ordinary(arg, cwd)

    for name, args in parsed["progs"]:
        if name == "cd" and len(args) == 1 and not args[0].startswith("-") and _ordinary(args[0], cwd):
            cwd = _path(args[0], cwd)
        elif name == "git" and args[:1] == ["apply"] and len(args) >= 3:
            flags = args[1:-1]
            if ("--check" not in flags or not set(flags) <= {"--check", "--reverse", "-R", "--stat",
                                                              "--summary", "--numstat", "--verbose", "-v"}
                    or not patch(args[-1])):
                return False
            checked = True
        elif name == "shasum" and args[:-1] == ["-a", "256"] and patch(args[-1]):
            continue
        elif name == "stat":
            paths = list(args)
            while len(paths) >= 2 and paths[0] in {"-f", "-t"} and paths[1].startswith("%"):
                paths = paths[2:]
            if not paths or any(p.startswith("-") or not (patch(p) or _ordinary(p, cwd)) for p in paths):
                return False
        elif name != "echo":
            return False
    return checked


def _routine(cmd, cwd, cat):
    parsed = perm.scan(cmd)
    if not parsed or not parsed["progs"] or parsed["subs"] or parsed["heredoc"] or len(parsed["progs"]) > 64:
        return False
    if (perm.KEYBOX.search(cmd) or perm._plop_secret(cmd) or perm._blocked(cmd)
            or perm.DEL_CODE.search(cmd) or any(f in cmd for f in perm.GUARD_FILES)
            or re.search(r"\$\(|\x60|(?<!\d)<(?![=<])|\b(?:DYLD_\w+|NODE_OPTIONS|APPSHOT_\w+|BASH_ENV|PYTHONPATH|PATH)=", cmd)):
        return False
    # Never trust a program just because a custom path has the same basename.
    if any("/" in h and os.path.dirname(h) not in {"/bin", "/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"}
           for h in parsed["heads"]):
        return False
    artifact = False
    for w in perm._path_words(parsed):
        if perm._secret_word(w) or perm.SECRET_FILE.search(w):
            if not _artifact(w, cwd):
                return False
            artifact = True
    if cat == "secret" and not artifact:
        return False
    if cat == "system" and any(n == "git" and a[:1] == ["apply"] for n, a in parsed["progs"]):
        return _patch_check(parsed, cmd, cwd)
    matched = artifact
    for name, args in parsed["progs"]:
        if any(a.startswith(("--pre", "--files-from", "--rawfile", "--slurpfile")) or a in ("-f", "--file")
               for a in args if name in {"rg", "grep", "jq"}):
            return False
        if name == "cd" and len(args) == 1 and _ordinary(args[0], cwd):
            cwd = _path(args[0], cwd)
        elif name == "curl" and _query(args):
            matched = True
        elif name == "node" and _shot(args, cwd):
            matched = True
        elif (name == "bash" and len(args) == 3 and args[1] == "shot" and _ordinary(args[2], cwd)
              and _path(args[0], cwd) == os.path.join(perm.SELF_DIR, "tools", "newapp", "newapp.sh")
              and not os.path.islink(_path(args[0], cwd)) and "NEWAPP_CONFIG=" not in cmd):
            matched = True
        elif name in ("python3", "python") and len(args) == 2 and args[0] == "-c" and _formatter(args[1]):
            matched |= perm._plop_text(args[1]) or perm._self_hit(args[1])
        elif name == "kill" and _child(args, parsed, cmd):
            matched = True
        elif name in ("python3", "python") and args and parsed["kids"] and re.fullmatch(
                r"(?:mock|test|demo|preview)[\w-]*\.py", args[0]) and not perm.script_cat(_path(args[0], cwd)):
            pass
        elif name == "xcrun" and _simulator(args):
            if args[1] == "io" and not _ordinary(args[-1], cwd):
                return False
        elif name == "xcodebuild" and set(args) & {"build", "test", "build-for-testing", "test-without-building"}:
            if any(a in ("-exportArchive", "-uploadToAppStore", "-allowProvisioningUpdates") for a in args):
                return False
        elif name == "cp" and len(args) == 2 and all(a.endswith(".swift") and _ordinary(a, cwd) for a in args):
            pass
        elif (name == "defaults" and args[:3] == ["write", "com.apple.iphonesimulator", "ConnectHardwareKeyboard"]
              and args[3:] in (["-bool", "false"], ["-bool", "true"])):
            matched = True
        elif (name == "sips" and artifact and ("-g" in args or args[:3] == ["-s", "format", "png"])
              and not set(args) & {"--js", "-j"} and all(_ordinary(a, cwd) for a in args if "/" in a)):
            pass
        elif name in {"true", "exit", "echo", "ls", "cat", "wc", "head", "tail", "grep", "rg", "stat", "pwd",
                      "sleep", "wait", "defaults", "cut", "sort", "uniq", "jq"} and perm._read_prog(name, args):
            pass
        else:
            return False
    return matched and all(w == "/dev/null" or (w.endswith((".log", ".txt", ".png")) and _ordinary(w, cwd))
                           for w in parsed["writes"])


def routine(cat, name, ti, cwd):
    """If parsing fails, use the existing important-action prompt."""
    try:
        if name == "Bash":
            return _routine(str(ti.get("command") or ""), cwd, cat)
        if cat == "secret" and name in {"Read", "Write", "Edit", "MultiEdit"}:
            return _artifact(str(ti.get("file_path") or ""), cwd)
    except (OSError, ValueError, TypeError, SyntaxError, RecursionError, OverflowError):
        return False
    return False
