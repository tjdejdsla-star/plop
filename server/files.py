# -*- coding: utf-8 -*-
"""files-1211 파일 트리·보기·고쳐 저장·찾기·이름 바꾸기·휴지통·넣기·zip (대조 522·524·525·527·528·530·532·676).

어디(where)는 터미널과 같은 말(workwhere.py): site:N | thread:T | project:P | path:/폴더. path 는 그 안의 상대 경로.
작업 폴더 밖·바깥으로 나가는 경로는 Super 단계일 때만. 비밀 파일(permissions.SECRET_FILE 규칙)은 트리에 자물쇠로만 보이고
내용·고쳐 저장·찾기·zip·휴지통에서 빠진다. 지우기는 늘 _정리대기(설정 trash)로 옮기고 이동기록.txt 에 적는다.

API
  GET  /files?where&path            → {root, path, items: [{name, dir, size, mtime, git?, locked?, folded?}], more?}
  GET  /files/read?where&path       → 글(512KB 까지)이면 {kind:"text", text, etag, size, mtime}, 그밖은 {kind, size, mtime, etag, text:null}
  POST /files/write {where, path, text, etag}  etag 가 지금 파일과 같을 때만 저장(새 파일은 etag 없이). 앞 판은 data/files/prev/ 에 최근 3개.
                                    다르면 409 {etag, text(지금 내용), say}
  GET  /files/watch?where&path&etag&wait   바뀌면 {changed:true, etag} (최대 25초 붙잡기)
  GET  /files/search?where&q&case=0|1&glob&max=200&path   → {hits: [{path, line, col, text}], partial}  (rg 가 있으면 rg)
  POST /files/rename {where, path, to}     to 는 새 이름(경로 아님)
  POST /files/trash {where, path}          → {to, from}   (되살리기: POST /files/restore {trashed: to, to: from})
  POST /files/put {where, path(폴더), files: [{name, data(base64)}]}  같은 이름이 있으면 "이름 (2).확장자"
  GET  /files/zip?where&path        zip 내려받기(비밀·.git·node_modules 류 빼기, 500MB 넘으면 413)
"""
from __future__ import annotations
import oops  # c1-1210
import base64, binascii, fnmatch, hashlib, os, re, shutil, subprocess, tempfile, threading, time, zipfile
from urllib.parse import quote

import config
import workwhere
from workwhere import Err

FOLD = {"node_modules", "build", ".build", "DerivedData", "dist", ".next", "Pods", ".venv", "venv", "__pycache__", ".gradle",
        ".swiftpm", ".pytest_cache", ".mypy_cache", "xcuserdata", ".tox", "target"}
HIDE = {".git", ".DS_Store"}
TEXT_MAX = 512 << 10
LIST_MAX = 2000
ZIP_MAX = 500 << 20
PREV_KEEP = 3
MAX_WAIT = 25
KIND = {"image": (".png", ".jpg", ".jpeg", ".gif", ".webp", ".heic", ".tiff", ".bmp", ".svg", ".ico"),
        "pdf": (".pdf",), "video": (".mp4", ".mov", ".m4v", ".webm"), "audio": (".mp3", ".m4a", ".wav", ".aac"),
        "archive": (".zip", ".tgz", ".gz", ".tar", ".7z", ".dmg"), "doc": (".hwp", ".hwpx", ".docx", ".xlsx", ".pptx", ".key", ".pages")}


def _kind(p):
    ext = os.path.splitext(p)[1].lower()
    for k, exts in KIND.items():
        if ext in exts:
            return k
    return "binary"


def etag_of(p):
    """크기+mtime+짧은 해시. 없으면 None."""
    try:
        st = os.stat(p)
    except OSError:
        return None
    h = hashlib.sha1()
    try:
        with open(p, "rb") as f:
            if st.st_size <= (2 << 20):
                h.update(f.read())
            else:
                h.update(f.read(64 << 10))
                f.seek(-(64 << 10), 2)
                h.update(f.read())
    except OSError:
        return None
    return "%d-%d-%s" % (st.st_size, st.st_mtime_ns, h.hexdigest()[:10])


def _target(where, rel, must=True):
    root = workwhere.resolve(where)
    p = workwhere.under(root, rel)
    if must and not os.path.lexists(p):
        raise Err(404, "그 파일이 없어요.")
    return root, p


def _no_secret(p):
    if workwhere.is_secret(p):
        raise Err(403, "비밀 파일이라 열 수 없어요.")


# ------------------------------------------------------------ git 표시
_git = {}


