"""파이썬 글을 돌리지 않고 문법대로 읽어, 무엇을 하는지 본다: 읽고 쓰고 지우는 파일, 시키는 명령, 보내는 요청, 여는 자료 파일과 SQL.

AI 가 명령에 적어 넣는 파이썬(python3 -c '…', <<'끝')을 글자로만 찾으면 바꿀 글 속의 rmtree 나 설명 속의 경로까지 걸린다.
값은 알 수 있는 데까지 풀고(변수, 이어 붙이기, os.path.join, 반복문, 함수에 넘긴 값), 모르는 조각은 UNK 로 남긴다.
shortcut: 일부러 숨긴 것(exec 로 만든 글, getattr 로 부르기)은 풀지 않고 hidden 으로만 알린다.
"""
import ast
import os
import re
import shlex
import textwrap

UNK = "\0"                # 알 수 없는 조각
NONE = UNK + "None"       # 없음(None). 모르는 것이기도 해서 UNK 로 시작한다
TMP = "/tmp/" + UNK       # 방금 만든 임시 자리
ANY = "$_any"             # 시키는 명령 글에서 알 수 없는 조각
MANY = 12                 # 한 이름이 가질 수 있는 값을 몇 개까지 볼까
HOLE = "\ue000"           # 코드 글에 섞여 온 UNK 를 문법으로 읽는 동안 대신할 글자

_SAME = {"str", "os.fspath", "os.path.expanduser", "os.path.realpath", "os.path.abspath", "os.path.normpath", "pathlib.Path", "pathlib.PurePath", "sorted", "list",
         "tuple", "set", "reversed", "enumerate", "iter", "next", "bytes", "os.path.expandvars", "shlex.quote", "os.fsencode", "min", "max"}
_TEMP = {"tempfile.mkdtemp", "tempfile.mkstemp", "tempfile.mktemp", "tempfile.NamedTemporaryFile", "tempfile.TemporaryDirectory", "tempfile.TemporaryFile"}
_KEEP = {"resolve", "absolute", "expanduser", "strip", "rstrip", "lstrip", "as_posix", "encode", "decode", "lower", "upper", "copy", "__enter__", "values", "keys"}
_DEL = {"os.remove", "os.unlink", "os.rmdir", "os.removedirs", "shutil.rmtree", "send2trash.send2trash"}
_TWO = {"os.rename", "os.replace", "os.renames", "shutil.move"}                                   # 앞의 것이 사라지고 뒤의 것이 생긴다
_COPY = {"shutil.copy", "shutil.copy2", "shutil.copyfile", "shutil.copytree", "os.link", "os.symlink", "shutil.copyfileobj"}
_ONE = {"os.chmod", "os.truncate", "os.mknod", "os.utime", "os.chown", "os.makedirs", "os.mkdir", "zipfile.ZipFile", "tarfile.open"}
_RUN = re.compile(r"(?:subprocess|commands)\.(?:run|call|check_call|check_output|Popen|getoutput|getstatusoutput)|os\.(?:system|popen|exec\w+|spawn\w+|posix_spawn\w*)"
                  r"|pty\.spawn|asyncio\.create_subprocess_\w+")
_STAR = "system popen execv execvp execl execlp spawnv spawnl run call check_call check_output Popen remove unlink rmdir removedirs rename replace rmtree move".split()   # from os import *
_HTTP = re.compile(r"(?:requests|httpx|aiohttp|session|client|s|sess|http|conn\w*|c)\.(post|put|patch|delete|request)")
_HIDE = {"exec", "eval", "compile", "__import__", "importlib.import_module", "runpy.run_path", "runpy.run_module", "marshal.loads"}


def _mix(*lists):
    """조각마다 될 수 있는 값들을 이어 붙인 모든 글(너무 많으면 앞의 것만)."""
    out = [""]
    for vals in lists:
        out = [a + b for a in out for b in (vals or [UNK])][:MANY]
    return out


def _path(parts):
    out = [""]
    for vals in parts:
        out = [os.path.join(a, b) if a else b for a in out for b in (vals or [UNK])][:MANY]
    return out


