# -*- coding: utf-8 -*-
"""각자 자리 (site-1210): plop 의 모든 코드 일은 원본이 아닌 이 일만의 자리에서 고치고,
검토(직접 돌려 본 검토)를 통과한 뒤에만 원본에 합치고, 문제가 생기면 한 번에 되돌린다.

2026-12-10 로드맵 2단계 "모든 코드 일 각자 작업 자리·되돌리기". 이미 있던 것과 합친 모양:
  - plop 자기 코드(projects/plop, git 아님) : 예전 그대로 fixws 사본(plop-고치기사본/<번호>)에서 고치고 세 갈래로 합친다.
                                            여기서 더한 것: 검토가 '안 됨'이면 합치지 않고 자리에 둔다, 합칠 때마다 전·후를 적어 되돌릴 수 있게.
  - 다른 앱·저장소(git)                    : 이 일만의 자리 = git worktree, 가지 plop-<번호>, 한곳(projects/plop-일자리/<번호>/<이름>)에 모은다.
                                            예전에는 AI 가 그때그때 ~/Projects 옆에 MyApp-470 같은 사본을 만들고 치우지 않았다(60개).
                                            끝나면 plop 이 자리에서 커밋 → 검토 통과면 원본 가지에 merge --no-ff → 자리 치움(가지는 남김).
                                            겹치면 같은 일에 '최신을 받아 겹침을 풀어라'로 다시 세우고(2번까지), 그래도 안 되면 자리에 둔다.
  - 되돌리기                               : 일마다 data/site/<번호>.json 에 합친 차례를 모두 적는다. POST /site/<번호>/undo 하나로
                                            git 은 merge 커밋을 revert(기록을 지우지 않음), plop 코드는 합칠 때 적어 둔 전 모습으로 세 갈래 되돌림.
  - 덮어쓰기 지킴(guard)·백업              : 그대로 둔다. 합치기 전에 guard.backup 으로 원본 가지 끝·저장 안 한 바뀜을 한 번 더 묶는다.
                                            guard_hook 은 원본 폴더에 바로 쓰려 하면 자리를 열라고 막는다(예전엔 '../이름-plop-N 사본을 만들라'고 했다).

표준 라이브러리와 git 명령만 쓴다. 무엇이 틀려도 일을 멈추지 않는다(합치기를 못 하면 자리에 두고 말로 알린다).

API (worksite.install 이 붙인다)
  GET  /site                    최근 자리 목록
  GET  /site/<번호>             그 일의 자리·합친 차례·되돌릴 수 있나
  POST /site/<번호>/undo        그 일이 원본에 넣은 것을 모두 되돌린다
  POST /site/<번호>/merge       검토에서 막혀 자리에 둔 것을 그래도 합친다
  POST /site/<번호>/drop        자리에 둔 것을 합치지 않고 버린다(가지 plop-<번호> 는 남긴다)
명령줄 (일 AI 가 부른다)
  python3 worksite.py open <저장소 안 경로> <일 번호>     자리를 열고 경로를 알려 준다(이미 있으면 그 자리)
"""
from __future__ import annotations
from contextlib import suppress
import devkit
import oops  # c1-1210
import safefile  # a1-1210

import hooks   # 본체에 끼어드는 자리 (hooks.py)
import fcntl, json, os, re, shutil, subprocess, sys, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.expanduser("~")
BRANCH = "plop-%d"            # guard 가 '이 줄의 것'으로 알아보는 이름 (guard.scan plop_br)
FIX_RETRY = 2                 # 겹쳐서 다시 세우는 횟수
KEEP_DONE = 86400             # 합친·빈·버린 자리는 끝난 뒤 이만큼 지나면 치운다
COMMIT_BODY = None           # gitpr-1211 일 번호 → 커밋 본문(결과 요약). gitpr 조각이 채운다
COMMIT_TITLE = None          # proj2-1211(221) (일 번호, 제목) → 커밋 첫 줄 또는 None. projhome 조각이 채운다
HOLD = None                  # auto3-1211(366) 일 번호 → 합치지 않고 자리에 둘 까닭 또는 None. aiflow(경주)가 채운다
PLAIN_MAX = 300 * 1024 * 1024   # proj2-1211(198) git 아닌 폴더 사본은 이 크기까지
PLAIN_SKIP = ("node_modules", ".venv", "venv", "__pycache__", "DerivedData", ".build", "build", "dist", ".next", "Pods", ".git")
KEEP_HELD = 14 * 86400        # 자리에 둔 것은 이만큼 기다린 뒤 자리만 치운다(가지는 남김)
COPY_SKIP = {"build", ".build", "DerivedData", "node_modules", ".venv", "venv", "__pycache__", "dist", ".next",
             ".gradle", "Pods", ".swiftpm", ".pytest_cache", ".mypy_cache", "xcuserdata", ".DS_Store"}
COPY_FILE_MAX = 5 << 20
COPY_DIR_MAX = 20 << 20
COPY_COUNT = 300
_lock = threading.RLock()
_tl = threading.local()


# ------------------------------------------------------------ 설정·자리
def conf():   # 설정 칸 읽기는 config.part 하나로
    import config
    return config.part("site")


def on():
    if os.environ.get("PLOP_SITE") == "0":
        return False
    return not conf().get("off")


def root():
    return os.environ.get("PLOP_SITE_ROOT") or os.path.join(os.path.dirname(HERE), "plop-일자리")


def data_dir():
    return os.environ.get("PLOP_DATA") or os.path.join(HERE, "data")


def rec_path(jid, data=None):
    return os.path.join(data or data_dir(), "site", "%d.json" % int(jid))