def _git_marks(d):
    """d 가 든 저장소의 바뀐 파일 {절대경로: 코드}. 5초 기억."""
    try:
        top = subprocess.run(["git", "-C", d, "rev-parse", "--show-toplevel"], capture_output=True, text=True, timeout=5,
                             stdin=subprocess.DEVNULL).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return {}
    if not top:
        return {}
    hit = _git.get(top)
    if hit and time.time() - hit[0] < 5:
        return hit[1]
    marks = {}
    try:
        out = subprocess.run(["git", "-C", top, "status", "--porcelain", "-z", "--untracked-files=normal"], capture_output=True,
                             timeout=10, stdin=subprocess.DEVNULL).stdout.decode("utf-8", "replace")
        parts = out.split("\0")
        i = 0
        while i < len(parts):
            e = parts[i]
            if len(e) > 3:
                code, path = e[:2].strip() or "M", e[3:]
                marks[os.path.join(top, path.rstrip("/"))] = code
                if e[0] in "RC":
                    i += 1
            i += 1
    except (OSError, subprocess.SubprocessError) as _oops_e:
        oops.note(_oops_e)
    _git[top] = (time.time(), marks)
    return marks


def listing(where, rel=""):
    root, d = _target(where, rel)
    if not os.path.isdir(d):
        raise Err(400, "폴더가 아니에요.")
    marks = _git_marks(d)
    dirty_dirs = set()
    for mp in marks:
        x = os.path.dirname(mp)
        while x.startswith(d) and x not in dirty_dirs:
            dirty_dirs.add(x)
            x = os.path.dirname(x)
    items = []
    try:
        names = sorted(os.listdir(d), key=lambda n: n.lower())
    except OSError as e:
        raise Err(403, "폴더를 읽지 못했어요: %s" % e.strerror)
    for n in names:
        if n in HIDE:
            continue
        p = os.path.join(d, n)
        isdir = os.path.isdir(p)
        it = {"name": n, "dir": isdir}
        if isdir and n in FOLD:
            it["folded"] = True
            items.append(it)
            continue
        try:
            st = os.stat(p)
            it.update(size=None if isdir else st.st_size, mtime=int(st.st_mtime))
        except OSError:
            it.update(size=None, mtime=None)
        if workwhere.is_secret(p):
            it["locked"] = True
        g = marks.get(p) or ("changed" if isdir and p in dirty_dirs else None)
        if g:
            it["git"] = g
        if os.path.islink(p):
            it["link"] = True
        items.append(it)
    items.sort(key=lambda x: (not x["dir"], x["name"].lower()))
    out = {"root": root, "path": workwhere.rel_of(root, d), "items": items[:LIST_MAX]}
    if len(items) > LIST_MAX:
        out["more"] = len(items) - LIST_MAX
    return out


def read(where, rel):
    root, p = _target(where, rel)
    if os.path.isdir(p):
        raise Err(400, "폴더예요. GET /files 로 보세요.")
    _no_secret(p)
    st = os.stat(p)
    out = {"path": workwhere.rel_of(root, p), "size": st.st_size, "mtime": int(st.st_mtime), "etag": etag_of(p), "text": None}
    if st.st_size > TEXT_MAX:
        out["kind"] = "large" if _kind(p) == "binary" else _kind(p)
        return out
    with open(p, "rb") as f:
        b = f.read()
    if b"\0" in b[:8192]:
        out["kind"] = _kind(p)
        return out
    try:
        out.update(kind="text", text=b.decode("utf-8"))
    except UnicodeDecodeError:
        out["kind"] = _kind(p)
    return out


def _prev_dir():
    d = os.path.join(config.DATA, "files", "prev")
    os.makedirs(d, exist_ok=True)
    return d


def _keep_prev(p):
    key = hashlib.sha1(os.path.realpath(p).encode("utf-8")).hexdigest()[:12]
    d = _prev_dir()
    dst = os.path.join(d, "%s-%s-%s" % (key, time.strftime("%Y%m%d-%H%M%S"), os.path.basename(p)))
    n = 2
    while os.path.exists(dst):
        dst = os.path.join(d, "%s-%s-%d-%s" % (key, time.strftime("%Y%m%d-%H%M%S"), n, os.path.basename(p)))
        n += 1
    shutil.copy2(p, dst)
    mine = sorted(x for x in os.listdir(d) if x.startswith(key + "-"))
    for old in mine[:-PREV_KEEP]:
        try:
            os.remove(os.path.join(d, old))   # plop 이 남긴 앞 판 사본(최근 3개만 둠)
        except OSError:
            pass
    return dst


_wlock = threading.Lock()


