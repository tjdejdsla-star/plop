# -*- coding: utf-8 -*-
"""plop 의 사람에게 보이는 한국어 글을 모아 사전 원문 목록을 만든다 (i18n-1210).

    python3 -I tools/i18n/extract.py [plop 폴더] [--out locales/_source.json]

- 파이썬: 글자열 상수 가운데 한글이 든 것. 입력 맞추기용(비교·정규식·startswith·set 낱말)·기록(print·log)·설명글은 뺀다.
  "%s"·"{}"·f"{x}" 자리는 {1} {2} … 로 바꿔 틀(template)로 적는다.
- 웹: web/*.html, host/web/*.src.html 의 화면 글과 JS 글자열, web/**/*.js 의 글자열(`${x}` 자리 포함).
- 결과: {"원문": {"where": ["파일:줄", …], "kind": "py|web"}} — 사전(locales/<언어>.json)을 채울 차례표.
"""
import ast, json, os, re, sys

HAN = re.compile(r"[가-힣]")
SKIP_CALL = {"compile", "search", "match", "fullmatch", "findall", "finditer", "sub", "subn", "split",
             "startswith", "endswith", "count", "find", "index", "rfind", "replace", "strip", "lstrip", "rstrip",
             "print", "debug", "info", "warning", "exception", "_log", "log", "_plan_log", "add_argument",
             "frozenset", "set", "getattr", "hasattr", "strftime", "strptime", "encode", "decode", "_josa"}
SKIP_RECV = {"re", "log", "logger", "logging"}
SKIP_DIRS = {".git", "__pycache__", "data", "tests", "vendor", "backup", "bundle", "node_modules", "fonts", "tools", "mine", "tunnel"}
PH = re.compile(r"%(?:\([^)]*\))?[-+ #0]*\d*(?:\.\d+)?[sdifr%]|\{[^{}]*\}")


def canon_pct(s):
    """'%s 개 %(n)d' → '{1} 개 {2}' ('%%' 는 '%')."""
    n = [0]

    def rep(m):
        t = m.group(0)
        if t == "%%":
            return "%"
        n[0] += 1
        return "{%d}" % n[0]
    return re.sub(r"%(?:\([^)]*\))?[-+ #0]*\d*(?:\.\d+)?[sdifr%]", rep, s)


def canon_fmt(s):
    n = [0]

    def rep(m):
        n[0] += 1
        return "{%d}" % n[0]
    s = s.replace("{{", "\x01").replace("}}", "\x02")
    s = re.sub(r"\{[^{}]*\}", rep, s)
    return s.replace("\x01", "{").replace("\x02", "}")


def _fname(c):
    f = c.func
    if isinstance(f, ast.Attribute):
        return f.attr, (f.value.id if isinstance(f.value, ast.Name) else "")
    return (f.id if isinstance(f, ast.Name) else ""), ""


def py_file(path, rel, out):
    try:
        tree = ast.parse(open(path, encoding="utf-8").read())
    except Exception:
        return
    docs = set()
    for n in ast.walk(tree):
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Module)) and n.body \
                and isinstance(n.body[0], ast.Expr) and isinstance(n.body[0].value, ast.Constant):
            docs.add(id(n.body[0].value))
    stack = []

    def skip_ctx():
        par = stack[-2] if len(stack) > 1 else None
        if isinstance(par, (ast.Set,)):
            return True
        if isinstance(par, ast.Dict) and any(k is stack[-1] for k in par.keys):
            return True
        for p in reversed(stack[:-1]):
            if isinstance(p, ast.Compare):
                return True
            if isinstance(p, ast.Call):
                name, recv = _fname(p)
                if name in SKIP_CALL or recv in SKIP_RECV:
                    return True
                if name == "write" and recv == "" :
                    pass
                if name == "write" and isinstance(p.func, ast.Attribute) and "stderr" in ast.unparse(p.func):
                    return True
                break
            if isinstance(p, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)):
                break
        return False

    def add(text, line):
        t = text.strip()
        if not HAN.search(t) or len(t) > 600:
            return
        out.setdefault(t, {"where": [], "kind": "py"})
        if len(out[t]["where"]) < 4:
            out[t]["where"].append("%s:%d" % (rel, line))

    def visit(n):
        stack.append(n)
        if isinstance(n, ast.JoinedStr):
            if not skip_ctx():
                parts, k = [], 0
                for v in n.values:
                    if isinstance(v, ast.Constant):
                        parts.append(str(v.value))
                    else:
                        k += 1
                        parts.append("{%d}" % k)
                add("".join(parts), n.lineno)
            stack.pop()
            return
        if isinstance(n, ast.BinOp) and isinstance(n.op, ast.Add) and not (len(stack) > 1 and isinstance(stack[-2], ast.BinOp) and isinstance(stack[-2].op, ast.Add)):
            # "끝남 " + _ago(t) 처럼 이어 붙인 글 → '끝남 {1}' 틀
            pieces, flat = [], [n]
            while flat:
                x = flat.pop(0)
                if isinstance(x, ast.BinOp) and isinstance(x.op, ast.Add):
                    flat[:0] = [x.left, x.right]
                else:
                    pieces.append(x)
            if any(isinstance(x, ast.Constant) and isinstance(x.value, str) and HAN.search(x.value) for x in pieces) and not skip_ctx():
                parts, k = [], 0
                for x in pieces:
                    if isinstance(x, ast.Constant) and isinstance(x.value, str):
                        parts.append(x.value)
                    else:
                        k += 1
                        parts.append("{%d}" % k)
                if k:
                    add("".join(parts), n.lineno)
        if isinstance(n, ast.Constant) and isinstance(n.value, str) and id(n) not in docs and HAN.search(n.value):
            par = stack[-2] if len(stack) > 1 else None
            if not skip_ctx():
                v = n.value
                if True:
                    if isinstance(par, ast.BinOp) and isinstance(par.op, ast.Mod) and par.left is n:
                        add(canon_pct(v), n.lineno)
                    elif isinstance(par, ast.Attribute) and par.attr == "format":
                        add(canon_fmt(v), n.lineno)
                    else:
                        add(v, n.lineno)
        for c in ast.iter_child_nodes(n):
            visit(c)
        stack.pop()
    visit(tree)