def load(jid, data=None):
    try:
        with open(rec_path(jid, data), encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return {"job": int(jid), "sites": [], "hub": []}


_saves = [0]


def saves():
    """이 프로그램이 자리 기록을 적은 횟수. 같으면 그사이 여기서는 바뀌지 않았다."""
    return _saves[0]


def save(rec, data=None):
    p = rec_path(rec["job"], data)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    safefile.write_json(p, rec, indent=1)
    _saves[0] += 1


class _flock:
    """프로세스 사이 자물쇠 (plop 서버와 AI 가 부른 명령줄이 같은 저장소에 동시에 자리를 열지 않게)."""

    def __init__(self, name="site"):
        os.makedirs(root(), exist_ok=True)
        self.p = os.path.join(root(), ".%s.lock" % name)

    def __enter__(self):
        _lock.acquire()
        try:   # 열기·잠그기가 실패하면 _lock 이 영영 안 풀려 일 시작·합치기가 모두 멈춘다(12-17 점검 높음 8)
            self.f = open(self.p, "a")
            try:
                fcntl.flock(self.f, fcntl.LOCK_EX)
            except BaseException:
                self.f.close()
                raise
        except BaseException:
            _lock.release()
            raise
        return self

    def __exit__(self, *a):
        try:
            fcntl.flock(self.f, fcntl.LOCK_UN)
            self.f.close()
        finally:
            _lock.release()


# plop 이 스스로 부르는 git 에서만 덮는 값. 훅은 저장소에 든 파일이기도 해서 AI 가 고친 훅이 묻지 않고 돌 수 있고, 서명 창이 뜨면 뒤에서 멈춘다.
OURS = ["--literal-pathspecs"] + [x for v in ("core.hooksPath=/dev/null", "core.fsmonitor=false", "commit.gpgSign=false", "merge.autoStash=false",
                    "core.quotepath=false", "diff.noprefix=false", "diff.mnemonicPrefix=false") for x in ("-c", v)]


def git(d, *args, timeout=60):
    """→ (돌려준 수, 나온 글, 오류 글)"""
    try:
        p = subprocess.run(["git", "-C", d] + OURS + [str(a) for a in args], capture_output=True, text=True, timeout=timeout,
                           env=dict(os.environ, LC_ALL="C", GIT_TERMINAL_PROMPT="0", GIT_EDITOR="true", GIT_MERGE_AUTOEDIT="no"))
        return p.returncode, p.stdout, p.stderr
    except Exception as e:
        return 99, "", "%s %s" % (type(e).__name__, e)


def _out(d, *args, timeout=60):
    rc, out, _ = git(d, *args, timeout=timeout)
    return out.strip() if rc == 0 else None


def _names(d, *args):
    return [x for x in (_out(d, *args) or "").splitlines() if x.strip()]


def _last(*said):
    """git 이 한 말의 마지막 줄."""
    return ("\n".join(said).strip().splitlines() or ["?"])[-1][:120]


def _mid(d):
    """하다 만 합치기·되돌리기·옮기기가 있나. 원본에 있으면 사람이 하던 것이라 손대지 않는다."""
    g = _out(d, "rev-parse", "--absolute-git-dir") or d
    return next((x for x in ("rebase-merge", "rebase-apply", "sequencer", "MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD")
                 if os.path.exists(os.path.join(g, x))), "")


def _trash():
    import files
    return files.trash_dir()


def top_of(path):
    """경로 → 그 경로가 든 작업 폴더 맨 위 (git 이 아니거나 집·Work 전체면 None)."""
    p = os.path.abspath(os.path.expanduser(str(path)))
    d = p if os.path.isdir(p) else os.path.dirname(p)
    while d and not os.path.isdir(d):
        nd = os.path.dirname(d)
        if nd == d:
            return None
        d = nd
    t = _out(d, "rev-parse", "--show-toplevel", timeout=8)
    if not t or os.path.realpath(t) in (os.path.realpath(HOME), os.path.realpath(os.path.join(HOME, "Work"))):
        return None
    return t


@oops.give(False)
def in_root(path):
    r = os.path.realpath(root())
    return os.path.realpath(path) == r or os.path.realpath(path).startswith(r + os.sep)


def exempt(path):
    """자리 없이 바로 써도 되는 곳: plop 코드(fixws 가 맡음), 자리 안, 결과물 자리(drafts), 정리대기."""
    rp = os.path.realpath(path)
    if in_root(rp) or rp.startswith(os.path.realpath(HERE) + os.sep) or rp == os.path.realpath(HERE):
        return True
    with oops.quiet():
        import config
        work = os.path.join(HOME, "Work")
        for sub in (config.drafts(), config.get().get("trash") or "_정리대기"):
            if sub and rp.startswith(os.path.realpath(os.path.join(work, sub)) + os.sep):
                return True
    return "/plop-고치기사본/" in rp


# ------------------------------------------------------------ 자리 열기
def _fetch_on():
    return os.environ.get("PLOP_SITE_FETCH") != "0" and conf().get("fetch", True) is not False


def _fetch(top, *what, timeout=25):
    """site2-1211: 원격 받기(묻는 창 없이, 못 받으면 조용히 그만)."""
    return git(top, "-c", "core.sshCommand=ssh -o BatchMode=yes -o ConnectTimeout=8", "fetch", "--quiet", "--no-tags", *what, timeout=timeout)[0] == 0


def _fresh_base(top, base_branch):
    """site2-1211(177): 자리를 열기 전 원격을 받아 본다. 원본 가지가 원격보다 뒤처지기만 했으면 원격 끝에서 시작하고,
    갈라졌으면 원본 그대로 두고 말로 알린다. → (시작할 커밋 또는 None, 말)"""
    if not base_branch or not _fetch_on():
        return None, ""
    up = _out(top, "rev-parse", "--abbrev-ref", "--symbolic-full-name", base_branch + "@{upstream}")
    if not up or "/" not in up:
        return None, ""
    remote, rb = up.split("/", 1)
    if not _fetch(top, remote, rb):
        return None, ""
    lh, rh = _out(top, "rev-parse", base_branch), _out(top, "rev-parse", up)
    if not lh or not rh or lh == rh:
        return None, ""
    try:
        behind = int(_out(top, "rev-list", "--count", "%s..%s" % (lh, rh)) or 0)
        ahead = int(_out(top, "rev-list", "--count", "%s..%s" % (rh, lh)) or 0)
    except ValueError:
        return None, ""
    if behind and not ahead:
        return rh, "원본 %s 가 원격보다 %d커밋 뒤처져 있어서 최신(%s)에서 시작했어요" % (base_branch, behind, up)
    if behind:
        return None, "원본 %s 가 원격 %s 와 갈라져 있어요(원격에만 %d커밋). 원본 그대로에서 시작했어요" % (base_branch, up, behind)
    return None, ""


def _resolve_from(top, frm):
    """site2-1211(176·178): '어디서 시작할지' → (시작 커밋, 합칠 가지 또는 None, 이름, PR 인가) 또는 (None, None, 까닭, False).
    가지 이름(로컬·원격), pr:번호·#번호·PR 주소, 커밋."""
    frm = str(frm or "").strip()
    m = re.match(r"^(?:pr[:#]?\s*|#)(\d+)$", frm, re.I) or re.search(r"/pulls?/(\d+)", frm)
    if m:
        n = int(m.group(1))
        if not _fetch(top, "origin", "pull/%d/head" % n, timeout=60):
            return None, None, "PR #%d 을 받지 못했어요" % n, False
        rev = _out(top, "rev-parse", "FETCH_HEAD")
        br = "pr-%d" % n
        if not _out(top, "rev-parse", "--verify", "--quiet", "refs/heads/" + br):
            git(top, "branch", br, rev)
        return rev, br, "PR #%d" % n, True
    if not frm or frm.startswith("-") or ".." in frm:
        return None, None, "시작할 곳이 이상해요: %s" % frm[:60], False
    if _out(top, "rev-parse", "--verify", "--quiet", "refs/heads/" + frm):
        up = _out(top, "rev-parse", "--abbrev-ref", "--symbolic-full-name", frm + "@{upstream}")
        if up and "/" in up and _fetch(top, *up.split("/", 1)):
            lh, rh = _out(top, "rev-parse", frm), _out(top, "rev-parse", up)
            if lh and rh and lh != rh and git(top, "merge-base", "--is-ancestor", lh, rh)[0] == 0:
                git(top, "update-ref", "refs/heads/" + frm, rh, lh)   # 뒤처지기만 했으면 앞으로
        return _out(top, "rev-parse", frm), frm, "가지 %s" % frm, False
    _fetch(top, "origin", frm)
    if _out(top, "rev-parse", "--verify", "--quiet", "refs/remotes/origin/" + frm):
        git(top, "branch", "--track", frm, "origin/" + frm)
        return _out(top, "rev-parse", frm), frm, "가지 %s" % frm, False
    rev = _out(top, "rev-parse", "--verify", "--quiet", frm + "^{commit}")
    if rev:
        return rev, None, "커밋 %s" % rev[:8], False
    return None, None, "그런 가지·커밋이 없어요: %s" % frm[:60], False


def _teardown(s):
    """site2-1211(184): plop.json 의 teardown 을 자리를 치우기 전에 돌린다(입력 없이, 시간 제한)."""
    d = s.get("dir") or ""
    spec = read_setup(s.get("origin") or "") or {}
    td = str(spec.get("teardown") or "").strip()[:300]
    # 치우기 명령은 물을 자리가 없어 'run' 일 때만, 남의 PR 에서 연 자리는 돌리지 않는다(12-17 점검 중간)
    if not td or not os.path.isdir(d) or spec.get("policy") != "run" or (s.get("prep") or {}).get("careful") or s.get("teardown_done"):
        return None
    try:
        lim = max(10, min(600, int(spec.get("teardown_timeout") or 120)))
    except (TypeError, ValueError):
        lim = 120
    try:
        p = subprocess.Popen(td, shell=True, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             start_new_session=True)
        try:
            rc = p.wait(timeout=lim)
        except subprocess.TimeoutExpired:   # 셸만 끄면 그 아래가 남았다: 무리째 끈다
            with suppress(OSError):
                os.killpg(p.pid, 9)
            p.wait(timeout=5)
            rc = 124
        s["teardown_done"] = {"rc": rc, "at": time.time()}
    except Exception as e:
        s["teardown_done"] = {"rc": 99, "at": time.time()}
        oops.note(e)
    return s["teardown_done"]


def _prune_branch(s, force=False):
    """site2-1211(193): 원본 가지에 이미 들어간 plop-N 가지는 지운다(force 면 안 합친 것도). 지웠으면 True."""
    o, br = s.get("origin") or "", s.get("branch") or ""
    if not br or not os.path.isdir(o) or s.get("branch_gone"):
        return False
    tip = _out(o, "rev-parse", "--verify", "--quiet", "refs/heads/" + br)
    if not tip:
        s["branch_gone"] = True
        return False
    if _folder_of(o, br):
        return False
    base = s.get("base_branch")
    inside = bool(base) and git(o, "merge-base", "--is-ancestor", tip, "refs/heads/" + base)[0] == 0
    if not (inside or force):
        return False
    if git(o, "branch", "-D" if (force and not inside) else "-d", br)[0] == 0 or (inside and git(o, "branch", "-D", br)[0] == 0):
        s["branch_gone"] = True
        return True
    return False


def unmerged(jids, data=None):
    """site2-1211(194): 이 일들이 원본에 아직 안 넣은 고친 것. → {"files": n, "sites": [이름], "say"}"""
    files, names = set(), []
    for jid in jids or []:
        try:
            rec = load(int(jid), data)
        except Exception:
            continue
        for s in rec["sites"]:
            if s.get("state") not in ("open", "held"):
                continue
            o, br = s.get("origin") or "", s.get("branch") or ""
            n0 = len(files)
            base = s.get("base_branch")
            if base and _out(o, "rev-parse", "--verify", "--quiet", "refs/heads/" + br):
                for f in (_out(o, "diff", "--name-only", "%s...%s" % (base, br)) or "").splitlines():
                    if f.strip():
                        files.add((s["name"], f.strip()))
            if os.path.isdir(s.get("dir") or ""):
                for l in (_out(s["dir"], "status", "--porcelain") or "").splitlines():
                    if l.strip():
                        files.add((s["name"], l[3:].strip()))
            if len(files) > n0 and s["name"] not in names:
                names.append(s["name"])
    say = ("합치지 않은 고친 것 %d개가 있어요(%s). 지우면 자리는 치우지만 가지 plop-N 에는 남아요." % (len(files), ", ".join(names[:3]))) if files else ""
    return {"files": len(files), "sites": names, "say": say}


def _du(path):
    n = 0
    for dp, dn, fn in os.walk(path):
        dn[:] = [x for x in dn if not os.path.islink(os.path.join(dp, x))]
        for f in fn:
            with suppress(OSError):
                n += os.lstat(os.path.join(dp, f)).st_size
    return n


_space = {"at": 0, "v": None}


def space(fresh=False):
    """site2-1211(216): plop 작업 자리 수·크기(10분 캐시). → {"n", "gb", "old": 3일 넘게 안 건드린 자리 수}"""
    if not fresh and _space["v"] is not None and time.time() - _space["at"] < 600:
        return _space["v"]
    r = root()
    n = old = size = 0
    now = time.time()
    with suppress(OSError):
        for j in os.listdir(r):
            jd = os.path.join(r, j)
            if not (j.isdigit() and os.path.isdir(jd)):
                continue
            for name in os.listdir(jd):
                d = os.path.join(jd, name)
                if os.path.isdir(d):
                    n += 1
                    size += _du(d)
                    if now - os.path.getmtime(d) > 3 * 86400:
                        old += 1
    v = {"n": n, "gb": round(size / 1e9, 2), "old": old,
         "say": ("plop 작업 자리 %d개 · %s" % (n, ("%.1f GB" % (size / 1e9)) if size >= 1e9 else ("%d MB" % max(1, size // 10**6)))) if n else "plop 작업 자리가 없어요"}
    _space.update(at=now, v=v)
    return v


def clean_old(days=3, data=None, busy=None):
    """site2-1211(216): days 일 넘게 안 건드린 자리를 치운다(도는 일 것은 남김, 남은 바뀜은 가지에 커밋해 둠). → 치운 수"""
    d = os.path.join(data or data_dir(), "site")
    try:
        names = [x for x in os.listdir(d) if x.endswith(".json") and x[:-5].isdigit()]
    except OSError:
        return 0
    now, n = time.time(), 0
    for x in names:
        jid = int(x[:-5])
        if busy and busy(jid):
            continue
        with _flock():
            rec = load(jid, data)
            ch = False
            for s in rec["sites"]:
                dd = s.get("dir") or ""
                if s.get("state") not in ("open", "held") or not os.path.isdir(dd):
                    continue
                try:
                    if now - os.path.getmtime(dd) < days * 86400:
                        continue
                except OSError:
                    continue
                _commit_site(s, jid, s.get("title"))
                _remove_worktree(s)
                s.update(state="held" if s.get("state") == "held" else "left", why=s.get("why") or "오래돼서 자리만 치웠어요(가지는 남김)")
                ch, n = True, n + 1
            if ch:
                save(rec, data)
    _space["v"] = None
    return n


def read_setup(origin):
    """b3-1210 (Orca orca.yaml 참고): 저장소 맨 위 plop.json
    {"setup": "npm ci", "share": ["node_modules"], "policy": "ask" | "run" | "skip"}. 없거나 깨졌으면 None.
    run: 자리를 열 때 plop 이 준비 명령을 돌림. ask(기본): 일 AI 에게 알려 평소 권한대로 돌리게. skip: 알리지 않음."""
    try:
        with open(os.path.join(origin, "plop.json"), encoding="utf-8") as f:
            d = json.load(f)
    except OSError:
        d = None
    except ValueError as e:   # site-1211(800) 깨진 plop.json 은 결과 첫머리·diag 에 한 줄
        d = None
        with oops.quiet():
            import siteopts
            siteopts.bad_setup(origin, e)
    with oops.quiet():   # site-1211(181·56) plop 쪽 프로젝트 규칙 위에 plop.json 을 덮음
        import siteopts
        return siteopts.setup_spec(origin, d if isinstance(d, dict) else None)
    return d if isinstance(d, dict) else None


def _prepare(origin, site, careful=False):
    """함께 쓸 폴더를 원본에 잇고(심볼릭 링크, git 이 모르게 info/exclude 에), policy 가 run 이면 준비 명령을 돌린다."""
    spec = read_setup(origin)
    if not spec:
        return None
    out = {"shared": [], "setup": str(spec.get("setup") or "")[:300], "policy": str(spec.get("policy") or "ask")}
    if careful:   # site2-1211(178) 남이 보낸 PR 에서 시작하면 돌리기 전에 묻기(치우기 명령도 돌리지 않게 표시는 늘)
        out["careful"] = True
        if out["policy"] == "run":
            out["policy"] = "ask"
    ex = []
    for rel in list(spec.get("share") or [])[:10]:
        rel = str(rel).strip().strip("/")
        if not rel or os.path.isabs(rel) or ".." in rel.split("/") or rel.startswith(".git"):
            continue
        src, dst = os.path.join(origin, rel), os.path.join(site, rel)
        if os.path.exists(src) and not os.path.lexists(dst):   # site-1211 파일도 잇는다
            with suppress(OSError):
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                os.symlink(src, dst)
                out["shared"].append(rel)
                ex.append("/" + rel)
    if ex:
        with suppress(OSError):
            p = _out(site, "rev-parse", "--git-path", "info/exclude")
            p = p if os.path.isabs(p) else os.path.join(site, p)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            have = open(p, encoding="utf-8").read() if os.path.exists(p) else ""
            add = [x for x in ex if x not in have.split("\n")]
            if add:
                with open(p, "a", encoding="utf-8") as f:
                    f.write(("" if have.endswith("\n") or not have else "\n") + "# plop 함께 쓰는 폴더 (b3-1210)\n" + "\n".join(add) + "\n")
    if out["setup"] and out["policy"] == "run":
        # diag-1211(916): 입력을 기다리며 멈추지 않게(stdin 없음), 시간 제한 뒤 건너뛰고 일은 이어 감
        try:
            lim = max(30, min(3600, int(spec.get("setup_timeout") or 600)))
        except (TypeError, ValueError):
            lim = 600
        try:
            r = subprocess.run(out["setup"], shell=True, cwd=site, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=lim)
            out["rc"], out["tail"] = r.returncode, (r.stdout + r.stderr)[-600:]
        except subprocess.TimeoutExpired:
            out["rc"], out["tail"] = 124, "준비 명령이 %d분 넘게 걸려 건너뛰었어요. 일은 이어서 해요." % (lim // 60 or 1)
    return out


def _copy_ignored(origin, site):
    """원본에만 있는 무시 파일(열쇠 설정·.env 같은 것)을 자리에 복제한다. 빌드 찌꺼기·큰 것은 건너뛴다."""
    rc, out, _ = git(origin, "ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z", timeout=30)
    if rc != 0:
        return 0
    n = 0
    try:   # site-1211
        _shared = set((read_setup(origin) or {}).get("share") or [])
    except Exception:
        _shared = set()
    for rel in [x for x in out.split("\0") if x][:2000]:
        if n >= COPY_COUNT:
            break
        parts = rel.rstrip("/").split("/")
        if any(p in COPY_SKIP for p in parts) or rel.rstrip("/") in _shared:   # site-1211 함께 쓰는 것은 링크로(복제 안 함)
            continue
        s, d = os.path.join(origin, rel.rstrip("/")), os.path.join(site, rel.rstrip("/"))
        if os.path.exists(d) or os.path.islink(s):
            continue
        try:
            if os.path.isdir(s):
                size = 0
                for dp, dn, fn in os.walk(s):
                    dn[:] = [x for x in dn if x not in COPY_SKIP]
                    size += sum(os.path.getsize(os.path.join(dp, f)) for f in fn if os.path.isfile(os.path.join(dp, f)))
                    if size > COPY_DIR_MAX:
                        break
                if size > COPY_DIR_MAX:
                    continue
            elif os.path.getsize(s) > COPY_FILE_MAX:
                continue
            os.makedirs(os.path.dirname(d), exist_ok=True)
            r = subprocess.run(["/bin/cp", "-c", "-R", s, d], capture_output=True) if sys.platform == "darwin" else None
            if r is None or r.returncode != 0:
                if os.path.isdir(s):
                    shutil.copytree(s, d, symlinks=True)
                else:
                    shutil.copy2(s, d)
            n += 1
        except OSError:
            continue
    return n


@oops.give('new')
def _site_mode(jid, data=None):   # site-1211(174) 맡길 때 고른 작업 자리 옵션: new | direct | reuse:N
    import siteopts
    return siteopts.mode_of(jid, data)


def open_site(path, jid, title="", data=None, frm=None):
    """이 일의 자리를 연다(있으면 그대로). → {"dir", "branch", "origin", "base_branch", "new", "dirty"} 또는 {"error"}"""
    jid = int(jid)
    top = top_of(path)
    if not top:
        say = ""
        with oops.quiet():
            say = plain_snap(path, jid, data)   # proj2-1211(198)
        return {"error": "git 저장소가 아니에요: %s (git 이 아닌 폴더는 자리 없이 고쳐요)%s" % (path, say)}
    if _site_mode(jid, data) == "direct":   # site-1211(174)
        return {"error": "이 일은 맡길 때 '원본에서 바로'를 골라 자리 없이 원본에서 고쳐요: %s" % top}
    if in_root(top):
        rec = load(jid, data)
        for s in rec["sites"]:
            if os.path.realpath(s["dir"]) == os.path.realpath(top):
                return dict(s, new=False)
        return {"error": "다른 일의 자리예요: %s. 원본 저장소 경로를 주세요." % top}
    if exempt(top):
        return {"error": "이 폴더는 자리 없이 바로 고쳐도 돼요: %s" % top}
    with _flock():
        rec = load(jid, data)
        origin = os.path.realpath(top)
        for s in rec["sites"]:
            if s["origin"] == origin and s.get("state") == "open" and os.path.isdir(s["dir"]):
                return dict(s, new=False)
        base_branch = _out(top, "symbolic-ref", "--quiet", "--short", "HEAD")
        head = _out(top, "rev-parse", "HEAD")
        if not head:
            return {"error": "저장소에 커밋이 아직 없어요: %s" % top}
        fresh_say, from_say, from_pr = "", "", False   # site2-1211
        if frm:
            rev, fb, from_say, from_pr = _resolve_from(top, frm)
            if not rev:
                return {"error": from_say}
            head, base_branch = rev, fb
        else:
            with oops.quiet():
                rh, fresh_say = _fresh_base(top, base_branch)
                if rh:
                    head = rh
        br = BRANCH % jid
        with oops.quiet():   # site-1211(174·56) 가지 접두(프로젝트 규칙)·reuse:N 이면 그 일의 자리·가지를 이어 씀
            import siteopts
            _took, br = siteopts.hook_open(jid, top, origin, rec, data)
            if _took:
                _took["title"] = title[:80] or _took.get("title", "")
                rec["sites"] = [x for x in rec["sites"] if x["origin"] != origin] + [_took]
                save(rec, data)
                return dict(_took, new=True, dirty=0)
        names = {s["name"] for s in rec["sites"] if s["origin"] != origin}
        name = os.path.basename(origin) or "repo"
        while name in names:
            name += "-2"
        site = os.path.join(root(), str(jid), name)
        if os.path.isdir(site) and not _out(site, "rev-parse", "--show-toplevel"):
            _aside(site)   # 반쯤 만들다 만 자리
        git(top, "worktree", "prune")
        prep = None   # b3-1210
        if not os.path.isdir(site):
            os.makedirs(os.path.dirname(site), exist_ok=True)
            exists = _out(top, "rev-parse", "--verify", "--quiet", "refs/heads/" + br)
            if exists:
                held = [s for s in rec["sites"] if s["origin"] == origin and s.get("state") == "held"]
                merged = git(top, "merge-base", "--is-ancestor", exists, head)[0] == 0
                if merged or not held:   # 앞 차례가 이미 합쳐졌으면 최신 원본에서 다시 시작
                    if merged and br == BRANCH % jid:   # site-1211 이어 쓰는 남의 가지는 그대로
                        git(top, "branch", "-f", br, head)
                    rc, _, err = git(top, "worktree", "add", site, br, timeout=300)
                else:                    # 자리에 둔 앞 차례를 이어 한다
                    rc, _, err = git(top, "worktree", "add", site, br, timeout=300)
            else:
                rc, _, err = git(top, "worktree", "add", "-b", br, site, head, timeout=300)
            if rc != 0:
                return {"error": "자리를 열지 못했어요: %s" % _last(err)}
            _copy_ignored(top, site)
            try:
                prep = _prepare(top, site, careful=from_pr)   # b3-1210 plop.json
            except Exception:
                prep = None
        dirty = len([l for l in (_out(top, "status", "--porcelain", "--untracked-files=no") or "").splitlines() if l.strip()])
        s = {"kind": "git", "name": name, "origin": origin, "dir": site, "branch": br, "base_branch": base_branch,
             "base": _out(site, "rev-parse", "HEAD") or head, "opened": time.time(), "state": "open", "title": title[:80]}
        if prep:
            s["prep"] = prep
        if frm:
            s["from"] = from_say
        if fresh_say:
            s["fresh"] = fresh_say
        old = [x for x in rec["sites"] if x["origin"] == origin]
        if old:   # 같은 저장소의 앞 차례 기록(합친 차례들)은 살리고 상태만 새 차례로
            o = old[0]
            for k_ in ("from", "fresh", "branch_gone", "teardown_done"):
                o.pop(k_, None)
            o.update({k: v for k, v in s.items() if k not in ("name",)})
            s = o
        else:
            rec["sites"].append(s)
        save(rec, data)
    with oops.quiet():
        _stacked(s, rec)
    return dict(s, new=True, dirty=dirty)


def stack(jid, befores, data=None):
    """super-end-1225 이 일이 여는 자리에 앞선 일들의 고친 것(원본에 넣기를 기다리는 것)을 먼저 담게 적어 둔다."""
    with _flock():
        rec = load(jid, data)
        rec["after"] = [int(x) for x in befores]
        save(rec, data)


def _stacked(s, rec):
    """앞선 일이 아직 원본에 안 넣은 가지를 새 자리에 합친다. 겹치면 그 가지는 두고 간다(넣을 때 푼다)."""
    for b in rec.get("after") or []:
        br = next((x["branch"] for x in load(b)["sites"] if x["origin"] == s["origin"] and x.get("state") == "held" and x.get("code") == "last"), None)
        if br and _has_branch(s["origin"], br):
            rc, _, _ = git(s["dir"], *(_ident(s["origin"]) + ["merge", "--no-edit", "-q", br]), timeout=300)
            if rc != 0:
                git(s["dir"], "merge", "--abort")


def prep_line(p):
    """b3-1210 일 AI 에게 보이는 준비 한 줄."""
    if not p:
        return ""
    bits = []
    if p.get("shared"):
        bits.append("함께 쓰는 폴더(원본에 이음): " + ", ".join(p["shared"]))
    if p.get("setup") and p.get("policy") == "run":
        if p.get("rc") == 124:
            bits.append("준비 명령 `%s` 이 시간 안에 끝나지 않아 건너뛰었어요. 필요하면 이 자리에서 한 번 더 돌려 보세요." % p["setup"])
        else:
            bits.append("준비 명령 `%s` 은 plop 이 돌렸어요(끝 코드 %s)." % (p["setup"], p.get("rc")))
    elif p.get("setup") and p.get("policy") != "skip":
        bits.append("이 저장소의 준비 명령(plop.json): `%s`. 빌드·시험 전에 이 자리에서 한 번 돌려요(권한은 평소대로)." % p["setup"])
    return " ".join(bits)


def open_sites(jid, data=None):
    return [s for s in load(jid, data)["sites"] if s.get("state") == "open" and os.path.isdir(s.get("dir") or "")]


# ------------------------------------------------------------ 지시문
def cli(jid):
    return "%s <저장소 안 아무 경로> %d" % (devkit.command(os.path.join(HERE, "worksite.py"), "open"), int(jid))


def guide(jid, data=None):
    """일 AI 에게 붙이는 [각자 자리] 안내."""
    jid = int(jid)
    lines = ["", "", "[각자 자리] git 저장소(앱·서버·사이트 코드)를 고칠 때는 원본 폴더를 직접 고치지 않는다. "
             "먼저 `%s` 를 돌려 이 일만의 자리(그 저장소의 작업 폴더, 가지 plop-%d)를 받고, 고치기·빌드·시험·화면 찍기를 모두 그 자리에서 한다. "
             "같은 명령을 다시 돌리면 같은 자리를 알려 준다. 원본 폴더는 읽기만 한다(원본에 저장 안 한 다른 작업의 바뀜이 있어도 건드리지 않는다)." % (cli(jid), jid),
             "- 자리에서 커밋해도 되고 안 해도 된다(끝나면 plop 이 남은 것을 커밋한다). 원본 가지에 합치기(merge·원본에서 commit)는 하지 않는다: "
             "plop 이 직접 돌려 본 검토를 통과한 뒤 원본에 합치고, 문제가 생기면 한 번에 되돌릴 수 있게 기록한다.",
             "- 운영에 올리기(배포·TestFlight·설치·push)는 예전처럼 '올리기:' 줄로 적는다. 합친 뒤 plop 이 묻고 이어서 시킨다. "
             "결과 글의 경로는 자리 경로로 적는다. git 저장소가 아닌 곳(결과물 자리 등)은 자리 없이 바로 쓴다. "
             "다만 git 아닌 사용자 폴더의 원래 파일을 고칠 때는 고치기 전에 같은 명령을 그 폴더로 한 번 돌린다(plop 이 사본을 떠 둬 되돌릴 수 있게).",
             "- 사용자가 어느 가지·PR·커밋에서 시작하라고 했으면(예: 'develop 가지에서', 'PR 123 이어서', PR 주소) 명령 끝에 `--from <가지|pr:번호|커밋>` 을 붙인다. "
             "부탁에 이슈 주소나 #번호가 있으면 먼저 `gh issue view` 로 읽고 그 이슈를 목표로 삼는다."]   # site2-1211(176·178·179)
    ss = open_sites(jid, data)
    if ss:
        for s_ in ss:
            if prep_line(s_.get("prep")):
                lines.append("- %s: %s" % (s_["name"], prep_line(s_.get("prep"))))   # b3-1210
        lines.append("- 이미 열어 둔 자리: " + "; ".join("%s → %s (원본 %s, %s 에서)" % (s["name"], s["dir"], s["origin"], s.get("base_branch") or "가지 없음") for s in ss))
    return "\n".join(lines)


def verify_note(jid, data=None):
    ss = [s for s in load(jid, data)["sites"] if s.get("state") in ("open", "held") and os.path.isdir(s.get("dir") or "")]
    if not ss:
        return ""
    return ("\n\n[각자 자리] 이 일은 원본이 아닌 아래 자리에서 고쳤다. 원본이 아니라 이 자리를 열어 시험·빌드·화면을 본다(아직 원본에 합치기 전이다): "
            + "; ".join("%s (원본 %s)" % (s["dir"], s["origin"]) for s in ss))


# ------------------------------------------------------------ git 아닌 폴더 사본 (proj2-1211, 198)
def _plain_size(path):
    n = 0
    for dp, dn, fn in os.walk(path):
        dn[:] = [x for x in dn if x not in PLAIN_SKIP and not os.path.islink(os.path.join(dp, x))]
        for f in fn:
            with suppress(OSError):
                n += os.lstat(os.path.join(dp, f)).st_size
            if n > PLAIN_MAX:
                return n
    return n


def plain_snap(path, jid, data=None):
    """git 아닌 폴더를 고치기 전 한 번 tar 로 떠 둔다(일마다 폴더마다 한 번). POST /site/N/undo 가 되돌린다. → 안내 한 마디"""
    p = os.path.realpath(os.path.expanduser(str(path or "")))
    if os.path.isfile(p):
        p = os.path.dirname(p)
    if not os.path.isdir(p) or p in ("/", os.path.realpath(HOME)) or in_root(p) or p.count(os.sep) < 3:
        return ""   # /Users/me 바로 아래 같은 큰 폴더·작업 자리는 뜨지 않음
    for x in (HERE, data_dir(), root(), data or "", os.environ.get("PLOP_DATA", "")):
        x = os.path.realpath(x) if x else ""
        if x and os.path.commonpath([p, x]) in (p, x):   # plop 자신·자료·자리를 품거나 그 안이면 안 뜸
            return ""
    for dp, dn, fn in os.walk(p):   # 안에 git 저장소가 있으면 저장소의 부모 폴더라 뜨지 않음(저장소는 자리로)
        if ".git" in dn or ".git" in fn:
            return ""
        if dp.count(os.sep) - p.count(os.sep) >= 2:
            dn[:] = []
        dn[:] = [x for x in dn if x not in PLAIN_SKIP]
    with _flock():
        rec = load(jid, data)
        for x in rec.get("plain") or []:
            if x.get("path") == p:
                return " · 고치기 전 사본을 이미 떠 뒀어요(되돌리기 됨)."
        if _plain_size(p) > PLAIN_MAX:
            return " · 폴더가 커서 고치기 전 사본은 뜨지 않았어요."
        d = os.path.join(data or data_dir(), "plain")
        os.makedirs(d, exist_ok=True)
        tgz = os.path.join(d, "%d-%d.tgz" % (jid, len(rec.get("plain") or []) + 1))
        cmd = ["tar", "czf", tgz] + sum((["--exclude", x] for x in PLAIN_SKIP), []) + ["-C", os.path.dirname(p), os.path.basename(p)]
        r = subprocess.run(cmd, capture_output=True, timeout=300, stdin=subprocess.DEVNULL)
        if r.returncode != 0:
            return ""
        rec.setdefault("plain", []).append({"path": p, "tgz": tgz, "at": time.time(), "state": "kept"})
        save(rec, data)
    return " · 고치기 전 사본을 떠 뒀어요(되돌리기 됨)."


def _plain_undo(rec, jid, trash=None):
    done, failed = [], []
    for x in reversed([x for x in rec.get("plain") or [] if x.get("state") == "kept"]):
        p, tgz = x["path"], x["tgz"]
        if not os.path.isfile(tgz):
            failed.append("%s: 사본이 없어 못 되돌렸어요" % os.path.basename(p))
            continue
        keep = os.path.join(trash or _trash(), "plop-되돌림-%d" % jid, os.path.basename(p) + "-되돌리기전")
        try:
            if os.path.isdir(p):
                os.makedirs(os.path.dirname(keep), exist_ok=True)
                # 사본에 뺐던 큰 폴더(node_modules 등)는 그 자리에 두고 나머지만 옮긴다
                os.makedirs(keep, exist_ok=True)
                for n in os.listdir(p):
                    if n in PLAIN_SKIP:
                        continue
                    shutil.move(os.path.join(p, n), os.path.join(keep, n))
            r = subprocess.run(["tar", "xzf", tgz, "-C", os.path.dirname(p)], capture_output=True, timeout=300, stdin=subprocess.DEVNULL)
            if r.returncode != 0:
                raise OSError((r.stderr or b"").decode("utf-8", "replace")[:120])
            x["state"], x["undone_at"] = "undone", time.time()
            done.append("%s: 고치기 전 사본으로 되돌렸어요(그 뒤 모습은 정리대기에)" % os.path.basename(p))
        except Exception as e:
            failed.append("%s: 되돌리다 멈췄어요(%s)" % (os.path.basename(p), str(e)[:80]))
    return done, failed


# ------------------------------------------------------------ 끝내기: 커밋 → (검토 통과면) 합치기
def _commit_site(s, jid, title):
    """자리에 남은 것을 이 일의 가지에 담는다. → 담지 못한 까닭(다 담았으면 "")"""
    d, br = s["dir"], s.get("branch")
    if not os.path.isdir(d):
        return ""
    torn = _names(d, "diff", "--name-only", "--diff-filter=U")
    if torn:
        return "겹침을 풀다 만 파일이 있어요(%s)" % ", ".join(torn[:4])
    mid = _mid(d)
    if mid.startswith(("rebase", "seq")):
        return "하던 git 작업(rebase)이 끝나지 않았어요"
    if br and not mid and _out(d, "symbolic-ref", "--short", "-q", "HEAD") != br:   # AI 가 제 가지를 따로 팠거나 옛 커밋을 보다 만 자리
        ahead = git(d, "merge-base", "--is-ancestor", br, "HEAD")[0] == 0
        if (not ahead and _out(d, "rev-list", "--count", br + "..HEAD") != "0") or git(d, "checkout", "-q", *(["-B"] if ahead else []), br)[0] != 0:
            return "이 일의 가지(%s)가 아닌 곳에서 고쳤어요" % br
    rc, out, err = git(d, "add", "-A", timeout=120)
    if rc != 0:
        return "고친 것을 가지에 담지 못했어요(%s)" % _last(out, err)
    if not mid and git(d, "diff", "--cached", "--quiet")[0] == 0:
        return ""
    first = None
    with oops.quiet():
        first = COMMIT_TITLE(jid, title) if COMMIT_TITLE else None   # proj2-1211(221)
    args = ["commit", "--no-verify", "-q", "-m", first or "plop #%d: %s" % (jid, (title or "").strip()[:72] or "고친 것")]
    body = COMMIT_BODY(jid) if COMMIT_BODY else ""   # gitpr-1211
    if body:
        args += ["-m", body]
    if not _out(d, "config", "user.email"):
        args = ["-c", "user.name=plop", "-c", "user.email=plop@localhost"] + args
    rc, out, err = git(d, *args, timeout=120)
    return "" if rc == 0 else "고친 것을 가지에 담지 못했어요(%s)" % _last(out, err)


def _unfit(s):
    """가지에 담겼어도 그대로 합치면 안 되는 것. → (까닭 이름, 파일들) 또는 ("", [])"""
    o, br = s["origin"], s["branch"]
    span = "%s...%s" % (s.get("base_branch") or s.get("base") or "HEAD", br)
    said = _names(o, "diff", "--name-only", "-G^(<<<<<<<|>>>>>>>) ", span)   # 겹침 표시가 들고 난 파일
    torn = said and [x.split(":", 1)[-1] for x in _names(o, "grep", "-lI", "--all-match", "-e", "^<<<<<<< ", "-e", "^>>>>>>> ", br, "--", *said[:200])]
    if torn:
        return "torn", torn
    mods = _out(o, "show", br + ":.gitmodules") or ""
    inner = [x.split("\t")[-1] for x in _names(o, "diff", "--raw", "--diff-filter=A", span) if " 160000 " in x]
    inner = [x for x in inner if not re.search(r"(?m)^\s*path\s*=\s*%s\s*$" % re.escape(x), mods)]
    return ("inner", inner) if inner else ("", [])


def _keep_work(s, jid):
    """지우기 전에 저장 안 한 고친 것을 plop-N 가지에 커밋해 둔다: 화면은 '가지에 남는다'고 하는데 --force 로 사라지던 것(12-17 점검 중간)."""
    if s.get("kind", "git") != "git":
        return
    with oops.quiet():
        _commit_site(s, int(jid), "치우기 전에 남긴 것")


def _aside(d):
    """지우는 대신 정리대기로 옮긴다."""
    dst = os.path.join(_trash(), "plop-자리-%s" % os.path.basename(os.path.dirname(d)), "%s-%d" % (os.path.basename(d), time.time()))
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.move(d, dst)


def _remove_worktree(s):
    """자리를 치운다. 가지에 담지 못한 것이 남았거나 git 이 읽지 못하는 자리면 지우지 않고 정리대기로 옮긴다."""
    d = s.get("dir") or ""
    if os.path.isdir(d):
        left = _out(d, "status", "--porcelain") != ""
        with oops.quiet():
            _teardown(s)   # site2-1211(184)
        if left:
            _aside(d)
        else:
            git(s["origin"], "worktree", "remove", "--force", d, timeout=120)
            if os.path.isdir(d):
                shutil.rmtree(d, ignore_errors=True)
    git(s["origin"], "worktree", "prune")
    with suppress(OSError):
        os.rmdir(os.path.dirname(d))


def _ident(origin):
    return [] if _out(origin, "config", "user.email") else ["-c", "user.name=plop", "-c", "user.email=plop@localhost"]


# 원본에 못 합친 까닭. 이름은 단추를 고르는 데(landed.py), 글은 기록에 쓴다
HELD = {
    "review": "직접 돌려 본 검토에서 안 된 것이 남았어요",
    "dirty": "원본 폴더에 저장 안 한 다른 바뀜이 같은 곳에 있어서 합치지 않았어요",
    "busy": "원본 폴더에서 하던 합치기가 끝나지 않아서 합치지 않았어요",
    "start": "%s 에서 시작한 자리라 합칠 가지가 없어요. 가지 %s 에 남겨 뒀어요",
    "loose": "원본 폴더가 가지 없이 떠 있어서(detached) 합치지 않았어요",
    "nobase": "합칠 가지 %s 가 없어졌어요",
    "gone": "원본 폴더가 없어졌어요(%s)",
    "lost": "가지 %s 를 찾지 못해서 합치지 않았어요",
    "torn": "겹침 표시(<<<<<<<)가 남은 파일이 있어요",
    "inner": "안에 따로 만든 git 저장소가 있어서 그 속은 담기지 않아요",
    "other": "합치지 못했어요(%s)",
    "last": "마지막 확인을 기다려요",
}
CLASH = "다른 작업이 같은 곳을 먼저 바꿨어요"
UNFIT = ("torn", "inner")   # 가지에 담겼어도 그대로 합치면 안 되는 것. 사람이 알고도 넣으라고 하면 넣는다
FILE_MODES = {"000000", "100644", "100755"}


def _hold(s, code, *words, files=()):
    s["code"] = code
    return "held", HELD[code] % words if words else HELD[code], list(files)


def _folder_of(origin, branch):
    """가지를 펼쳐 둔 폴더(원본이나 다른 worktree). 어디에도 없으면 None."""
    d = None
    for line in (_out(origin, "worktree", "list", "--porcelain") or "").splitlines():
        if line.startswith("worktree "):
            d = line[9:]
        elif line == "branch refs/heads/%s" % branch:
            return d
    return None


def _has_branch(origin, name):
    return bool(name) and git(origin, "rev-parse", "--verify", "--quiet", "refs/heads/" + name)[0] == 0


def _joined(o, ours, theirs, base=None):
    """폴더를 건드리지 않고 두 끝을 합쳐 본다. → (합친 나무 또는 None, 겹친 파일들)"""
    rc, out, _ = git(o, "merge-tree", "--write-tree", "--name-only", "--no-messages", *(["--merge-base=" + base] if base else []), ours, theirs, timeout=120)
    lines = [x.strip() for x in out.splitlines() if x.strip()]
    return (lines[0], []) if rc == 0 and lines else (None, lines[1:] if rc == 1 else [])


def _inside(o, tip, br):
    """가지 br 의 고친 것이 tip 에 이미 있는가(커밋째 들어갔거나, 다른 길로 같은 내용이 들어갔거나)."""
    n = _out(o, "rev-list", "--count", "%s..%s" % (tip, br))
    if n in (None, "0"):
        return n == "0"
    tree = _joined(o, tip, br)[0]
    return bool(tree) and tree == _out(o, "rev-parse", tip + "^{tree}")


def _commit(o, tree, parents, msg):
    return _out(o, *(_ident(o) + ["commit-tree", tree] + [x for p in parents for x in ("-p", p)] + ["-m", msg]))


def _merge_msg(jid, title):
    return "plop #%d 합치기: %s" % (jid, (title or "").strip()[:72])


def _bytes(path):
    try:
        with open(path, "rb") as f:
            return f.read()
    except OSError:
        return None


def _zlist(o, *args):
    return [x for x in (git(o, *args)[1]).split("\0") if x]


def _blob(o, rev, path):
    """커밋 속 파일을 작업 폴더에 놓일 모습 그대로(줄 끝·필터 적용)."""
    p = subprocess.run(["git", "-C", o, *OURS, "cat-file", "--filters", "%s:%s" % (rev, path)], capture_output=True, timeout=60)
    return p.stdout if p.returncode == 0 else None


def _snapshot(here, paths):
    """폴더에 저장 안 한 파일들의 지금 모습을 담은 커밋을 만든다(어느 가지에도 안 얹고, 폴더와 색인은 그대로). 못 만들면 None."""
    tmp = os.path.join(_out(here, "rev-parse", "--absolute-git-dir") or "/x", "plop-snap-%d" % threading.get_ident())

    def run(*args, **kw):
        p = subprocess.run(["git", "-C", here, *OURS, *args], capture_output=True, timeout=60, env=dict(os.environ, GIT_INDEX_FILE=tmp), **kw)
        return p.stdout.decode("utf-8", "replace").strip() if p.returncode == 0 else None
    try:
        run("read-tree", "HEAD")
        for path in paths:
            data = _bytes(os.path.join(here, path))
            sha = None if data is None else run("hash-object", "-w", "--stdin", "--path=" + path, input=data)
            mode = "100755" if os.access(os.path.join(here, path), os.X_OK) else "100644"
            if run(*(["update-index", "--add", "--cacheinfo", "%s,%s,%s" % (mode, sha, path)] if sha else ["update-index", "--force-remove", "--", path])) is None:
                return None
        tree = run("write-tree")
        return _commit(here, tree, (_out(here, "rev-parse", "HEAD"),), "원본에 저장하지 않은 바뀜") if tree else None
    finally:
        with suppress(OSError):
            os.remove(tmp)


def tree(d, want=None):
    """자리의 지금 모습을 나무 하나로 담는다. want(나무나 커밋)를 주면 파일들을 그 모습으로 되돌린다. 가지·색인·커밋 기록은 그대로다. → 나무 이름, 못 하면 ""."""
    own = _out(d, "rev-parse", "--absolute-git-dir") or "/x"
    tmp = os.path.join(own, "plop-tree-%d" % threading.get_ident())

    def run(*args):
        p = subprocess.run(["git", "-C", d, *OURS, *args], capture_output=True, text=True, timeout=300, env=dict(os.environ, LC_ALL="C", GIT_INDEX_FILE=tmp))
        return p.stdout.strip() if p.returncode == 0 else None
    try:
        with suppress(OSError):
            shutil.copy2(os.path.join(own, "index"), tmp)   # 이미 아는 파일을 다시 읽지 않게
        if run("add", "-A") is None or want and run("read-tree", "-u", "--reset", want) is None:
            return ""
        return run("write-tree") or ""
    except subprocess.TimeoutExpired:
        return ""
    finally:
        with suppress(OSError):
            os.remove(tmp)


def _advance(here, old, new, took=None):
    """펼쳐 둔 가지를 커밋 old 에서 new 로 옮긴다. 저장 안 한 바뀜은 새 판 위에 세 갈래로 얹어 저장 안 한 채로 둔다.
    얹을 수 없는 파일이 하나라도 있으면 아무것도 바꾸지 않는다. took: new 가 이미 품은 저장 안 한 모습(_snapshot 커밋). → (됐나, 얹을 수 없는 파일들)"""
    if took and git(here, "merge-base", "--is-ancestor", took, new)[0] != 0:
        took = None
    git(here, "update-index", "-q", "--refresh")
    dirty = set(_zlist(here, "diff-files", "-z", "--name-only")) | set(_zlist(here, "diff", "--cached", "-z", "--name-only"))
    raw, plan, stuck = _zlist(here, "diff-tree", "-r", "-z", "--raw", "--no-renames", old, new), [], []
    for head, path in zip(raw[::2], raw[1::2]):
        was_mode, mode, _, sha = head.lstrip(":").split()[:4]
        full = os.path.join(here, path)
        if path not in dirty and not (was_mode == "000000" and os.path.lexists(full)):
            continue
        cur, was, now = _bytes(full), _blob(here, took or old, path), _blob(here, new, path)
        if {was_mode, mode} - FILE_MODES or os.path.islink(full):
            put = None if cur is None else False
        elif cur == was or cur == now:
            put = now
        else:
            put = False if None in (cur, was, now) else _merge3(cur, was, now)
            put = False if put is None else put
        if put is False:
            stuck.append(path)
        plan.append((path, mode, sha, cur, put))
    if stuck:
        return False, stuck
    index = _out(here, "rev-parse", "--path-format=absolute", "--git-path", "index")
    keep = index + ".plop"
    shutil.copy2(index, keep)
    try:
        rows = "".join("%s %s\t%s\0" % ("0" if mode == "000000" else mode, sha, path) for path, mode, sha, _, _ in plan)
        ok = not rows or subprocess.run(["git", "-C", here, *OURS, "update-index", "-z", "--index-info"], input=rows.encode("utf-8", "surrogateescape"),
                                        capture_output=True, timeout=60).returncode == 0
        moved = ok and git(here, "read-tree", "-m", "-u", old, new, timeout=300)[0] == 0
        if not moved or git(here, "update-ref", "-m", "plop", "HEAD", new, old)[0] != 0:
            if moved:   # 그사이 누가 커밋했다: 파일을 제자리로
                git(here, "read-tree", "-m", "-u", new, old, timeout=300)
            os.replace(keep, index)
            return False, []
    finally:
        with suppress(OSError):
            os.remove(keep)
    for path, mode, _, cur, put in plan:
        full = os.path.join(here, path)
        if _bytes(full) != cur:   # 눈 깜짝할 사이에 또 고쳤다: 지금 모습 위에 다시 얹고, 안 되면 그대로 둔다
            cur = _bytes(full)
            put = _merge3(cur, _blob(here, old, path), put) if cur is not None and put is not None else cur
        if put is None and mode == "000000":
            with suppress(OSError):
                os.remove(full)
        elif put is not None and put != cur:
            tmp = full + ".plop-tmp"
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(tmp, "wb") as f:
                f.write(put)
            if os.path.exists(full):
                shutil.copymode(full, tmp)
            elif mode == "100755":
                os.chmod(tmp, 0o755)
            os.replace(tmp, full)
    git(here, "update-index", "-q", "--refresh")
    return True, []


def _round(s, before, merge, files, branch, **more):
    s.setdefault("rounds", []).append(dict({"at": time.time(), "before": before, "merge": merge, "files": files[:200], "branch": branch}, **more))
    return "merged", "", files


def _adopt(s, cur, force):
    """합칠 가지가 정해지지 않은 자리의 가지: 사람이 넣으라고 했거나, 열 때 가지 없이 떠 있던 폴더가 이제 그 커밋을 담은 가지에 있으면 그 가지."""
    o = s["origin"]
    if cur and (force or not s.get("from") and git(o, "merge-base", "--is-ancestor", s.get("base") or "HEAD", "HEAD")[0] == 0):
        return cur
    return next((x for x in ("main", "master") if _has_branch(o, x)), None) if force else None


def merge_one(s, jid, title, data_dir_=None, force=False):
    """자리 하나를 원본 가지에 합친다. force: 사람이 넣으라고 했다(가지가 정해지지 않은 자리도 지금 가지에 넣는다).
    → ("merged"|"empty"|"conflict"|"held", 말, 바뀐 파일). 못 합친 까닭의 이름은 s["code"]"""
    origin, br = s["origin"], s["branch"]
    s.pop("code", None)
    if not os.path.isdir(origin):
        return _hold(s, "gone", origin)
    if not _has_branch(origin, br):
        return _hold(s, "lost", br)
    cur, base = _out(origin, "symbolic-ref", "--quiet", "--short", "HEAD"), s.get("base_branch")
    if not base or cur != base and not _has_branch(origin, base):
        if _inside(origin, "HEAD", br):
            return "empty", "", []
        to = _adopt(s, cur, force)
        if not to:
            return _hold(s, "nobase", base) if base else _hold(s, "start", s["from"], br) if s.get("from") else _hold(s, "loose")
        s["base_branch"] = base = to
    here = origin if cur == base else _folder_of(origin, base)
    if not here:
        return _merge_off(s, jid, title, data_dir_)
    before = _out(here, "rev-parse", "HEAD")
    if _inside(here, before, br):
        return "empty", "", []
    if _mid(here):
        return _hold(s, "busy")
    files = _names(here, "diff", "--name-only", "%s...%s" % (before, br))
    with oops.quiet():
        import guard
        guard.backup(here, jid, "합치기 전", data_dir=data_dir_)
    rc, out, err = git(here, *(_ident(here) + ["merge", "--no-ff", "--no-edit", "-m", _merge_msg(jid, title), br]), timeout=300)
    if rc == 0:
        return _round(s, before, _out(here, "rev-parse", "HEAD"), files, base)
    if os.path.exists(os.path.join(_out(here, "rev-parse", "--absolute-git-dir") or "/x", "MERGE_HEAD")):
        git(here, "merge", "--abort")
    msg = err + out
    tree, clash = _joined(here, before, br)
    s["stuck"] = clash[:20]
    if re.search(r"local changes|untracked working tree files would be overwritten", msg):   # 저장 안 한 바뀜이 있다: 폴더 밖에서 합치고, 그 바뀜은 살려 둔다
        new = _commit(here, tree, (before, br), _merge_msg(jid, title)) if tree else None
        ok, stuck = _advance(here, before, new, s.get("took")) if new else (False, [])
        if ok:
            return _round(s, before, new, files, base)
        if not clash:
            s["stuck"] = stuck[:20]
            return _hold(s, "dirty", files=files)
        msg = "CONFLICT"
    if re.search(r"CONFLICT|Automatic merge failed", msg):
        return "conflict", CLASH, files
    return _hold(s, "other", _last(msg), files=files)


def _merge_off(s, jid, title, data_dir_=None):
    """site2-1211(176): 어느 폴더에도 펼쳐 두지 않은 가지에 합친다. 폴더는 건드리지 않고 두 부모 합치기 커밋을 만들어 가지 끝만 옮긴다."""
    o, br, base = s["origin"], s["branch"], s["base_branch"]
    before = _out(o, "rev-parse", "refs/heads/" + base)
    if _inside(o, before, br):
        return "empty", "", []
    files = _names(o, "diff", "--name-only", "%s...%s" % (before, br))
    tree, clash = _joined(o, before, br)
    if clash:
        s["stuck"] = clash[:20]
        return "conflict", "다른 작업이 %s 의 같은 곳을 먼저 바꿨어요" % base, files
    new = _commit(o, tree, (before, br), _merge_msg(jid, title)) if tree else None
    if not new or git(o, "update-ref", "refs/heads/" + base, new, before)[0] != 0:
        return _hold(s, "other", "가지 %s" % base, files=files)
    return _round(s, before, new, files, base, off=True)


@oops.give(None)
def verify_state(jid, since, data=None):
    """이번 차례(since 뒤)의 직접 돌려 본 검토 판정: True / False / None(안 했거나 모름)."""
    with open(os.path.join(data or data_dir(), "verify", "%d.json" % int(jid)), encoding="utf-8") as f:
        last = (json.load(f) or {}).get("last") or {}
    if float(last.get("at") or 0) < since - 5 or last.get("skipped"):
        return None
    return last.get("ok")


def _rescue(s, jid, text, path):
    """결과라고 적은 파일이 git 이 무시하는 자리에 있으면(빌드 폴더 등) 원본으로 가지 않으니, 치우기 전에 결과물 폴더로 옮긴다. → [(있던 길, 옮긴 길)]"""
    import config
    import files
    d, moved = s["dir"], []
    hidden = lambda p: git(d, "--no-literal-pathspecs", "check-ignore", "-q", "--", p)[0] == 0
    want = {path} if path else set()
    for line in (text or "").splitlines():
        for m in re.finditer(re.escape(d + os.sep), line):
            i = m.start()
            want.add(next((line[i:e] for e in range(len(line), m.end(), -1) if os.path.isfile(line[i:e])), None))
    for p in sorted(x for x in want if x and x.startswith(d + os.sep) and os.path.exists(x)):
        up = os.path.dirname(p)
        src = up if p.endswith((".html", ".htm")) and hidden(up) else p   # 화면은 딸린 그림·글꼴까지
        if os.path.exists(src) and hidden(src):
            dst = files._free(os.path.join(config.work_dir(), config.drafts(), "플롭-%d" % jid, os.path.basename(src)))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.move(src, dst)
            moved.append((src, dst))
    return moved


def at_home(text, moved):
    """결과 글에 적힌 자리의 길을 새 길로. 자리는 합친 뒤 치워진다."""
    import config
    for a, b in moved:
        for x in (re.escape(a), re.escape(a.replace(HOME, "~", 1)), r"(?<![\w/~.-])(?:\./)?" + re.escape(os.path.relpath(a, config.work_dir()))):
            text = re.sub(x + r"(?![\w-])", lambda m: b, text)
    return text


def path_home(path, moved):
    """작업 폴더에서 잰 결과 경로를 새 길로. 옮긴 뒤 없는 파일이면 None."""
    import config
    top = config.work_dir()
    now = path and at_home(os.path.normpath(os.path.join(top, path)), moved)
    return None if not now or not os.path.exists(now) else os.path.relpath(now, top) if now.startswith(top + os.sep) else now


def _clear(s, jid, text, path):
    """합친 자리를 치운다. → 결과에 적힌 길을 고쳐 적을 [(있던 길, 새 길)]"""
    moved = []
    with oops.quiet():
        moved += _rescue(s, jid, text, path)
    _remove_worktree(s)
    return moved + [(s["dir"], s["origin"])]


def rehome(store, jid, moved):
    """끝난 일을 나중에 합쳤을 때: 이미 적어 둔 결과에서 자리의 길을 새 길로 고쳐 적는다."""
    j = moved and store.job(int(jid))
    if not j:
        return
    text, said, path = at_home(j.get("result_text") or "", moved), at_home(j.get("summary") or "", moved), path_home(j.get("path"), moved)
    store.x("UPDATE jobs SET result_text=?, summary=?, path=? WHERE id=?", (text or None, said or None, path, int(jid)))
    store.x("UPDATE done SET summary=?, path=? WHERE job_id=?", (said or None, path, int(jid)))
    if j.get("parent"):   # 나눠 시킨 일의 결과는 큰 일에도 그대로 적혀 있다
        rehome(store, j["parent"], moved)


def finish_now(store, jid, j, only=None):
    """끝난 일의 자리를 사람이 눌러서 원본에 합친다. only: 이 이름들만. → finish 와 같은 꼴"""
    import config
    path = j.get("path") and os.path.normpath(os.path.join(config.work_dir(), j["path"]))
    out = finish(jid, j.get("title") or "", time.time(), force=True, text=j.get("result_text") or "", path=path, only=only)
    rehome(store, jid, out["moved"])
    return out


def finish(jid, title, since, data=None, force=False, text="", path=None, only=None):
    """이 일의 열린 자리마다: 커밋 → 검토 '안 됨'이면 자리에 둠 → 아니면 원본에 합침.
    → {"merged": [(이름, 파일 수)], "held": [(이름, 까닭)], "conflict": [(이름, 파일들, 자리)], "empty": [이름], "moved": [(있던 길, 새 길)]}"""
    jid = int(jid)
    out = {"merged": [], "held": [], "conflict": [], "empty": [], "moved": []}
    with _flock():
        rec = load(jid, data)
        todo = [s for s in rec["sites"] if s.get("state") in (("open", "held") if force else ("open",)) and (only is None or s["name"] in only)]
        if not todo:
            return out
        vok = None if force else verify_state(jid, since, data)
        hw, hcode = None, "race"
        if not force and HOLD is not None:
            try:
                hw = HOLD(jid)
                if isinstance(hw, tuple):   # super-end-1225 (까닭, 이름): 마지막 확인을 기다리는 일
                    hw, hcode = hw
            except Exception:
                hw = None
        for s in todo:
            was_held = s.get("state") == "held"
            why, code, files = _commit_site(s, jid, title or s.get("title")), "unkept", []
            if not why and not (force and s.get("code") in UNFIT):   # 까닭을 보고도 넣으라고 한 것은 다시 막지 않는다
                code, files = _unfit(s)
                why = HELD.get(code, "")
            if why:   # 담지 못했으면 치우지도 합치지도 않는다
                s.update(why=why, code=code, stuck=files[:20])
                out["conflict"].append((s["name"], files, s["dir"]))
                continue
            if hw and not (hcode == "last" and _inside(s["origin"], s.get("base_branch") or "HEAD", s["branch"])):   # auto3-1211(366) 경주처럼 고른 뒤에 합칠 일
                s.update(state="held", why=hw, code=hcode, held_at=time.time())
                out["held"].append((s["name"], hw))
                continue
            if vok is False and not _inside(s["origin"], "HEAD", s["branch"]):
                s.update(state="held", why=HELD["review"], code="review", held_at=time.time())
                out["held"].append((s["name"], s["why"]))
                continue
            st, why, files = merge_one(s, jid, title or s.get("title"), data, force)
            if st == "merged":
                s.update(state="merged", merged_at=time.time(), why=None)
                for k in ("stuck", "took"):
                    s.pop(k, None)
                out["moved"] += _clear(s, jid, text, path)
                out["merged"].append((s["name"], len(files)))
            elif st == "empty":   # 못 들어가 있던 것이 비었으면 그사이 다른 길로 들어간 것이다
                s.update(state="merged" if s.get("rounds") or was_held else "empty", why=None)
                out["moved"] += _clear(s, jid, text, path)
                out["empty"].append(s["name"])
            elif st == "conflict":
                s.update(why=why, code="clash")
                out["conflict"].append((s["name"], files, s["dir"]))
            else:
                s.update(state="held", why=why, held_at=s.get("held_at") if was_held else time.time())
                out["held"].append((s["name"], why))
        save(rec, data)
    return out


# ------------------------------------------------------------ plop 자기 코드(fixws) 기록
def _snap_dir(jid, n, data=None):
    return os.path.join(data or data_dir(), "site", "%d" % int(jid), "plop-%d" % n)


def plop_before(here, jid):
    """fixws.merge 직전: 이 일이 바꿀 파일의 지금 원본 모습을 읽어 둔다. → {상대 경로: bytes 또는 None}"""
    try:
        import fixws
        changed, _ = fixws.changes(here, jid)
    except Exception:
        return {}
    got = {}
    for rel in changed:
        try:
            with open(os.path.join(here, rel), "rb") as f:
                got[rel] = f.read()
        except OSError:
            got[rel] = None
    return got


def plop_after(here, jid, before, res, data=None):
    """fixws.merge 가 원본에 넣은 파일의 전·후를 적어 둔다(되돌리기용)."""
    files = [r for r in (res or {}).get("files") or [] if r in before]
    if not files:
        return
    with _flock():
        rec = load(jid, data)
        n = len(rec.setdefault("hub", []))
        d = _snap_dir(jid, n, data)
        items = []
        for rel in files:
            try:
                with open(os.path.join(here, rel), "rb") as f:
                    new = f.read()
            except OSError:
                continue
            old = before.get(rel)
            for tag, data_ in (("old", old), ("new", new)):
                if data_ is None:
                    continue
                p = os.path.join(d, tag, rel)
                os.makedirs(os.path.dirname(p), exist_ok=True)
                with open(p, "wb") as f:
                    f.write(data_)
            items.append({"rel": rel, "created": old is None})
        rec["hub"].append({"at": time.time(), "dir": d, "here": os.path.realpath(here), "files": items, "state": "merged"})
        save(rec, data)


def _merge3(cur, base, other):
    import fixws
    return fixws._merge3(cur, base, other)


def plop_waiting(jid, data=None):
    """합칠지 버릴지 아직 정하지 않은 plop 사본인가(fixws.sweep 이 치우지 않게)."""
    return time.time() - float((load(jid, data).get("plop_held") or {}).get("at") or 0) < KEEP_HELD


# ------------------------------------------------------------ 되돌리기
FLIP = {"busy": "원본 폴더에서 하던 합치기가 끝나지 않아서", "clash": "뒤에 다른 작업이 같은 곳을 또 바꿔서",
        "dirty": "원본 폴더에 저장 안 한 바뀜이 같은 곳에 있어서", "nobase": "합쳤던 가지가 없어져서", "other": "git 이 거절해서"}


def _flip(s, branch, commit):
    """commit 이 바꾼 것만 되돌리는 커밋을 가지 끝에 더한다(되돌린 커밋을 주면 다시 넣기가 된다). → (새 커밋 또는 None, 못 한 까닭 이름)"""
    o = s["origin"]
    here = _folder_of(o, branch)
    if here and _mid(here):
        return None, "busy"
    if here:
        two = len((_out(here, "rev-list", "--parents", "-n", "1", commit) or "").split()) > 2
        rc, out, err = git(here, *(_ident(here) + ["revert"] + (["-m", "1"] if two else []) + ["--no-edit", commit]), timeout=300)
        if rc == 0:
            return _out(here, "rev-parse", "HEAD"), ""
        git(here, "revert", "--abort")
    tip = _out(o, "rev-parse", "--verify", "--quiet", "refs/heads/" + str(branch))
    if not tip:
        return None, "nobase"
    # 저장 안 한 바뀜이 있거나 펼쳐 두지 않은 가지: 폴더 밖에서 되돌린 판을 만들어 얹는다
    tree, clash = _joined(o, tip, commit + "^1", base=commit)
    if not tree:
        return None, "clash" if clash else "other"
    new = _commit(o, tree, (tip,), "되돌리기: " + (_out(o, "log", "-1", "--format=%s", commit) or commit[:8]))
    if not new:
        return None, "other"
    if here:
        return (new, "") if _advance(here, tip, new)[0] else (None, "dirty")
    return (new, "") if git(o, "update-ref", "refs/heads/" + branch, new, tip)[0] == 0 else (None, "other")


def _take_out(s, r):
    """합친 차례 하나를 되돌린다. → (되돌린 커밋·"gone"·None, 못 한 까닭)"""
    o, branch = s["origin"], r.get("branch") or ""
    ref = "refs/heads/" + branch
    if r.get("off") and not r.get("again") and not _folder_of(o, branch) and _out(o, "rev-parse", ref) == r["merge"]:   # 그 뒤 아무것도 안 얹혔으면 가지 끝만 제자리로
        return (r["before"], "") if git(o, "update-ref", ref, r["before"], r["merge"])[0] == 0 else (None, FLIP["other"])
    if _has_branch(o, branch) and git(o, "merge-base", "--is-ancestor", r.get("again") or r["merge"], ref)[0] != 0:
        return "gone", ""
    back, code = _flip(s, branch, r.get("again") or r["merge"])
    return back, FLIP.get(code, "")


def redo(jid, data=None):
    """되돌린 것을 원본에 다시 넣는다. → undo 와 같은 꼴"""
    jid, res = int(jid), {"ok": True, "done": [], "failed": [], "py": False}
    with _flock():
        rec = load(jid, data)
        for s in rec["sites"]:
            if s.get("state") != "undone":
                continue
            for r in [r for r in s.get("rounds") or [] if r.get("reverted") not in (None, "gone")]:
                o, ref = s["origin"], "refs/heads/" + str(r.get("branch"))
                if r["reverted"] == r["before"]:   # 가지 끝만 옮겨 되돌렸던 것
                    ok = _out(o, "rev-parse", ref) == r["before"] and not _folder_of(o, r["branch"]) and git(o, "update-ref", ref, r["merge"], r["before"])[0] == 0
                    new, code = (r["merge"] if ok else None), "clash"
                else:
                    new, code = _flip(s, r.get("branch"), r["reverted"])
                    if new:
                        r["again"] = new
                if not new:
                    res["failed"].append("%s: %s 다시 못 넣었어요" % (s["name"], FLIP.get(code, "")))
                    res["ok"] = False
                    break
                for k in ("reverted", "reverted_at"):
                    r.pop(k, None)
                res["done"].append("%s: 되돌린 것을 다시 넣었어요(파일 %d개)" % (s["name"], len(r.get("files") or [])))
            if any(not r.get("reverted") for r in s.get("rounds") or []):
                s["state"] = "merged"
        for h in [h for h in rec.get("hub") or [] if h.get("state") == "undone"]:
            bad = _plop_swap(h, "old", "new", res)
            if bad:
                res["failed"].append("plop: %s 를 그 뒤 다른 일이 또 바꿔서 다시 못 넣었어요" % ", ".join(bad[:4]))
                res["ok"] = False
                break
            h["state"] = "merged"
            res["done"].append("plop: 되돌린 파일 %d개를 다시 넣었어요" % len(h["files"]))
        save(rec, data)
    if not res["done"] and not res["failed"]:
        res["ok"] = False
        res["failed"].append("다시 넣을 것이 없어요")
    return res


def _plop_swap(h, now, to, res, trash=None):
    """plop 코드에 넣은 파일들을 now(old·new) 모습에서 to 모습으로 돌린다. 그 뒤에 바뀐 줄은 살린다. → 못 돌린 파일들(있으면 아무것도 안 바꿈)"""
    def snap(tag, it):
        return None if tag == "old" and it.get("created") else _bytes(os.path.join(h["dir"], tag, it["rel"]))
    plan, bad = [], []
    for it in h["files"]:
        live = os.path.join(h["here"], it["rel"])
        cur, was, put = _bytes(live), snap(now, it), snap(to, it)
        if cur != was:
            put = None if None in (cur, was, put) else _merge3(cur, was, put)   # 새로 만든 파일을 그 뒤에 또 바꿨으면 되돌리지 못한다
            if put is None:
                bad.append(it["rel"])
        plan.append((it["rel"], live, put))
    if bad:
        return bad
    for rel, live, data_ in plan:
        if data_ is None:   # 이 일이 새로 만든 파일: 지우지 않고 정리대기로
            dst = os.path.join(trash or _trash(), "plop-되돌림-%s" % os.path.basename(os.path.dirname(h["dir"])), rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.move(live, dst)
        else:
            os.makedirs(os.path.dirname(live), exist_ok=True)
            tmp = live + ".site-tmp"
            with open(tmp, "wb") as f:
                f.write(data_)
            with suppress(OSError):
                shutil.copymode(live, tmp)
            os.replace(tmp, live)
        if rel.endswith(".py") and not rel.startswith("tests" + os.sep):
            res["py"] = True
    return []


def undo(jid, data=None, trash=None):
    """이 일이 원본에 넣은 것을 모두(나중 것부터) 되돌린다. 한 곳이라도 안 되면 그 곳은 그대로 두고 까닭을 알린다.
    → {"ok", "done": [말], "failed": [말], "py": plop 서버 코드를 되돌렸나}"""
    jid = int(jid)
    res = {"ok": True, "done": [], "failed": [], "py": False}
    with _flock():
        rec = load(jid, data)
        for s in rec["sites"]:
            if s.get("state") in ("open", "held"):   # 아직 원본에 안 넣은 자리는 버리기만
                _keep_work(s, jid)
                _remove_worktree(s)
                s["state"] = "dropped"
                res["done"].append("%s: 합치기 전이던 자리를 치웠어요" % s["name"])
            for r in reversed([r for r in s.get("rounds") or [] if not r.get("reverted")]):
                n, at = len(r.get("files") or []), " %s 가지에" % r["branch"] if r.get("off") else ""
                back, why = _take_out(s, r)
                if back:
                    r["reverted"], r["reverted_at"] = back, time.time()
                    if back != "gone":
                        res["done"].append("%s:%s 합친 것을 되돌렸어요(파일 %d개)" % (s["name"], at, n))
                    continue
                res["failed"].append("%s: %s 못 되돌렸어요" % (s["name"], why))
                res["ok"] = False
                break
            if s.get("rounds") and all(r.get("reverted") for r in s["rounds"]):
                s["state"] = "undone"
        for h in reversed([h for h in rec.get("hub") or [] if h.get("state") == "merged"]):
            bad = _plop_swap(h, "new", "old", res, trash)
            if bad:
                res["failed"].append("plop: %s 를 그 뒤 다른 일이 또 바꿔서 못 되돌렸어요" % ", ".join(bad[:4]))
                res["ok"] = False
                break
            h["state"] = "undone"
            h["undone_at"] = time.time()
            res["done"].append("plop: 파일 %d개를 고치기 전으로 되돌렸어요" % len(h["files"]))
        with oops.quiet():   # proj2-1211(198) git 아닌 폴더 사본
            pd, pf = _plain_undo(rec, jid, trash)
            res["done"] += pd
            res["failed"] += pf
            if pf:
                res["ok"] = False
        rec["undone_at"] = time.time() if res["done"] else rec.get("undone_at")
        save(rec, data)
    if not res["done"] and not res["failed"]:
        res["ok"] = False
        res["failed"].append("이 일이 원본에 넣은 것이 없어서 되돌릴 게 없어요")
    return res


def drop(jid, data=None, branch=False):
    with _flock():
        rec = load(jid, data)
        n = 0
        for s in rec["sites"]:
            if s.get("state") in ("open", "held", "left"):
                _keep_work(s, jid)
                _remove_worktree(s)
                s["state"] = "dropped"
                n += 1
            if branch and s.get("state") == "dropped":   # site2-1211(193) 안 합친 가지도 버리기
                _prune_branch(s, force=True)
        save(rec, data)
    return n


def undrop(jid, data=None):
    """버린 자리를 되살린다. 고친 것은 가지에 남아 있다. → 되살린 수"""
    with _flock():
        rec = load(jid, data)
        back = [s for s in rec["sites"] if s.get("state") == "dropped" and not s.get("branch_gone") and _has_branch(s.get("origin") or "/x", s.get("branch"))]
        for s in back:
            s.update(state="held", held_at=time.time())
        if back:
            save(rec, data)
    return len(back)


def status(jid, data=None):
    rec = load(jid, data)
    sites = []
    for s in rec["sites"]:
        sites.append({"name": s["name"], "origin": s["origin"], "dir": s["dir"] if os.path.isdir(s.get("dir") or "") else None,
                      "branch": s["branch"], "base_branch": s.get("base_branch"), "state": s.get("state"), "why": s.get("why"),
                      "rounds": len(s.get("rounds") or []), "reverted": sum(1 for r in s.get("rounds") or [] if r.get("reverted")),
                      "branch_left": not s.get("branch_gone") and s.get("state") in ("held", "left", "dropped"),
                      "from": s.get("from"), "fresh": s.get("fresh")})
    plop = [{"at": h["at"], "files": [x["rel"] for x in h["files"]], "state": h.get("state")} for h in rec.get("hub") or []]
    can_undo = any(r for s in rec["sites"] for r in s.get("rounds") or [] if not r.get("reverted")) or any(h.get("state") == "merged" for h in plop)
    return {"job": int(jid), "sites": sites, "hub": plop, "can_undo": bool(can_undo),
            "held": any(s.get("state") == "held" for s in rec["sites"]) or bool(rec.get("plop_held")),
            "open": any(s.get("state") == "open" for s in rec["sites"])}


def recent(data=None, n=30):
    d = os.path.join(data or data_dir(), "site")
    try:
        names = sorted((x for x in os.listdir(d) if x.endswith(".json")), key=lambda x: -os.path.getmtime(os.path.join(d, x)))
    except OSError:
        return []
    return [status(int(x[:-5]), data) for x in names[:n] if x[:-5].isdigit()]


def sweep(finished, data=None):
    """끝난 일의 자리를 치운다. 합친·빈·버린 자리는 하루 뒤, 자리에 둔 것은 14일 뒤(가지 plop-N 은 남아 다시 열 수 있다)."""
    d = os.path.join(data or data_dir(), "site")
    try:
        names = [x for x in os.listdir(d) if x.endswith(".json") and x[:-5].isdigit()]
    except OSError:
        return 0
    now, n = time.time(), 0
    for x in names:
        jid = int(x[:-5])
        try:
            if not finished(jid):
                continue
        except Exception:
            continue
        with _flock():
            rec = load(jid, data)
            ch = False
            for s in rec["sites"]:
                if not os.path.isdir(s.get("dir") or ""):
                    continue
                st, at = s.get("state"), float(s.get("held_at") or s.get("merged_at") or s.get("opened") or 0)
                if (st == "held" and now - at > KEEP_HELD) or (st == "open" and now - at > KEEP_DONE):
                    _commit_site(s, jid, s.get("title"))   # 치우기 전 남은 것은 가지에 남긴다
                    _remove_worktree(s)
                    s["state"] = "held" if st == "held" else "left"
                    ch, n = True, n + 1
                elif st in ("merged", "empty", "dropped", "undone"):
                    _remove_worktree(s)
                    ch, n = True, n + 1
            for s in rec["sites"]:   # site2-1211(193) 원본에 이미 들어간 가지는 지운다(안 합친 것은 남김)
                if s.get("state") in ("merged", "empty") and not s.get("branch_gone") and not os.path.isdir(s.get("dir") or ""):
                    with oops.quiet():
                        ch = _prune_branch(s) or ch
            if ch:
                save(rec, data)
    return n


# ------------------------------------------------------------ plop 에 붙이기
def summary_tail(out):
    bits = []
    if out.get("merged"):
        bits.append("원본에 합침(되돌리기 가능)")
    if out.get("held"):
        bits.append("원본에 합치지 않고 자리에 둠")
    return (" · " + ", ".join(bits)) if bits else ""


def redo_text(s, files):
    """합치지 못한 자리를 이어서 풀게 하는 말."""
    return ("[각자 자리] 고친 것을 원본에 합치려는데 막혔다: %s(파일: %s). 자리 %s 에서 이것부터 풀고, `git merge %s` 로 최신 원본을 받아 "
            "겹치는 곳도 푼다(다른 작업이 바꾼 것도 살리고, <<<<<<< 같은 겹침 표시는 하나도 남기지 않는다). 관련 시험·빌드를 다시 돌린 뒤 커밋하고 "
            "같은 형식(요약: / 파일:)으로 끝맺어라. 원본 폴더는 건드리지 않는다."
            % (s.get("why") or "다른 작업이 같은 곳을 먼저 바꿨어요", ", ".join(files[:8]) or "-", s.get("dir") or s.get("name"), s.get("base_branch") or "원본 가지"))


def after_job(worker, jid, j, text, since=None, path=None):
    """worker 가 일을 끝내기 직전에 부른다(검토 뒤). 겹쳐서 다시 세웠으면 None, 아니면 {"tail": ..., "moved": 옮긴 길들}."""
    if not on():
        return {"tail": ""}
    st = worker.store
    if since is None:
        since = _run_start(st, jid)
    out = finish(jid, j.get("title") or "", since, text=text, path=path)
    if out["conflict"]:
        n = int(st.get("site_retry:%d" % int(jid)) or 0)
        stuck = {name: files for name, files, _ in out["conflict"]}
        with _flock():
            rec = load(jid)
            ss = [s for s in rec["sites"] if s["name"] in stuck]
            if n >= FIX_RETRY:
                for s in ss:
                    s.update(state="held", why="두 번 다시 풀어도 합치지 못했어요: %s" % s.get("why"), held_at=time.time())
                    out["held"].append((s["name"], s["why"]))
                save(rec)
        if n < FIX_RETRY:
            st.set("site_retry:%d" % int(jid), n + 1)
            s, files = ss[0], stuck[ss[0]["name"]]
            st.note(jid, "%s: %s. 그래서 풀고 다시 합치게 했어요 (%s)." % (s["name"], s["why"], ", ".join(files[:4]) or "-"), quiet=True)
            st.update_job(jid, status="queued", step=1, error=None, result_text=(text or "")[-4000:] or None, followup=redo_text(s, files))
            worker.wake.set()
            return None
    st.set("site_retry:%d" % int(jid), 0)
    if any(why == HELD["last"] for _, why in out["held"]):   # super-end-1225 결과에 '합치지 않음'이라 적지 않는다: 곧 한 번에 여쭌다
        st.note(jid, "고친 것을 저장했어요. 마지막 카드에서 누르시면 원본에 넣어요.", quiet=True)
        out["held"] = [h for h in out["held"] if h[1] != HELD["last"]]
    for name, n in out["merged"]:
        st.note(jid, "자리에서 고친 것을 검토 뒤 %s 원본에 합쳤어요(파일 %d개). 문제가 생기면 '되돌리기'로 한 번에 돌릴 수 있어요." % (name, n), quiet=True)
    for name, why in out["held"]:
        st.note(jid, "%s: %s. 고친 것은 자리에 그대로 있어요('그래도 합치기' 또는 '버리기')." % (name, why), quiet=True)
    for name in out["empty"]:
        st.note(jid, "%s 자리에서 바뀐 것이 없어 자리를 치웠어요." % name, quiet=True)
    return {"tail": summary_tail(out), "moved": out["moved"]}


_starts = {}   # 일 번호 → 이번 차례 시작 시각 (install 의 run_one 이 적는다)


def _run_start(st, jid):
    if int(jid) in _starts:
        return _starts[int(jid)]
    with oops.quiet():
        v = st.get("guard_run:%d" % int(jid))
        if v:
            return float(v)
    j = st.job(jid) or {}
    return float(j.get("started") or j.get("created") or 0)


def install(srv):
    """server 모듈. guard.install 뒤에 부른다."""
    if not on():
        return False
    import worker as worker_mod
    store, worker = srv.STORE, srv.WORKER
    fix_tag = getattr(worker_mod, "PLOPFIX_TAG", "[플롭 고치기] ")

    def is_fix(j):
        return str(j.get("body") or "").startswith(fix_tag) or str(j.get("raw") or "").startswith(fix_tag)

    tails = {}

    # 1. 차례 시작: 어느 일인지 기억, 같은 줄이 쓰던 저장소는 코드 일이면 미리 자리를 연다
    def run_one(raw_run_one, jid, *a, **k):   # c2-1210 끼울 자리 worker._run_one
        j = store.job(jid) or {}
        prev = getattr(_tl, "job", None)
        _tl.job = j
        _starts[int(jid)] = time.time()
        with oops.quiet():   # 버린 plop 사본은 그 일을 이어 할 때 비운다(버린 것이 함께 들어가지 않게)
            rec = load(jid)
            if rec.pop("plop_dropped", None):
                import fixws
                fixws.drop(worker_mod.HERE, jid)
                save(rec)
        try:
            import permmode
            if j and permmode.of_job(jid, j)[0] != "read" and not is_fix(j) and j.get("kind") not in ("review", "quick") and j.get("need") == "code" and _site_mode(jid) != "direct":
                for origin in _thread_origins(store, j):
                    with oops.quiet():
                        open_site(origin, jid, j.get("title") or "")
        except Exception as e:
            sys.stderr.write("[plop] site 시작: %s\n" % type(e).__name__)
        try:
            return raw_run_one(jid, *a, **k)
        finally:
            _tl.job = prev

    hooks.around(worker, "_run_one", run_one, by="worksite")

    # 2. 지시문: 고치기 아닌 일에 [각자 자리]
    def read_prompt(base, name):
        try:
            j = getattr(_tl, "job", None)
            if name == "work.md" and j and not is_fix(j) and j.get("kind") not in ("review", "quick"):
                base += guide(j["id"]) if _site_mode(j["id"]) != "direct" else (   # site-1211(174)
                    "\n\n[작업 자리] 이 일은 맡길 때 '원본에서 바로'를 골랐다. 작업 자리를 열지 않고 원본 폴더에서 바로 고친다. "
                    "원본에 저장 안 한 다른 작업의 바뀜은 건드리지 않는다.")
        except Exception as e:
            sys.stderr.write("[plop] site 안내: %s\n" % type(e).__name__)
        return base

    hooks.post(worker_mod, "read_prompt", read_prompt, by="worksite")

    # (이어 하는 차례도 work.md 를 system 으로 다시 읽으니 안내가 늘 붙는다)

    # 4. plop 자기 코드(fixws): 검토가 '안 됨'이면 합치지 않고, 합칠 때마다 전·후를 적는다
    raw_fix_merge = worker._fix_merge

    def fix_merge(jid, j, text):
        since = _run_start(store, jid)
        if verify_state(jid, since) is False:
            rec = load(jid)
            rec["plop_held"] = {"at": time.time(), "why": HELD["review"]}
            save(rec)
            store.note(jid, "직접 돌려 본 검토에서 안 된 것이 남아 plop 원본에 합치지 않았어요. 고친 사본은 그대로 있어요('그래도 합치기' 또는 '버리기').", quiet=True)
            tails[int(jid)] = " · 원본에 합치지 않고 자리에 둠"
            return {"ok": True, "files": [], "conflicts": [], "broken": [], "gone": [], "py": False, "held": True}
        here = worker_mod.HERE
        before = plop_before(here, jid)
        res = raw_fix_merge(jid, j, text)
        try:
            if res and res.get("ok") and res.get("files"):
                plop_after(here, jid, before, res)
                rec = load(jid)
                if rec.pop("plop_held", None):
                    save(rec)
                tails[int(jid)] = " · 원본에 합침(되돌리기 가능)"
        except Exception as e:
            sys.stderr.write("[plop] site plop 기록: %s\n" % type(e).__name__)
        return res

    worker._fix_merge = fix_merge

    # 5. git 자리: worker 가 끝내기 직전에 worksite.after_job 을 부른다(worker.py 한 줄). 꼬리말은 끝낼 때 요약에 붙인다
    def finish_job(jid, summary, path, result_text=None, *a, **k):
        add = tails.pop(int(jid), "") + (getattr(worker, "_site_tail", {}) or {}).pop(int(jid), "")
        if add and add.strip(" ·") not in (summary or ""):
            return {"summary": (summary or "")[:240] + add}

    hooks.pre(store, "finish_job", finish_job, by="worksite")

    # 6. 검토 AI 에게 자리를 알려 준다
    with oops.quiet():
        import verify
        raw_vprompt = verify.prompt

        def vprompt(j, *a, **k):
            s = raw_vprompt(j, *a, **k)
            with oops.quiet():
                s += verify_note(j["id"])
            return s

        verify.prompt = vprompt

    # 7. 결과 화면 단추: 되돌리기 / 그래도 합치기 / 버리기
    with oops.quiet():
        import nextact
        def for_done(items, done, rep, ctx):
            with oops.quiet():
                jid = int(done.get("id"))
                if os.path.exists(rec_path(jid)):
                    items = items + buttons(jid)
            return items

        hooks.post(nextact, "for_done", for_done, by="worksite")

    # 8. 주소
    def r_list(h, qs, *g):
        return {"items": recent()}

    def r_get(h, qs, jid):
        return status(int(jid))

    def r_act(h, qs, jid, act):
        jid = int(jid)
        j = store.job(jid)
        if not j:
            raise srv.Bad(404, "없는 일이에요.")
        if act in ("undo", "redo"):
            import landed
            ids = [i for i in landed.pieces(store, j) if (landed.look(i) or {}).get("acts") == (act,)] or [jid]
        if act == "undo":
            res = _each(undo, ids[::-1])
            for m in res["done"]:
                store.note(jid, "되돌리기: " + m, quiet=True)
            for m in res["failed"]:
                store.note(jid, "되돌리기: " + m, quiet=True)
            if res["py"]:
                worker.restart_wanted, worker.restart_since = jid, time.time()
                worker.wake.set()
            store.changed()
            return dict(res, status=status(jid), **_said(jid, res, "원본에서 되돌렸어요", "redo"))
        if act == "redo":
            res = _each(redo, ids)
            for m in res["done"] + res["failed"]:
                store.note(jid, "다시 넣기: " + m, quiet=True)
            if res["py"]:
                worker.restart_wanted, worker.restart_since = jid, time.time()
                worker.wake.set()
            store.changed()
            return dict(res, status=status(jid), **_said(jid, res, "원본에 다시 넣었어요", "undo"))
        if act == "merge":
            out = {"merged": [], "held": [], "conflict": [], "empty": [], "moved": []}
            rec = load(jid)
            if rec.get("plop_held"):
                res = raw_fix_merge(jid, j, j.get("result_text") or "")
                rec = load(jid)
                rec.pop("plop_held", None)
                save(rec)
                if res and res.get("ok"):
                    out["merged"].append(("plop", len(res.get("files") or [])))
                else:
                    out["held"].append(("plop", "합치지 못했어요"))
            o2 = finish_now(store, jid, j)
            for k_ in out:
                out[k_] += o2[k_]
            for name, n in out["merged"]:
                store.note(jid, "그래도 합치기: %s 원본에 합쳤어요(파일 %d개)." % (name, n), quiet=True)
            for name, why in out["held"]:
                store.note(jid, "그래도 합치기: %s 는 %s." % (name, why), quiet=True)
            whys = {s["name"]: s.get("why") for s in load(jid)["sites"]}
            for name, files, site in out["conflict"]:
                store.note(jid, "그래도 합치기: %s 는 못 합쳤어요. %s(%s). '이어서 말하기'로 풀게 할 수 있어요." % (name, whys.get(name), ", ".join(files[:4]) or "-"), quiet=True)
            store.changed()
            ok = bool(out["merged"] or out["empty"]) and not out["conflict"] and not out["held"]
            why = out["held"][0][1] if out["held"] else whys.get(out["conflict"][0][0]) if out["conflict"] else CLASH
            return {"ok": ok, "result": {k_: v for k_, v in out.items()}, "status": status(jid), **_said(jid, {"ok": ok, "failed": [why]}, "원본에 합쳤어요", "undo")}
        if act == "drop":
            d = h.body() or {}
            back = d.get("undo") is True
            n = undrop(jid) if back else drop(jid, branch=d.get("branch") is True)
            rec = load(jid)
            gone, held = ("plop_held", "plop_dropped") if back else ("plop_dropped", "plop_held")
            if rec.get(held):   # plop 자기 코드의 사본은 다음에 켤 때 치워지므로 그때까지 되살릴 수 있다
                rec[gone] = rec.pop(held)
                save(rec)
                n += 1
            say = "되살렸어요" if back else "합치지 않고 버렸어요"
            store.note(jid, say + "." if n else "버릴 자리가 없어요.", quiet=True)
            store.changed()
            undo_ = {"path": "/site/%d/drop" % jid, "body": {} if back else {"undo": True}}
            return {"ok": bool(n), "status": status(jid), **({"say": say, "undo": undo_} if n else {"say": "버릴 자리가 없어요."})}
        raise srv.Bad(400, "모르는 동작이에요.")

    def r_space(h, qs, *g):   # site2-1211(216)
        return space(fresh=(qs.get("fresh") or ["0"])[0] == "1")

    def r_clean(h, qs, *g):
        try:
            days = max(1, min(60, int((h.body() or {}).get("days") or 3)))
        except (TypeError, ValueError):
            days = 3
        n = clean_old(days, busy=lambda i: (store.job(i) or {}).get("status") in ("running", "planning", "queued"))
        return {"ok": True, "cleaned": n, "space": space(fresh=True)}

    srv.ROUTES += [(r"/site", "GET", r_list), (r"/site/space", "GET", r_space), (r"/site/clean", "POST", r_clean),
                   (r"/site/(\d+)", "GET", r_get), (r"/site/(\d+)/(undo|redo|merge|drop)", "POST", r_act)]

    # 9. 뒤에서: 끝난 일의 자리 치우기
    def loop():
        while True:
            time.sleep(1800)
            try:
                sweep(lambda i: (store.job(i) or {}).get("status") in (None, "done", "failed", "canceled"))
            except Exception as e:
                sys.stderr.write("[plop] site 치우기: %s\n" % type(e).__name__)

    threading.Thread(target=loop, daemon=True, name="site-sweep").start()
    return True


def _each(fn, ids):
    """나눠 시킨 일마다 되돌리거나 다시 넣는다. → undo 와 같은 꼴"""
    out = {"ok": True, "done": [], "failed": [], "py": False}
    for i in ids:
        res = fn(i)
        out = {"ok": out["ok"] and res["ok"], "done": out["done"] + res["done"], "failed": out["failed"] + res["failed"], "py": out["py"] or res["py"]}
    return out


def _said(jid, res, say, back):
    """누른 답에 화면이 보일 한마디와 되돌리는 길을 붙인다."""
    if not res["ok"]:
        return {"say": (res.get("failed") or ["지금은 할 수 없어요"])[0]}
    return {"say": say, "undo": {"path": "/site/%d/%s" % (jid, back), "body": {}}}


_BTN = {"undo": ("site_undo", "이 일이 원본에 넣은 것을 모두 원래대로 돌릴까요? 다른 작업이 그 뒤 같은 곳을 바꿨으면 그 곳은 그대로 둬요."),
        "drop": ("site_drop", "자리에 둔 고친 것을 합치지 않고 버릴까요?"),
        "force": ("site_merge", "%s. 그래도 원본에 합칠까요? 나중에 되돌리기로 돌릴 수 있어요."),
        "both": ("site_both", None), "more": ("site_more", None), "put": ("site_merge", None), "again": ("site_merge", None)}


def buttons(jid):
    """결과 줄을 모르는 옛 앱의 단추. 못 들어간 까닭마다 실제로 되는 것만 낸다(landed 가 고른다)."""
    import landed
    out, line = [], landed.line_of(jid) or {}
    for a in line.get("acts") or []:
        if a["id"] in _BTN:
            bid, ask = _BTN[a["id"]]
            if a["id"] == "force":
                ask = ask % str(line.get("line") or line["text"]).rstrip(".")
            out.append(dict({"id": bid, "label": a["label"], "do": "post", "url": a["call"]["path"], "place": "row"}, **({"ask": ask} if ask else {})))
    return out


def _thread_origins(store, j):
    """같은 줄의 앞 일들이 쓰던 저장소(자리 기록 기준)."""
    import workfolders
    explicit = workfolders.for_job(store, j)
    if explicit:
        # Do not prepare a different, earlier repository or run a newly
        # discovered project's setup. Open the target when editing begins.
        return []
    try:
        import flow
        tid = flow._thread_of_job(store, j["id"])
        jobs = flow._jobs(store, tid) if tid else []
    except Exception:
        return []
    got = []
    for x in jobs:
        if x["id"] == j["id"]:
            continue
        for s in load(x["id"])["sites"]:
            if s["origin"] not in got and os.path.isdir(s["origin"]):
                got.append(s["origin"])
    return got[:4]


def main(argv):
    if len(argv) >= 3 and argv[0] == "open":
        frm = argv[argv.index("--from") + 1] if "--from" in argv[3:-1] else None   # site2-1211
        r = open_site(argv[1], argv[2], frm=frm)
        if r.get("error"):
            print(r["error"])
            return 1
        print("자리: %s" % r["dir"])
        print("가지 %s · 원본 %s 의 %s 에서%s" % (r["branch"], r["origin"], r.get("base_branch") or "(가지 없음)",
                                         "" if r.get("new") else " · 앞서 열어 둔 자리"))
        for k_ in ("from", "fresh"):
            if r.get(k_):
                print(("시작: " if k_ == "from" else "") + r[k_])
        if (r.get("prep") or {}).get("careful"):
            print("남이 보낸 PR 에서 시작한 자리라 준비 명령은 돌리기 전에 사용자에게 물어요.")
        if r.get("dirty"):
            print("원본 폴더에 저장 안 한 바뀜 %d개는 자리에 없어요(다른 작업의 것일 수 있어 건드리지 않아요)." % r["dirty"])
        print("이 자리에서만 고치고, 원본 가지에 합치기는 plop 이 검토 뒤에 해요.")
        p_ = r.get("prep")
        if not p_:
            sp_ = read_setup(r["origin"]) or {}
            p_ = {"setup": sp_.get("setup"), "policy": sp_.get("policy") or "ask"} if sp_ else None
        if prep_line(p_):
            print(prep_line(p_))   # b3-1210
        return 0
    if len(argv) >= 2 and argv[0] == "status":
        print(json.dumps(status(argv[1]), ensure_ascii=False, indent=1))
        return 0
    print("쓰는 법: worksite.py open <저장소 안 경로> <일 번호> | status <일 번호>")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