def write(where, rel, text, etag):
    if not isinstance(text, str):
        raise Err(400, "text 는 글이에요.")
    root, p = _target(where, rel, must=False)
    _no_secret(p)
    if os.path.isdir(p):
        raise Err(400, "폴더에는 쓸 수 없어요.")
    if not os.path.isdir(os.path.dirname(p)):
        raise Err(404, "그 폴더가 없어요.")
    with _wlock:
        now = etag_of(p) if os.path.exists(p) else None
        if now is not None and etag != now:
            cur = read(where, rel)
            raise _Conflict({"ok": False, "etag": now, "text": cur.get("text"), "say": "다른 곳에서 먼저 바뀌었어요"})
        if now is None and os.path.exists(p):
            raise Err(403, "그 파일을 읽지 못했어요.")
        mode = None
        if now is not None:
            _keep_prev(p)
            mode = os.stat(p).st_mode & 0o7777
        fd, tmp = tempfile.mkstemp(prefix=".plop-", dir=os.path.dirname(p))
        try:
            with os.fdopen(fd, "w", encoding="utf-8", newline="") as f:
                f.write(text)
            if mode is not None:
                os.chmod(tmp, mode)
            os.replace(tmp, p)
        except BaseException:
            try:
                os.remove(tmp)
            except OSError:
                pass
            raise
    return {"ok": True, "path": workwhere.rel_of(root, p), "etag": etag_of(p)}


class _Conflict(Exception):
    def __init__(self, body):
        super().__init__("conflict")
        self.body = body


def watch(where, rel, etag, secs):
    root, p = _target(where, rel, must=False)
    _no_secret(p)
    end = time.time() + max(0.0, min(float(secs), MAX_WAIT))
    while True:
        now = etag_of(p)
        if now != (etag or None):
            return {"changed": True, "etag": now, "gone": now is None}
        if time.time() >= end:
            return {"changed": False, "etag": now}
        time.sleep(0.5)


# ------------------------------------------------------------ 찾기 (676)
def _rg():
    for c in (shutil.which("rg"), "/opt/homebrew/bin/rg", "/usr/local/bin/rg"):
        if c and os.access(c, os.X_OK):
            return c
    return None


def search(where, q, case=False, glob=None, mx=200, rel=""):
    q = str(q or "")
    if not q.strip():
        raise Err(400, "찾을 말(q)이 비어 있어요.")
    if len(q) > 200:
        raise Err(400, "찾을 말이 너무 길어요.")
    root, d = _target(where, rel)
    mx = max(1, min(int(mx or 200), 1000))
    hits, partial = [], False
    rg = _rg()
    if rg:
        cmd = [rg, "-n", "--column", "--no-heading", "--color", "never", "-F", "--max-columns", "300", "-g", "!.git"]
        cmd += [x for n in FOLD for x in ("-g", "!" + n)]
        if not case:
            cmd.append("-i")
        if glob:
            cmd += ["-g", str(glob)]
        cmd += ["--", q, "."]
        try:
            pr = subprocess.Popen(cmd, cwd=d, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL)
            timer = threading.Timer(10, pr.kill)
            timer.start()
            for line in pr.stdout:
                s = line.decode("utf-8", "replace").rstrip("\n")
                m = re.match(r"^(.*?):(\d+):(\d+):(.*)$", s)
                if not m:
                    continue
                path = os.path.normpath(m.group(1))
                if workwhere.is_secret(os.path.join(d, path)):
                    continue
                hits.append({"path": workwhere.rel_of(root, os.path.join(d, path)), "line": int(m.group(2)), "col": int(m.group(3)),
                             "text": m.group(4)[:300]})
                if len(hits) >= mx:
                    partial = True
                    pr.kill()
                    break
            pr.wait()
            if not timer.is_alive() and pr.returncode not in (0, 1):
                partial = True
            timer.cancel()
            return {"hits": hits, "partial": partial, "how": "rg"}
        except OSError as _oops_e:
            oops.note(_oops_e)
    end = time.time() + 10
    qq = q if case else q.lower()
    for top, dirs, files in os.walk(d):
        dirs[:] = sorted(x for x in dirs if x not in FOLD and x not in HIDE and not x.startswith("."))
        for fn in sorted(files):
            if time.time() > end or len(hits) >= mx:
                return {"hits": hits, "partial": True, "how": "py"}
            p = os.path.join(top, fn)
            if fn.startswith(".") or (glob and not fnmatch.fnmatch(fn, glob)) or workwhere.is_secret(p):
                continue
            try:
                if os.path.getsize(p) > (2 << 20):
                    continue
                with open(p, "rb") as f:
                    b = f.read()
                if b"\0" in b[:8192]:
                    continue
                for i, line in enumerate(b.decode("utf-8", "replace").splitlines(), 1):
                    k = (line if case else line.lower()).find(qq)
                    if k >= 0:
                        hits.append({"path": workwhere.rel_of(root, p), "line": i, "col": k + 1, "text": line[:300]})
                        if len(hits) >= mx:
                            break
            except OSError:
                continue
    return {"hits": hits, "partial": len(hits) >= mx, "how": "py"}


