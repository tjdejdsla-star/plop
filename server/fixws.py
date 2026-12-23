# -*- coding: utf-8 -*-
"""12-03 플롭 고치기 일마다 따로 사본에서 고치고, 끝나면 바뀐 줄만 원본에 합친다 (동시에 여러 개).

예전에는 플롭 고치기 일이 플롭 원본 파일을 직접 고쳐서, 같은 곳을 고칠지 모르는 일끼리는 하나씩만 돌았다(구역 어림, plopfix-334).
이제는 일마다
  <projects>/plop-고치기사본/<일 번호>/plop   이 일이 고치는 사본 (원본을 APFS 복제로 떠 둔 것, 디스크를 거의 안 씀)
                                   /base  뜰 때의 원본 모습 (세 갈래 합치기의 기준)
                                   /plop-ios → 원본 옆 앱 폴더 (사본 안에서 ../plop-ios 가 그대로 열리게)
에서 고치고, 끝나면 merge() 가 기준·사본·지금 원본을 견줘 이 일이 바꾼 줄만 원본에 넣는다(git merge-file).
다른 일이 같은 줄을 먼저 바꿨으면(겹침) 아무 파일도 넣지 않고 rebase() 로 최신 원본에서 새 사본을 떠 이 일의 AI 에게 다시 얹게 한다.
표준 라이브러리와 git(명령) 만 쓴다. git 이 없으면 줄이 겹치지 않아도 원본이 바뀐 파일은 겹침으로 본다.
"""
from __future__ import annotations
import oops
from contextlib import suppress
import difflib, json, os, py_compile, shutil, subprocess, sys, threading, time
import config, oldnames

SKIP_TOP = {"data", "__pycache__", ".git", ".pytest_cache", "data-verify"}
SKIP_DIRS = {"__pycache__", ".pytest_cache", ".git"}
LOCK = threading.Lock()


def on():
    if os.environ.get("PLOP_FIXWS") == "0":
        return False
    try:
        return bool(config.get().get("fix_workspace", True))
    except Exception:
        return True


def root(here):
    return os.environ.get("PLOP_FIXWS_ROOT") or os.path.join(os.path.dirname(os.path.realpath(here)), "plop-고치기사본")


def box(here, jid):
    return os.path.join(root(here), str(int(jid)))


def work_dir(here, jid):
    b = box(here, jid)
    return os.path.join(b, oldnames.box(b))


def _skip_file(name):
    return name.endswith((".pyc", ".pyo")) or ".bak-" in name or name in (".DS_Store",) or name.startswith(".resume-after")