JS_STR = re.compile(r"""'((?:[^'\\\n]|\\.)*)'|"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\]|\\.)*)`""", re.S)
TAG_TXT = re.compile(r">([^<>]*[가-힣][^<>]*)<")
ATTR = re.compile(r"""(?:placeholder|title|aria-label|alt|data-tip)\s*=\s*"([^"]*[가-힣][^"]*)\"""")


def web_file(path, rel, out):
    src = open(path, encoding="utf-8").read()

    def add(t, pos):
        t = re.sub(r"\s+", " ", t).strip()
        if not HAN.search(t) or len(t) > 600 or "<" in t and ">" in t and len(t) > 200:
            return
        out.setdefault(t, {"where": [], "kind": "web"})
        if len(out[t]["where"]) < 4:
            out[t]["where"].append("%s:%d" % (rel, src.count("\n", 0, pos) + 1))
    if path.endswith(".js"):   # firstuse-1222: 넓은 화면(web/desktop)과 떼어 낸 조각들의 글이 사전에서 통째로 빠져 있었다
        scripts, src_html = [(0, src)], ""
    else:
        scripts, src_html = [(m.start(1), m.group(1)) for m in re.finditer(r"<script[^>]*>(.*?)</script>", src, re.S)], src
    for base, js in scripts:
        js_nc = re.sub(r"//[^\n]*|/\*.*?\*/", lambda m: " " * len(m.group(0)), js, flags=re.S)
        for m in JS_STR.finditer(js_nc):
            s = m.group(1) or m.group(2) or m.group(3) or ""
            if m.group(3) is not None:
                k = [0]

                def rep(mm):
                    k[0] += 1
                    return "{%d}" % k[0]
                s = re.sub(r"\$\{(?:[^{}]|\{[^{}]*\})*\}", rep, s)
                for piece in re.split(r"<[^>]+>", s):
                    add(piece, base + m.start())
            else:
                for piece in re.split(r"<[^>]+>", s):
                    add(piece.replace("\\'", "'").replace('\\"', '"').replace("\\n", "\n"), base + m.start())
    html = re.sub(r"<script[^>]*>.*?</script>|<style[^>]*>.*?</style>", lambda m: " " * len(m.group(0)), src_html, flags=re.S)
    for m in TAG_TXT.finditer(html):
        add(m.group(1), m.start())
    for m in ATTR.finditer(html):
        add(m.group(1), m.start())


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    root = os.path.abspath(args[0] if args else os.path.join(os.path.dirname(__file__), "..", ".."))
    dst = sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else os.path.join(root, "locales", "_source.json")
    extra = [sys.argv[i + 1] for i, a in enumerate(sys.argv) if a == "--web"]
    out = {}
    for dp, dn, fn in os.walk(root):
        dn[:] = sorted(d for d in dn if d not in SKIP_DIRS and not d.startswith("."))
        for f in sorted(fn):
            p = os.path.join(dp, f)
            rel = os.path.relpath(p, root)
            if f.endswith(".py") and not f.startswith("._"):
                py_file(p, rel, out)
            elif f.endswith((".html", ".js")) and f != "i18n.js" and rel.startswith("web" + os.sep) and ".bak" not in f:
                web_file(p, rel, out)
    for p in extra:
        web_file(p, os.path.basename(p), out)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    json.dump(dict(sorted(out.items())), open(dst, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    py = sum(1 for v in out.values() if v["kind"] == "py")
    print("원문 %d개 (서버 %d, 화면 %d) → %s" % (len(out), py, len(out) - py, dst))


if __name__ == "__main__":
    main()