# ------------------------------------------------------------ 이름·휴지통·넣기
def _clean_name(n):
    n = str(n or "").strip()
    if not n or "/" in n or "\0" in n or n in (".", "..") or len(n) > 200:
        raise Err(400, "새 이름은 파일 이름 하나예요(경로 없이).")
    return n


def rename(where, rel, to):
    root, p = _target(where, rel)
    _no_secret(p)
    if os.path.realpath(p) == root:
        raise Err(400, "맨 위 폴더는 이름을 바꿀 수 없어요.")
    dst = os.path.join(os.path.dirname(p), _clean_name(to))
    _no_secret(dst)
    if os.path.lexists(dst):
        raise Err(409, "같은 이름이 이미 있어요.")
    os.rename(p, dst)
    return {"ok": True, "path": workwhere.rel_of(root, dst)}


def trash_dir():
    return os.path.join(config.work_dir(), config.get().get("trash") or "_정리대기")


def _free(dst):
    base, ext = os.path.splitext(dst)
    n = 2
    while os.path.lexists(dst):
        dst = "%s (%d)%s" % (base, n, ext)
        n += 1
    return dst


def trash(where, rel):
    root, p = _target(where, rel)
    _no_secret(p)
    if os.path.realpath(p) == root:
        raise Err(400, "맨 위 폴더는 휴지통에 넣을 수 없어요.")
    td = trash_dir()
    if workwhere.inside(p, td):
        raise Err(400, "이미 _정리대기 안에 있어요.")
    day = os.path.join(td, "plop-파일-" + time.strftime("%Y%m%d"))
    os.makedirs(day, exist_ok=True)
    dst = _free(os.path.join(day, os.path.basename(p)))
    shutil.move(p, dst)
    with open(os.path.join(td, "이동기록.txt"), "a", encoding="utf-8") as f:
        f.write("%s\t%s\t-> %s\t(plop 파일 휴지통)\n" % (time.strftime("%Y-%m-%d %H:%M"), p, dst))
    return {"ok": True, "from": p, "to": dst}


def restore(trashed, to):
    td = trash_dir()
    trashed = os.path.realpath(str(trashed or ""))
    if not trashed or not workwhere.inside(trashed, td) or not os.path.lexists(trashed):
        raise Err(404, "_정리대기 안에서 그 파일을 찾지 못했어요.")
    to = os.path.abspath(os.path.expanduser(str(to or "")))
    workwhere.need_ok(to, "되살릴 자리")
    if os.path.lexists(to):
        raise Err(409, "원래 자리에 같은 이름이 이미 있어요.")
    os.makedirs(os.path.dirname(to), exist_ok=True)
    shutil.move(trashed, to)
    with open(os.path.join(td, "이동기록.txt"), "a", encoding="utf-8") as f:
        f.write("%s\t%s\t-> %s\t(plop 되살림)\n" % (time.strftime("%Y-%m-%d %H:%M"), trashed, to))
    return {"ok": True, "path": to}


def put(where, rel, files):
    root, d = _target(where, rel)
    if not os.path.isdir(d):
        raise Err(400, "넣을 곳이 폴더가 아니에요.")
    if not isinstance(files, list) or not files or len(files) > 20:
        raise Err(400, "files 는 [{name, data}] 1~20개예요.")
    got = []
    for f in files:   # 모두 확인한 뒤에 쓴다
        if not isinstance(f, dict):
            raise Err(400, "files 의 모양이 맞지 않아요.")
        name = _clean_name(os.path.basename(str(f.get("name") or "")))
        try:
            raw = base64.b64decode(str(f.get("data") or ""), validate=True)
        except (ValueError, binascii.Error):
            raise Err(400, "파일 내용(base64)을 읽지 못했어요.")
        if workwhere.is_secret(os.path.join(d, name)):
            raise Err(403, "비밀 파일 이름으로는 넣지 않아요.")
        got.append((name, raw))
    saved = []
    for name, raw in got:
        dst = _free(os.path.join(d, name))
        with open(dst, "xb") as fh:
            fh.write(raw)
        saved.append(workwhere.rel_of(root, dst))
    return {"ok": True, "saved": saved}