class Seen(ast.NodeVisitor):
    """reads·writes·deletes·runs·posts: 값 글의 목록(모르면 UNK). dbs: [(자료 파일, 읽기 전용인가)]. sql: 돌리는 SQL 들. mods: 불러오는 묶음 이름들."""

    def __init__(self, argv=(), env=None):
        self.argv, self.given = list(argv), dict(env or {})
        self.env, self.names, self.calls, self.defs, self.turn, self.inside, self.lap = {}, {}, {}, set(), set(), [], 0
        self.reads, self.writes, self.deletes, self.runs, self.posts, self.dbs, self.sql, self.mods = [], [], [], [], [], [], [], set()
        self.gets, self.made, self.moves, self.hidden = [], [], [], False   # made: 부른 것 모두 (이름, 첫 값들)

    # ---------- 값
    def name(self, n):
        """부르는 것의 온전한 이름: import shutil as s 의 s.rmtree → shutil.rmtree"""
        if isinstance(n, ast.Name):
            return self.names.get(n.id, n.id)
        if isinstance(n, ast.Attribute):
            return (self.name(n.value) or "?") + "." + n.attr
        return ""

    def vals(self, n, deep=0):
        if deep > 14 or n is None:
            return [UNK]
        v = lambda x: self.vals(x, deep + 1)
        if isinstance(n, ast.Constant):
            c = n.value.replace(HOLE, UNK) if isinstance(n.value, str) else n.value
            return [NONE] if c is None else [c.decode("utf-8", "replace") if isinstance(c, bytes) else str(c)] if isinstance(c, (str, bytes, int)) else [UNK]
        if isinstance(n, ast.JoinedStr):
            return _mix(*[v(x.value) if isinstance(x, ast.FormattedValue) else v(x) for x in n.values])
        if isinstance(n, ast.BinOp):
            if isinstance(n.op, ast.Add):
                return _mix(v(n.left), v(n.right))
            if isinstance(n.op, ast.Div):
                return _path([v(n.left), v(n.right)])
            if isinstance(n.op, ast.Mod):
                args = n.right.elts if isinstance(n.right, ast.Tuple) else [n.right]
                out = []
                for text in v(n.left):
                    bits, k = re.split(r"%[-+ #0-9.]*[sdrif]", text), 0
                    out += _mix(*[x for i, b in enumerate(bits) for x in ([[b]] if i == len(bits) - 1 else [[b], v(args[i]) if i < len(args) else [UNK]])])
                return out[:MANY]
        if isinstance(n, ast.Name):
            return self.env.get(n.id) or [UNK]
        if isinstance(n, ast.IfExp):
            yes = self.truth(n.test, deep)
            return self._all([n.body] * (yes is not False) + [n.orelse] * (yes is not True), deep)
        if isinstance(n, ast.BoolOp):
            stop = isinstance(n.op, ast.Or)   # a and b 는 a 가 거짓이면 a, a or b 는 a 가 참이면 a
            k = next((i for i, x in enumerate(n.values) if self.truth(x, deep) is stop), None)
            return self._all(n.values if k is None else n.values[k:k + 1], deep)
        if isinstance(n, (ast.Tuple, ast.List, ast.Set)):
            return self._all(n.elts, deep)
        if isinstance(n, ast.Dict):
            return self._all([x for x in n.keys if x is not None] + n.values, deep)
        if isinstance(n, (ast.ListComp, ast.GeneratorExp, ast.SetComp)):
            return v(n.elt)
        if isinstance(n, (ast.Starred, ast.Await, ast.NamedExpr)):
            return v(n.value)
        if isinstance(n, ast.Subscript):
            base = self.name(n.value)
            key = n.slice.value if isinstance(n.slice, ast.Index) else n.slice   # 3.8 까지는 Index 로 싸여 있다
            if base == "os.environ":
                return self._environ(v(key)[0])
            if base == "sys.argv" and isinstance(key, ast.Constant) and isinstance(key.value, int):
                return [self.argv[key.value - 1]] if 0 < key.value <= len(self.argv) else [UNK]
            return v(n.value)   # 목록이나 사전에서 하나
        if isinstance(n, ast.Attribute):
            full = self.name(n)
            if full in self.env:
                return self.env[full]
            if full == "sys.executable":
                return ["python3"]
            if full == "sys.argv":
                return self.argv[:MANY] or [UNK]
            if n.attr == "parent":
                return [os.path.dirname(x) or UNK for x in v(n.value)]
            return v(n.value) if n.attr in ("name", "path", "stem") else [UNK]
        if isinstance(n, ast.Call):
            return self._called(n, v, deep)
        return [UNK]

    def truth(self, n, deep=0):
        """참인가 거짓인가. 모르면 None"""
        if isinstance(n, ast.UnaryOp) and isinstance(n.op, ast.Not):
            got = self.truth(n.operand, deep + 1)
            return None if got is None else not got
        if isinstance(n, ast.Compare) and len(n.ops) == 1 and isinstance(n.ops[0], (ast.Is, ast.IsNot)) and isinstance(n.comparators[0], ast.Constant):
            got = {x == NONE for x in self.vals(n.left, deep + 1)}
            return None if len(got) != 1 or UNK in self.vals(n.left, deep + 1) else got.pop() is isinstance(n.ops[0], ast.Is)
        got = {False if x in (NONE, "", "0", "False") else None if UNK in x else True for x in self.vals(n, deep + 1)}
        return got.pop() if len(got) == 1 else None

    def _all(self, nodes, deep):
        out = []
        for x in nodes[:MANY * 3]:
            out += [s for s in self.vals(x, deep + 1) if s not in out]
        return out[:MANY] or [UNK]

    def _environ(self, key, other=None):
        if key == "TMPDIR":
            return ["/tmp"]
        if key == "HOME":
            return [os.path.expanduser("~")]
        return list(self.given.get(key) or other or [UNK])

    def _called(self, n, v, deep):
        full, args = self.name(n.func), n.args
        if full in _TEMP:
            return [TMP]
        if full == "tempfile.gettempdir":
            return ["/tmp"]
        if full in ("os.getcwd", "pathlib.Path.cwd"):
            return ["."]
        if full == "pathlib.Path.home":
            return [os.path.expanduser("~")]
        if full in ("os.environ.get", "os.getenv", "os.environ.pop", "os.environ.setdefault") and args:
            return self._environ(v(args[0])[0], v(args[1]) if len(args) > 1 else None)
        if full in ("os.path.join", "pathlib.Path", "pathlib.PurePath") and args:
            return _path([v(a) for a in args])
        if full == "os.path.dirname" and args:
            return [os.path.dirname(x) or "." for x in v(args[0])]
        if full == "shlex.split" and args:
            return v(args[0])
        if full in _SAME and args:
            return v(args[0])
        if full in ("glob.glob", "glob.iglob") and args:
            return [os.path.join(os.path.dirname(x), UNK) for x in v(args[0])]
        if full == "os.walk" and args:
            return [os.path.join(x, UNK) for x in v(args[0])]
        if full == "zip":
            return self._all(args, deep)
        if isinstance(n.func, ast.Attribute):
            how, of = n.func.attr, n.func.value
            if how in _KEEP:
                return v(of)
            if how in ("glob", "rglob", "iterdir"):
                return [os.path.join(x, UNK) for x in v(of)]
            if how in ("joinpath",):
                return _path([v(of)] + [v(a) for a in args])
            if how in ("with_suffix", "with_name", "with_stem"):
                return [os.path.join(os.path.dirname(x), UNK) for x in v(of)]
            if how == "replace" and len(args) == 2:
                return [x.replace(a, b) if UNK not in a + b and a else UNK for x in v(of) for a in v(args[0])[:1] for b in v(args[1])[:1]]
            if how == "format":
                return _mix(*[x for i, b in enumerate(re.split(r"\{[^{}]*\}", v(of)[0])) for x in ([[b]] if not i else [v(args[i - 1]) if i <= len(args) else [UNK], [b]])])
            if how == "split":
                return [y for x in v(of) for y in ((x.split(*v(args[0])[:1]) if args else x.split()) if UNK not in x else [UNK])][:MANY] or [UNK]
            if how == "join" and args:
                return [v(of)[0].join(self._all(args[:1], deep))] if isinstance(args[0], (ast.List, ast.Tuple)) else [UNK]
            if how == "items":
                return v(of)
        if isinstance(n.func, ast.Name) and n.func.id in self.defs:
            return self.env.get(n.func.id + "()") or [UNK]
        return [UNK]

    # ---------- 이름에 값 담기
    def put(self, target, vals):
        if isinstance(target, ast.Name) or isinstance(target, ast.Attribute) and isinstance(target.value, ast.Name):
            key = target.id if isinstance(target, ast.Name) else target.value.id + "." + target.attr
            if key not in self.turn:   # 바퀴마다 새로 담는다: 앞 바퀴에서 몰랐던 값이 남지 않게
                self.turn.add(key)
                self.env[key] = []
            old = self.env[key]
            old += [x for x in vals if x not in old][:max(0, MANY - len(old))]
        elif isinstance(target, (ast.Tuple, ast.List)):
            for t in target.elts:
                self.put(t, vals)
        elif isinstance(target, ast.Starred):
            self.put(target.value, vals)
        elif isinstance(target, ast.Subscript) and self.name(target.value) == "os.environ":
            for k in self.vals(target.slice.value if isinstance(target.slice, ast.Index) else target.slice):
                self.given[k] = list(vals)

    def visit_Import(self, n):
        for a in n.names:
            self.mods.add(a.name)
            self.names[a.asname or a.name.split(".")[0]] = a.name if a.asname else a.name.split(".")[0]

    def visit_ImportFrom(self, n):
        self.mods.add(n.module or "")
        for a in n.names:
            for x in _STAR if a.name == "*" else [a.name]:
                self.names[a.asname or x] = "%s.%s" % (n.module, x)

    def visit_Assign(self, n):
        self.visit(n.value)
        full = self.name(n.value) if isinstance(n.value, ast.Attribute) else ""
        for t in n.targets:
            if isinstance(t, ast.Name) and (full in _DEL or full in _TWO or _RUN.fullmatch(full)):
                self.names[t.id] = full   # rm = os.remove
            if isinstance(t, (ast.Tuple, ast.List)) and isinstance(n.value, (ast.Tuple, ast.List)) and len(t.elts) == len(n.value.elts):
                for a, b in zip(t.elts, n.value.elts):
                    self.put(a, self.vals(b))
            else:
                self.put(t, self.vals(n.value))

    def visit_AnnAssign(self, n):
        self.generic_visit(n)
        if n.value is not None:
            self.put(n.target, self.vals(n.value))

    visit_NamedExpr = visit_AnnAssign

    def visit_AugAssign(self, n):
        self.generic_visit(n)
        self.put(n.target, _mix(self.vals(n.target), self.vals(n.value)) if isinstance(n.target, ast.Name) and isinstance(n.op, ast.Add) else [UNK])

    def visit_For(self, n):
        self.put(n.target, self.vals(n.iter))
        self.generic_visit(n)

    visit_AsyncFor = visit_For

    def visit_comprehension(self, n):
        self.put(n.target, self.vals(n.iter))
        self.generic_visit(n)

    def _comp(self, n):
        for g in n.generators:   # 도는 값부터 담고 속을 본다
            self.visit(g)
        self.generic_visit(n)

    visit_ListComp = visit_SetComp = visit_GeneratorExp = visit_DictComp = _comp

    def visit_With(self, n):
        for i in n.items:
            self.visit(i.context_expr)
            if i.optional_vars is not None:
                self.put(i.optional_vars, self.vals(i.context_expr))
        for b in n.body:
            self.visit(b)

    visit_AsyncWith = visit_With

    def visit_FunctionDef(self, n):
        self.defs.add(n.name)
        a = n.args
        names = [x.arg for x in getattr(a, "posonlyargs", []) + a.args]
        for x, d in list(zip(names[len(names) - len(a.defaults):], a.defaults)) + [(x.arg, d) for x, d in zip(a.kwonlyargs, a.kw_defaults) if d is not None]:
            self.put(ast.Name(x), self.vals(d))
        for c in self.calls.get(n.name, []):
            for x, given in zip(names, c.args):
                self.put(ast.Name(x), self.vals(given))
            for k in c.keywords:
                if k.arg:
                    self.put(ast.Name(k.arg), self.vals(k.value))
        self.inside.append(n.name)
        for b in n.body:
            self.visit(b)
        self.inside.pop()

    visit_AsyncFunctionDef = visit_FunctionDef

    def visit_Return(self, n):
        self.generic_visit(n)
        if self.inside and n.value is not None:
            self.put(ast.Name(self.inside[-1] + "()"), self.vals(n.value))

    # ---------- 하는 일
    def visit_Call(self, n):
        self.generic_visit(n)
        full, args, kw = self.name(n.func), n.args, {k.arg: k.value for k in n.keywords if k.arg}
        if self.lap < 2:   # 앞의 두 바퀴는 이름과 값만 모은다
            if not self.lap and isinstance(n.func, ast.Name):
                self.calls.setdefault(n.func.id, []).append(n)
            return
        at = lambda i, *names: self.vals(args[i]) if len(args) > i else next((self.vals(kw[k]) for k in names if k in kw), None)
        how = n.func.attr if isinstance(n.func, ast.Attribute) else ""
        of = self.vals(n.func.value) if how else [UNK]
        self.made.append((full, at(0) or []))
        if full in _DEL:
            self.deletes += at(0, "path", "name") or [UNK]
        elif how in ("unlink", "rmdir", "rmtree") and full.split(".")[0] not in ("os", "shutil"):
            self.deletes += of
        elif full in _TWO or how in ("rename", "replace") and len(args) == 1 and not isinstance(args[0], ast.Constant) or how == "rename":
            old, new = (at(0, "src") or [UNK], at(1, "dst") or [UNK]) if full in _TWO else (of, at(0, "target") or [UNK])
            self.writes += old + new
            self.moves += [(a, b) for a in old for b in new]
        elif full in _COPY:
            self.reads += at(0, "src") or [UNK]
            self.writes += at(1, "dst") or [UNK]
        elif full in _ONE:
            if not (full in ("zipfile.ZipFile", "tarfile.open") and (at(1, "mode") or ["r"])[0][:1] == "r"):
                self.writes += at(0, "name", "path", "file") or [UNK]
        elif full in ("open", "io.open", "codecs.open") or how == "open" and full not in ("webbrowser.open", "os.open", "Image.open", "PIL.Image.open"):
            mode = (at(1, "mode") if full in ("open", "io.open", "codecs.open") else at(0, "mode")) or ["r"]
            (self.writes if any(re.search(r"[wax+]|" + UNK, m) for m in mode) else self.reads).extend(at(0, "file") or [UNK] if not how or full in ("io.open", "codecs.open") else of)
        elif full == "os.open":
            self.writes += at(0) or [UNK]
        elif how in ("write_text", "write_bytes", "touch"):
            self.writes += of
        elif how in ("read_text", "read_bytes"):
            self.reads += of
        elif how in ("save", "savefig", "to_csv", "to_excel", "to_json", "tofile", "extractall"):
            self.writes += at(0, "fp", "fname", "path") or [UNK]
        elif full == "sqlite3.connect":
            for p in at(0, "database") or [UNK]:
                self.dbs.append((re.sub(r"^file:|\?.*$", "", p), "mode=ro" in p or "immutable=1" in p))
        elif how in ("execute", "executemany", "executescript") or how in ("q", "x") and len(args) and isinstance(args[0], (ast.Constant, ast.JoinedStr, ast.BinOp)):
            self.sql += at(0, "sql") or [UNK]
        elif how == "backup" and args:
            self.sql.append("BACKUP")   # 이 자료를 다른 자료로 옮겨 적는다(원본은 읽기만)
        elif _RUN.fullmatch(full):
            self.runs += self._command(args[0] if args else kw.get("args"), full, args)
        elif full.rsplit(".", 1)[-1] in ("Request", "urlopen"):
            sends = any(x != NONE for x in at(1, "data") or [NONE]) or any(x != NONE and x.upper() not in ("GET", "HEAD") for x in at(9, "method") or [NONE])
            (self.posts if sends else self.gets).extend(at(0, "url") or [UNK])
        elif _HTTP.fullmatch(full) and (how != "request" or (at(0, "method") or [UNK])[0].upper() not in ("GET", "HEAD")):
            self.posts += (at(1, "url") if how == "request" else at(0, "url")) or [UNK]
        elif full in _HIDE:
            self.hidden = True

    def _command(self, node, full, args):
        """시키는 명령을 셸 글로. 모르는 조각은 ANY 로 적는다."""
        if re.match(r"os\.(?:exec|spawn)l|asyncio", full):
            node = ast.List(elts=args[1:] if "spawn" in full else args, ctx=ast.Load())
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add) and isinstance(node.left, (ast.List, ast.Tuple)):   # [프로그램, …] + 나머지
            node = ast.List(elts=list(node.left.elts) + [node.right], ctx=ast.Load())
        if isinstance(node, (ast.List, ast.Tuple)):
            words = [self.vals(x)[0] for x in node.elts]
            return [" ".join('"%s"' % ANY if w == UNK else shlex.quote(w.replace(UNK, "X")) for w in words)] if words and words[0] != UNK else [UNK]
        got = self.vals(node) if node is not None else [UNK]
        return [g if g == UNK else g.replace(UNK, ANY) for g in got]


def read(code, argv=(), env=None):
    """→ Seen, 문법으로 읽지 못하면 None"""
    code = (code or "").replace(UNK, HOLE)
    for text in (code, textwrap.dedent(code)):
        try:
            tree = ast.parse(text)
        except (SyntaxError, ValueError, RecursionError, MemoryError):
            continue
        s = Seen(argv, env)
        try:
            for s.lap in range(3):
                s.turn = set()
                s.visit(tree)
        except RecursionError:
            return None
        return s
    return None