def _clone(src, dst):
    """src 폴더를 dst 로 뜬다. macOS 는 cp -c (복제: 바꾸기 전까지 디스크를 쓰지 않음), 아니면 보통 복사."""
    os.makedirs(dst, exist_ok=True)
    for name in os.listdir(src):
        if name in SKIP_TOP or _skip_file(name):
            continue
        s, d = os.path.join(src, name), os.path.join(dst, name)
        if os.path.islink(s):
            continue
        if sys.platform == "darwin":
            r = subprocess.run(["/bin/cp", "-c", "-R", s, d], capture_output=True)
            if r.returncode == 0:
                continue
        if os.path.isdir(s):
            shutil.copytree(s, d, symlinks=True, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        else:
            shutil.copy2(s, d)
    os.makedirs(os.path.join(dst, "data"), exist_ok=True)


def prepare(here, jid):
    """이 일의 사본을 돌려준다. 없으면 지금 원본에서 뜬다. → 사본 경로"""
    w = work_dir(here, jid)
    if os.path.isdir(w) and os.path.isdir(os.path.join(box(here, jid), "base")):
        return w
    b = box(here, jid)
    tmp = b + ".making"
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    _clone(here, os.path.join(tmp, oldnames.BOX))
    _clone(os.path.join(tmp, oldnames.BOX), os.path.join(tmp, "base"))
    ios = os.path.join(os.path.dirname(os.path.realpath(here)), "plop-ios")
    if os.path.isdir(ios):
        with suppress(OSError):
            os.symlink(ios, os.path.join(tmp, "plop-ios"))
    with open(os.path.join(tmp, "meta.json"), "w", encoding="utf-8") as f:
        json.dump({"job": int(jid), "made": time.time(), "here": os.path.realpath(here)}, f, ensure_ascii=False)
    old = os.path.join(b, "prev")
    if os.path.isdir(old):   # 다시 얹기(rebase) 때 앞 사본은 prev 로 남겨 둔다
        shutil.move(old, os.path.join(tmp, "prev"))
        # 서버만 최신판에 다시 얹는다. 같은 일의 Apple 변경과 기준판은 한 쌍으로 이어 간다.
        for name in ("apple", "apple-version"):
            path = os.path.join(b, name)
            if os.path.exists(path) and not os.path.islink(path):
                os.rename(path, os.path.join(tmp, name))
    shutil.rmtree(b, ignore_errors=True)
    os.rename(tmp, b)
    return work_dir(here, jid)


def _files(top):
    out = set()
    for d, dirs, files in os.walk(top):
        rel = os.path.relpath(d, top)
        if rel == ".":
            dirs[:] = [x for x in dirs if x not in SKIP_TOP]
        dirs[:] = [x for x in dirs if x not in SKIP_DIRS and not os.path.islink(os.path.join(d, x))]
        for fn in files:
            if _skip_file(fn) or os.path.islink(os.path.join(d, fn)):
                continue
            out.add(os.path.normpath(os.path.join(rel, fn)))
    if os.path.join("web", "page.html") in out:
        out.discard(os.path.join("web", "index.html"))   # 조각에서 지은 파일. 합친 뒤 다시 지어진다
    return out


@oops.give(None, OSError)
def _read(p):
    with open(p, "rb") as f:
        return f.read()


def changes(here, jid):
    """사본에서 바뀌거나 새로 생긴 파일(상대 경로)과 지운 파일."""
    b, w = os.path.join(box(here, jid), "base"), work_dir(here, jid)
    if not os.path.isdir(w):
        return [], []
    fb, fw = _files(b), _files(w)
    changed = sorted(r for r in fw if _read(os.path.join(w, r)) != _read(os.path.join(b, r)))
    gone = sorted(fb - fw)
    return changed, gone


def _merge3(live, base, work):
    """세 갈래 합치기. → (합친 내용 또는 None(겹침))"""
    if b"\0" in (live or b"")[:8000] + (work or b"")[:8000]:
        return None   # 그림 같은 파일은 줄 단위로 못 합친다
    tmpd = os.path.join(os.environ.get("TMPDIR", "/tmp"), "plopws-%d-%d" % (os.getpid(), threading.get_ident()))
    os.makedirs(tmpd, exist_ok=True)
    try:
        ps = []
        for name, data in (("live", live), ("base", base), ("work", work)):
            p = os.path.join(tmpd, name)
            with open(p, "wb") as f:
                f.write(data or b"")
            ps.append(p)
        try:
            r = subprocess.run(["git", "merge-file", "-p", "-q"] + ps, capture_output=True, timeout=60)
        except (OSError, subprocess.SubprocessError):
            return None
        return r.stdout if r.returncode == 0 else None
    finally:
        shutil.rmtree(tmpd, ignore_errors=True)


def _write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".plopws-tmp"
    with open(tmp, "wb") as f:
        f.write(data)
    with suppress(OSError):
        shutil.copymode(path, tmp)
    os.replace(tmp, path)


def merge(here, jid, data_dir=None):
    """이 일이 사본에서 바꾼 것을 원본에 합친다. 한 번에 한 일씩.
    → {"ok": bool, "files": [합친 것], "conflicts": [겹친 것], "broken": [문법이 깨진 것], "gone": [사본에서 지운 것(원본은 그대로)], "py": 서버 코드를 바꿨나}"""
    here = os.path.realpath(here)
    b, w = os.path.join(box(here, jid), "base"), work_dir(here, jid)
    with LOCK:
        lockf = open(os.path.join(root(here), ".merge.lock"), "a")
        try:
            with suppress(ImportError):
                import fcntl
                fcntl.flock(lockf, fcntl.LOCK_EX)
            changed, gone = changes(here, jid)
            plan, conflicts = [], []
            for rel in changed:
                vb, vw, vl = _read(os.path.join(b, rel)), _read(os.path.join(w, rel)), _read(os.path.join(here, rel))
                if vl == vw:
                    continue   # 원본이 이미 같다
                if vl == vb:
                    plan.append((rel, vw, vl))   # 그사이 원본을 아무도 안 바꿨다
                    continue
                if vb is None or vl is None:
                    conflicts.append(rel)   # 한쪽만 새로 만들었거나 원본에서 지워졌다
                    continue
                got = _merge3(vl, vb, vw)
                if got is None:
                    conflicts.append(rel)
                else:
                    plan.append((rel, got, vl))
            res = {"ok": False, "files": [r for r, _, _ in plan], "conflicts": conflicts, "broken": [], "gone": gone,
                   "py": any(r.endswith(".py") and not r.startswith("tests" + os.sep) for r, _, _ in plan)}
            if conflicts:
                res["files"] = []
                return res
            done = []
            try:
                for rel, data, old in plan:
                    dst = os.path.join(here, rel)
                    # 합치기 전 원본은 plop 밖 사본 상자(plop-고치기사본/N/bak)에 둔다. plop 안에 .bak 을 만들지 않는다(CLAUDE.md).
                    bak = os.path.join(box(here, jid), "bak", rel)
                    if old is not None and not os.path.exists(bak):
                        _write(bak, old)
                    _write(dst, data)
                    done.append((rel, old))
                expected = {rel: data for rel, data, _ in plan}
                for rel, _ in done:
                    if _read(os.path.join(here, rel)) != expected[rel]:
                        res["broken"].append(rel)
                        continue
                    if rel.endswith(".py"):
                        try:
                            py_compile.compile(os.path.join(here, rel), doraise=True,
                                               cfile=os.path.join(os.environ.get("TMPDIR", "/tmp"), "plopws-check.pyc"))
                        except py_compile.PyCompileError:
                            res["broken"].append(rel)
            except OSError as e:
                res["broken"].append("%s (%s)" % (rel, type(e).__name__))
            if res["broken"]:   # 합친 결과가 깨졌으면 이 일이 넣은 것을 모두 되돌린다
                for rel, old in done:
                    dst = os.path.join(here, rel)
                    if old is None:
                        with suppress(OSError):
                            os.remove(dst)
                    else:
                        _write(dst, old)
                res["files"] = []
                return res
            res["ok"] = True
            _record(data_dir or os.path.join(here, "data"), here, jid)
            return res
        finally:
            lockf.close()


def _record(data_dir, here, jid):
    """합친 기록과 바뀐 줄을 data/fixws/<번호>.diff 로 남긴다(사본은 지워도 무엇을 넣었는지 볼 수 있게)."""
    with suppress(OSError):
        d = os.path.join(data_dir, "fixws")
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, "%d.diff" % int(jid)), "w", encoding="utf-8") as f:
            f.write(diff_text(here, jid))