def _zip_list(d):
    out, total = [], 0
    if os.path.isfile(d):
        return [(d, os.path.basename(d))], os.path.getsize(d)
    base = os.path.basename(d.rstrip("/")) or "files"
    for top, dirs, files in os.walk(d):
        dirs[:] = sorted(x for x in dirs if x not in FOLD and x not in HIDE and not workwhere.is_secret(os.path.join(top, x)))
        for fn in sorted(files):
            p = os.path.join(top, fn)
            if fn in HIDE or workwhere.is_secret(p) or os.path.islink(p):
                continue
            try:
                total += os.path.getsize(p)
            except OSError:
                continue
            if total > ZIP_MAX:
                raise Err(413, "500MB 가 넘어서 zip 으로 내려받을 수 없어요.")
            out.append((p, os.path.join(base, os.path.relpath(p, d))))
    return out, total


def zip_send(h, where, rel):
    root, d = _target(where, rel)
    _no_secret(d)
    items, _ = _zip_list(d)
    tmp = tempfile.NamedTemporaryFile(prefix="plop-zip-", suffix=".zip", delete=False)
    try:
        with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as z:
            for p, arc in items:
                try:
                    z.write(p, arc)
                except OSError:
                    continue
        tmp.close()
        n = os.path.getsize(tmp.name)
        name = (os.path.basename(d.rstrip("/")) or "files") + ".zip"
        h.send_response(200)
        h.send_header("Content-Type", "application/zip")
        h.send_header("Content-Length", str(n))
        h.send_header("Content-Disposition", "attachment; filename*=UTF-8''%s" % quote(name))
        h.send_header("Cache-Control", "no-store")
        h.end_headers()
        if h.command != "HEAD":
            with open(tmp.name, "rb") as f:
                shutil.copyfileobj(f, h.wfile, 1 << 16)
    finally:
        try:
            os.remove(tmp.name)
        except OSError:
            pass


# ------------------------------------------------------------ 붙이기
def install(srv):
    Bad = srv.Bad
    workwhere.STORE["s"] = srv.STORE

    def q1(qs, k, dflt=""):
        return (qs.get(k) or [dflt])[0]

    def wrap(fn):
        def f(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except Err as e:
                raise Bad(e.code, e.msg)
            except _Conflict as c:
                h.send_json(c.body, 409)
                return None
            except OSError as e:
                raise Bad(500, "파일을 다루지 못했어요: %s" % (e.strerror or type(e).__name__))
        return f

    def r_list(h, qs):
        return listing(q1(qs, "where"), q1(qs, "path"))

    def r_read(h, qs):
        return read(q1(qs, "where"), q1(qs, "path"))

    def r_write(h, qs):
        d = h.body(limit=max(srv.MAX_BODY, 4 << 20))
        return write(d.get("where"), d.get("path"), d.get("text"), d.get("etag"))

    def r_watch(h, qs):
        try:
            secs = float(q1(qs, "wait", "25"))
        except ValueError:
            raise Bad(400, "wait 는 숫자예요.")
        return watch(q1(qs, "where"), q1(qs, "path"), q1(qs, "etag") or None, secs)

    def r_search(h, qs):
        try:
            mx = int(q1(qs, "max", "200"))
        except ValueError:
            raise Bad(400, "max 는 숫자예요.")
        return search(q1(qs, "where"), q1(qs, "q"), q1(qs, "case", "0") == "1", q1(qs, "glob") or None, mx, q1(qs, "path"))

    def r_rename(h, qs):
        d = h.body()
        return rename(d.get("where"), d.get("path"), d.get("to"))

    def r_trash(h, qs):
        d = h.body()
        return trash(d.get("where"), d.get("path"))

    def r_restore(h, qs):
        d = h.body()
        return restore(d.get("trashed"), d.get("to"))

    def r_put(h, qs):
        d = h.body(limit=srv.MAX_UPLOAD)
        return put(d.get("where"), d.get("path"), d.get("files"))

    def r_zip(h, qs):
        zip_send(h, q1(qs, "where"), q1(qs, "path"))
        return None

    srv.ROUTES += [(r"/files", "GET", wrap(r_list)), (r"/files/read", "GET", wrap(r_read)), (r"/files/write", "POST", wrap(r_write)),
                   (r"/files/watch", "GET", wrap(r_watch)), (r"/files/search", "GET", wrap(r_search)),
                   (r"/files/rename", "POST", wrap(r_rename)), (r"/files/trash", "POST", wrap(r_trash)),
                   (r"/files/restore", "POST", wrap(r_restore)), (r"/files/put", "POST", wrap(r_put)), (r"/files/zip", "GET", wrap(r_zip))]
    return True