def diff_text(here, jid, limit=400000):
    b, w = os.path.join(box(here, jid), "base"), work_dir(here, jid)
    changed, gone = changes(here, jid)
    out = []
    for rel in changed:
        vb, vw = _read(os.path.join(b, rel)) or b"", _read(os.path.join(w, rel)) or b""
        if b"\0" in vb[:8000] + vw[:8000]:
            out.append("바이너리 파일 바뀜: %s\n" % rel)
            continue
        out.extend(difflib.unified_diff(vb.decode("utf-8", "replace").splitlines(True), vw.decode("utf-8", "replace").splitlines(True),
                                        "기준/" + rel, "고친것/" + rel, n=3))
    for rel in gone:
        out.append("사본에서 지움(원본은 그대로 둠): %s\n" % rel)
    text = "".join(out)
    return text if len(text) <= limit else text[:limit] + "\n… (너무 길어 잘림)\n"


def rebase(here, jid):
    """겹쳤을 때: 지금 사본과 바뀐 줄을 prev/ 에 남기고, 최신 원본에서 새 사본을 뜬다. → (새 사본, 앞서 바꾼 줄 파일)"""
    b = box(here, jid)
    prev = os.path.join(b, "prev")
    shutil.rmtree(prev, ignore_errors=True)
    os.makedirs(prev)
    dpath = os.path.join(prev, "changes.diff")
    with open(dpath, "w", encoding="utf-8") as f:
        f.write(diff_text(here, jid))
    shutil.move(work_dir(here, jid), os.path.join(prev, oldnames.BOX))
    shutil.rmtree(os.path.join(b, "base"), ignore_errors=True)
    return prepare(here, jid), dpath


def drop(here, jid):
    shutil.rmtree(box(here, jid), ignore_errors=True)


def sweep(here, finished, keep_sec=2 * 86400):
    """끝난 일(finished(일 번호) 가 참)의 사본 가운데 오래된 것을 치운다. 다시 켤 때 한 번."""
    r = root(here)
    try:
        names = os.listdir(r)
    except OSError:
        return
    now = time.time()
    for n in names:
        p = os.path.join(r, n)
        if n.endswith(".making") or (n.isdigit() and finished(int(n))):
            with suppress(OSError):
                if now - os.path.getmtime(p) > (600 if n.endswith(".making") else keep_sec):
                    shutil.rmtree(p, ignore_errors=True)
