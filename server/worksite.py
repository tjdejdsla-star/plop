# -*- coding: utf-8 -*-
"""각자 자리 (site-1210): plop 의 모든 코드 일은 원본이 아닌 이 일만의 자리에서 고치고,
검토(직접 돌려 본 검토)를 통과한 뒤에만 원본에 합치고, 문제가 생기면 한 번에 되돌린다.

2026-12-10 로드맵 2단계 "모든 코드 일 각자 작업 자리·되돌리기". 이미 있던 것과 합친 모양:
  - plop 자기 코드(projects/hub, git 아님) : 예전 그대로 fixws 사본(plop-고치기사본/<번호>)에서 고치고 세 갈래로 합친다.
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
import oops  # c1-1210
import safefile  # a1-1210

import hooks   # 본체에 끼어드는 자리 (hooks.py)
import fcntl, json, os, re, shutil, subprocess, sys, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.expanduser("~")
BRANCH = "plop-%d"            # guard 가 '이 줄의 것'으로 알아보는 이름 (guard.scan plop_br)
FIX_RETRY = 2                 # 겹쳐서 다시 세우는 횟수
KEEP_DONE = 86400             # 합친·빈·버린 자리는 끝난 뒤 이만큼 지나면 치운다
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
    if os.environ.get("HUB_SITE") == "0":
        return False
    return not conf().get("off")


def root():
    return os.environ.get("HUB_SITE_ROOT") or os.path.join(os.path.dirname(HERE), "plop-일자리")


def data_dir():
    return os.environ.get("HUB_DATA") or os.path.join(HERE, "data")


def rec_path(jid, data=None):
    return os.path.join(data or data_dir(), "site", "%d.json" % int(jid))


def load(jid, data=None):
    try:
        with open(rec_path(jid, data), encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return {"job": int(jid), "sites": [], "hub": []}


def save(rec, data=None):
    p = rec_path(rec["job"], data)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    safefile.write_json(p, rec, indent=1)


class _flock:
    """프로세스 사이 자물쇠 (plop 서버와 AI 가 부른 명령줄이 같은 저장소에 동시에 자리를 열지 않게)."""

    def __init__(self, name="site"):
        os.makedirs(root(), exist_ok=True)
        self.p = os.path.join(root(), ".%s.lock" % name)

    def __enter__(self):
        _lock.acquire()
        self.f = open(self.p, "a")
        fcntl.flock(self.f, fcntl.LOCK_EX)
        return self

    def __exit__(self, *a):
        try:
            fcntl.flock(self.f, fcntl.LOCK_UN)
            self.f.close()
        finally:
            _lock.release()


def git(d, *args, timeout=60):
    """→ (돌려준 수, 나온 글, 오류 글)"""
    try:
        p = subprocess.run(["git", "-C", d] + [str(a) for a in args], capture_output=True, text=True, timeout=timeout,
                           env=dict(os.environ, LC_ALL="C", GIT_TERMINAL_PROMPT="0", GIT_EDITOR="true", GIT_MERGE_AUTOEDIT="no"))
        return p.returncode, p.stdout, p.stderr
    except Exception as e:
        return 99, "", "%s %s" % (type(e).__name__, e)


def _out(d, *args, timeout=60):
    rc, out, _ = git(d, *args, timeout=timeout)
    return out.strip() if rc == 0 else None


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


def in_root(path):
    try:
        r = os.path.realpath(root())
        return os.path.realpath(path) == r or os.path.realpath(path).startswith(r + os.sep)
    except Exception:
        return False


def exempt(path):
    """자리 없이 바로 써도 되는 곳: plop 코드(fixws 가 맡음), 자리 안, 결과물 자리(drafts), 정리대기."""
    rp = os.path.realpath(path)
    if in_root(rp) or rp.startswith(os.path.realpath(HERE) + os.sep) or rp == os.path.realpath(HERE):
        return True
    try:
        import config
        work = os.path.join(HOME, "Work")
        for sub in (config.drafts(), config.get().get("trash") or "_정리대기"):
            if sub and rp.startswith(os.path.realpath(os.path.join(work, sub)) + os.sep):
                return True
    except Exception as _oops_e:
        oops.note(_oops_e)
    return "/plop-고치기사본/" in rp


# ------------------------------------------------------------ 자리 열기
def read_setup(origin):
    """b3-1210 (Orca orca.yaml 참고): 저장소 맨 위 plop.json
    {"setup": "npm ci", "share": ["node_modules"], "policy": "ask" | "run" | "skip"}. 없거나 깨졌으면 None.
    run: 자리를 열 때 plop 이 준비 명령을 돌림. ask(기본): 일 AI 에게 알려 평소 권한대로 돌리게. skip: 알리지 않음."""
    try:
        with open(os.path.join(origin, "plop.json"), encoding="utf-8") as f:
            d = json.load(f)
    except (OSError, ValueError):
        return None
    return d if isinstance(d, dict) else None


def _prepare(origin, site):
    """함께 쓸 폴더를 원본에 잇고(심볼릭 링크, git 이 모르게 info/exclude 에), policy 가 run 이면 준비 명령을 돌린다."""
    spec = read_setup(origin)
    if not spec:
        return None
    out = {"shared": [], "setup": str(spec.get("setup") or "")[:300], "policy": str(spec.get("policy") or "ask")}
    ex = []
    for rel in list(spec.get("share") or [])[:10]:
        rel = str(rel).strip().strip("/")
        if not rel or os.path.isabs(rel) or ".." in rel.split("/") or rel.startswith(".git"):
            continue
        src, dst = os.path.join(origin, rel), os.path.join(site, rel)
        if os.path.isdir(src) and not os.path.lexists(dst):
            try:
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                os.symlink(src, dst)
                out["shared"].append(rel)
                ex.append("/" + rel)
            except OSError:
                pass
    if ex:
        try:
            p = _out(site, "rev-parse", "--git-path", "info/exclude")
            p = p if os.path.isabs(p) else os.path.join(site, p)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            have = open(p, encoding="utf-8").read() if os.path.exists(p) else ""
            add = [x for x in ex if x not in have.split("\n")]
            if add:
                with open(p, "a", encoding="utf-8") as f:
                    f.write(("" if have.endswith("\n") or not have else "\n") + "# plop 함께 쓰는 폴더 (b3-1210)\n" + "\n".join(add) + "\n")
        except OSError:
            pass
    if out["setup"] and out["policy"] == "run":
        try:
            r = subprocess.run(out["setup"], shell=True, cwd=site, capture_output=True, text=True, timeout=900)
            out["rc"], out["tail"] = r.returncode, (r.stdout + r.stderr)[-600:]
        except subprocess.TimeoutExpired:
            out["rc"], out["tail"] = 124, "15분 넘게 걸려 멈췄어요"
    return out


def _copy_ignored(origin, site):
    """원본에만 있는 무시 파일(열쇠 설정·.env 같은 것)을 자리에 복제한다. 빌드 찌꺼기·큰 것은 건너뛴다."""
    rc, out, _ = git(origin, "ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z", timeout=30)
    if rc != 0:
        return 0
    n = 0
    for rel in [x for x in out.split("\0") if x][:2000]:
        if n >= COPY_COUNT:
            break
        parts = rel.rstrip("/").split("/")
        if any(p in COPY_SKIP for p in parts):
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


def open_site(path, jid, title="", data=None):
    """이 일의 자리를 연다(있으면 그대로). → {"dir", "branch", "origin", "base_branch", "new", "dirty"} 또는 {"error"}"""
    jid = int(jid)
    top = top_of(path)
    if not top:
        return {"error": "git 저장소가 아니에요: %s (git 이 아닌 폴더는 자리 없이 고쳐요)" % path}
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
        br = BRANCH % jid
        names = {s["name"] for s in rec["sites"] if s["origin"] != origin}
        name = os.path.basename(origin) or "repo"
        while name in names:
            name += "-2"
        site = os.path.join(root(), str(jid), name)
        if os.path.isdir(site) and not _out(site, "rev-parse", "--show-toplevel"):
            shutil.rmtree(site, ignore_errors=True)   # 반쯤 만들다 만 자리
        git(top, "worktree", "prune")
        prep = None   # b3-1210
        if not os.path.isdir(site):
            os.makedirs(os.path.dirname(site), exist_ok=True)
            exists = _out(top, "rev-parse", "--verify", "--quiet", "refs/heads/" + br)
            if exists:
                held = [s for s in rec["sites"] if s["origin"] == origin and s.get("state") == "held"]
                merged = git(top, "merge-base", "--is-ancestor", exists, head)[0] == 0
                if merged or not held:   # 앞 차례가 이미 합쳐졌으면 최신 원본에서 다시 시작
                    if merged:
                        git(top, "branch", "-f", br, head)
                    rc, _, err = git(top, "worktree", "add", site, br, timeout=300)
                else:                    # 자리에 둔 앞 차례를 이어 한다
                    rc, _, err = git(top, "worktree", "add", site, br, timeout=300)
            else:
                rc, _, err = git(top, "worktree", "add", "-b", br, site, head, timeout=300)
            if rc != 0:
                return {"error": "자리를 열지 못했어요: %s" % (err.strip().splitlines() or ["?"])[-1][:200]}
            _copy_ignored(top, site)
            try:
                prep = _prepare(top, site)   # b3-1210 plop.json
            except Exception:
                prep = None
        dirty = len([l for l in (_out(top, "status", "--porcelain", "--untracked-files=no") or "").splitlines() if l.strip()])
        s = {"kind": "git", "name": name, "origin": origin, "dir": site, "branch": br, "base_branch": base_branch,
             "base": _out(site, "rev-parse", "HEAD") or head, "opened": time.time(), "state": "open", "title": title[:80]}
        if prep:
            s["prep"] = prep
        old = [x for x in rec["sites"] if x["origin"] == origin]
        if old:   # 같은 저장소의 앞 차례 기록(합친 차례들)은 살리고 상태만 새 차례로
            o = old[0]
            o.update({k: v for k, v in s.items() if k not in ("name",)})
            s = o
        else:
            rec["sites"].append(s)
        save(rec, data)
        return dict(s, new=True, dirty=dirty)


def prep_line(p):
    """b3-1210 일 AI 에게 보이는 준비 한 줄."""
    if not p:
        return ""
    bits = []
    if p.get("shared"):
        bits.append("함께 쓰는 폴더(원본에 이음): " + ", ".join(p["shared"]))
    if p.get("setup") and p.get("policy") == "run":
        bits.append("준비 명령 `%s` 은 plop 이 돌렸어요(끝 코드 %s)." % (p["setup"], p.get("rc")))
    elif p.get("setup") and p.get("policy") != "skip":
        bits.append("이 저장소의 준비 명령(plop.json): `%s`. 빌드·시험 전에 이 자리에서 한 번 돌려요(권한은 평소대로)." % p["setup"])
    return " ".join(bits)


def open_sites(jid, data=None):
    return [s for s in load(jid, data)["sites"] if s.get("state") == "open" and os.path.isdir(s.get("dir") or "")]


# ------------------------------------------------------------ 지시문
def cli(jid):
    return "python3 %s open <저장소 안 아무 경로> %d" % (os.path.join(HERE, "worksite.py"), int(jid))


def guide(jid, data=None):
    """일 AI 에게 붙이는 [각자 자리] 안내."""
    jid = int(jid)
    lines = ["", "", "[각자 자리] git 저장소(앱·서버·사이트 코드)를 고칠 때는 원본 폴더를 직접 고치지 않는다. "
             "먼저 `%s` 를 돌려 이 일만의 자리(그 저장소의 작업 폴더, 가지 plop-%d)를 받고, 고치기·빌드·시험·화면 찍기를 모두 그 자리에서 한다. "
             "같은 명령을 다시 돌리면 같은 자리를 알려 준다. 원본 폴더는 읽기만 한다(원본에 저장 안 한 다른 작업의 바뀜이 있어도 건드리지 않는다)." % (cli(jid), jid),
             "- 자리에서 커밋해도 되고 안 해도 된다(끝나면 plop 이 남은 것을 커밋한다). 원본 가지에 합치기(merge·원본에서 commit)는 하지 않는다: "
             "plop 이 직접 돌려 본 검토를 통과한 뒤 원본에 합치고, 문제가 생기면 한 번에 되돌릴 수 있게 기록한다.",
             "- 운영에 올리기(배포·TestFlight·설치·push)는 예전처럼 '올리기:' 줄로 적는다. 합친 뒤 plop 이 묻고 이어서 시킨다. "
             "결과 글의 경로는 자리 경로로 적는다. git 저장소가 아닌 곳(결과물 자리 등)은 자리 없이 바로 쓴다."]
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


# ------------------------------------------------------------ 끝내기: 커밋 → (검토 통과면) 합치기
def _commit_site(s, jid, title):
    d = s["dir"]
    if not os.path.isdir(d):
        return False
    git(d, "add", "-A", timeout=120)
    if git(d, "diff", "--cached", "--quiet")[0] == 0:
        return False
    args = ["commit", "--no-verify", "-q", "-m", "plop #%d: %s" % (jid, (title or "").strip()[:72] or "고친 것")]
    if not _out(d, "config", "user.email"):
        args = ["-c", "user.name=plop", "-c", "user.email=plop@localhost"] + args
    return git(d, *args, timeout=120)[0] == 0


def _remove_worktree(s):
    d = s.get("dir") or ""
    if os.path.isdir(d):
        git(s["origin"], "worktree", "remove", "--force", d, timeout=120)
        if os.path.isdir(d):
            shutil.rmtree(d, ignore_errors=True)
    git(s["origin"], "worktree", "prune")
    try:
        os.rmdir(os.path.dirname(d))
    except OSError:
        pass


def _ident(origin):
    return [] if _out(origin, "config", "user.email") else ["-c", "user.name=plop", "-c", "user.email=plop@localhost"]


def merge_one(s, jid, title, data_dir_=None):
    """자리 하나를 원본 가지에 합친다. → ("merged"|"empty"|"conflict"|"held", 말, 바뀐 파일)"""
    origin, br = s["origin"], s["branch"]
    if not os.path.isdir(origin):
        return "held", "원본 폴더가 없어졌어요(%s)" % origin, []
    cur = _out(origin, "symbolic-ref", "--quiet", "--short", "HEAD")
    if not s.get("base_branch"):
        return "held", "원본 폴더가 가지 없이 떠 있어서(detached) 합치지 않았어요", []
    if cur != s["base_branch"]:
        return "held", "원본 폴더가 그사이 다른 가지(%s)로 바뀌어서 합치지 않았어요" % (cur or "가지 없음"), []
    before = _out(origin, "rev-parse", "HEAD")
    ahead = _out(origin, "rev-list", "--count", "%s..%s" % (before, br))
    if ahead in (None, "0"):
        return "empty", "", []
    files = [x for x in (_out(origin, "diff", "--name-only", "%s...%s" % (before, br)) or "").splitlines() if x.strip()]
    try:
        import guard
        guard.backup(origin, jid, "합치기 전", data_dir=data_dir_)
    except Exception as _oops_e:
        oops.note(_oops_e)
    rc, out, err = git(origin, *(_ident(origin) + ["merge", "--no-ff", "--no-edit", "-m",
                                                    "plop #%d 합치기: %s" % (jid, (title or "").strip()[:72]), br]), timeout=300)
    if rc != 0:
        if os.path.exists(os.path.join(_out(origin, "rev-parse", "--absolute-git-dir") or "/x", "MERGE_HEAD")):
            git(origin, "merge", "--abort")
        msg = (err + out)
        if re.search(r"local changes|untracked working tree files would be overwritten", msg):
            return "held", "원본 폴더에 저장 안 한 다른 바뀜이 같은 파일에 있어서 합치지 않았어요", files
        if re.search(r"CONFLICT|Automatic merge failed", msg):
            return "conflict", "다른 작업이 같은 곳을 먼저 바꿨어요", files
        return "held", "합치지 못했어요(%s)" % ((msg.strip().splitlines() or ["?"])[-1][:120]), files
    after = _out(origin, "rev-parse", "HEAD")
    s.setdefault("rounds", []).append({"at": time.time(), "before": before, "merge": after, "files": files[:200],
                                       "branch": s["base_branch"]})
    return "merged", "", files


def verify_state(jid, since, data=None):
    """이번 차례(since 뒤)의 직접 돌려 본 검토 판정: True / False / None(안 했거나 모름)."""
    try:
        with open(os.path.join(data or data_dir(), "verify", "%d.json" % int(jid)), encoding="utf-8") as f:
            last = (json.load(f) or {}).get("last") or {}
        if float(last.get("at") or 0) < since - 5 or last.get("skipped"):
            return None
        return last.get("ok")
    except Exception:
        return None


def finish(jid, title, since, data=None, force=False):
    """이 일의 열린 자리마다: 커밋 → 검토 '안 됨'이면 자리에 둠 → 아니면 원본에 합침.
    → {"merged": [(이름, 파일 수)], "held": [(이름, 까닭)], "conflict": [(이름, 파일들, 자리)], "empty": [이름]}"""
    jid = int(jid)
    out = {"merged": [], "held": [], "conflict": [], "empty": []}
    with _flock():
        rec = load(jid, data)
        todo = [s for s in rec["sites"] if s.get("state") in (("open", "held") if force else ("open",))]
        if not todo:
            return out
        vok = None if force else verify_state(jid, since, data)
        for s in todo:
            _commit_site(s, jid, title or s.get("title"))
            if vok is False:
                ahead = _out(s["origin"], "rev-list", "--count", "%s..%s" % (_out(s["origin"], "rev-parse", "HEAD"), s["branch"]))
                if ahead in (None, "0"):
                    s["state"] = "empty"
                    _remove_worktree(s)
                    out["empty"].append(s["name"])
                    continue
                s.update(state="held", why="직접 돌려 본 검토에서 안 된 것이 남았어요", held_at=time.time())
                out["held"].append((s["name"], s["why"]))
                continue
            st, why, files = merge_one(s, jid, title or s.get("title"), data)
            if st == "merged":
                s.update(state="merged", merged_at=time.time(), why=None)
                _remove_worktree(s)
                out["merged"].append((s["name"], len(files)))
            elif st == "empty":
                s["state"] = "empty" if not s.get("rounds") else "merged"
                _remove_worktree(s)
                out["empty"].append(s["name"])
            elif st == "conflict":
                s.update(state="open", why=why)
                out["conflict"].append((s["name"], files, s["dir"]))
            else:
                s.update(state="held", why=why, held_at=time.time())
                out["held"].append((s["name"], why))
        save(rec, data)
    return out


# ------------------------------------------------------------ plop 자기 코드(fixws) 기록
def _snap_dir(jid, n, data=None):
    return os.path.join(data or data_dir(), "site", "%d" % int(jid), "hub-%d" % n)


def hub_before(here, jid):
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


def hub_after(here, jid, before, res, data=None):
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


# ------------------------------------------------------------ 되돌리기
def undo(jid, data=None, trash=None):
    """이 일이 원본에 넣은 것을 모두(나중 것부터) 되돌린다. 한 곳이라도 안 되면 그 곳은 그대로 두고 까닭을 알린다.
    → {"ok", "done": [말], "failed": [말], "py": plop 서버 코드를 되돌렸나}"""
    jid = int(jid)
    res = {"ok": True, "done": [], "failed": [], "py": False}
    with _flock():
        rec = load(jid, data)
        for s in rec["sites"]:
            if s.get("state") in ("open", "held"):   # 아직 원본에 안 넣은 자리는 버리기만
                _remove_worktree(s)
                s["state"] = "dropped"
                res["done"].append("%s: 합치기 전이던 자리를 치웠어요" % s["name"])
            rounds = [r for r in s.get("rounds") or [] if not r.get("reverted")]
            for r in reversed(rounds):
                o = s["origin"]
                cur = _out(o, "symbolic-ref", "--quiet", "--short", "HEAD")
                if cur != r.get("branch"):
                    res["failed"].append("%s: 원본 폴더가 다른 가지(%s)에 있어서 못 되돌렸어요" % (s["name"], cur or "가지 없음"))
                    res["ok"] = False
                    break
                if git(o, "merge-base", "--is-ancestor", r["merge"], "HEAD")[0] != 0:
                    r["reverted"] = "gone"
                    continue
                rc, out_, err = git(o, *(_ident(o) + ["revert", "-m", "1", "--no-edit", r["merge"]]), timeout=300)
                if rc != 0:
                    git(o, "revert", "--abort")
                    why = "뒤에 다른 작업이 같은 곳을 또 바꿔서" if "conflict" in (err + out_).lower() else \
                        ("원본 폴더에 저장 안 한 바뀜이 같은 파일에 있어서" if "local changes" in (err + out_) else "git 이 거절해서")
                    res["failed"].append("%s: %s 못 되돌렸어요" % (s["name"], why))
                    res["ok"] = False
                    break
                r["reverted"] = _out(o, "rev-parse", "HEAD")
                r["reverted_at"] = time.time()
                res["done"].append("%s: 합친 것을 되돌렸어요(파일 %d개)" % (s["name"], len(r.get("files") or [])))
            if s.get("rounds") and all(r.get("reverted") for r in s["rounds"]):
                s["state"] = "undone"
        for h in reversed([h for h in rec.get("hub") or [] if h.get("state") == "merged"]):
            plan, bad = [], []
            for it in h["files"]:
                rel = it["rel"]
                live = os.path.join(h["here"], rel)
                try:
                    with open(live, "rb") as f:
                        cur = f.read()
                except OSError:
                    cur = None
                with open(os.path.join(h["dir"], "new", rel), "rb") as f:
                    new = f.read()
                old = None
                if not it.get("created"):
                    with open(os.path.join(h["dir"], "old", rel), "rb") as f:
                        old = f.read()
                if cur == new:
                    plan.append((rel, live, old))
                elif cur is None:
                    bad.append(rel)
                elif old is None:
                    bad.append(rel)       # 새로 만든 파일을 그 뒤에 또 바꿨다
                else:
                    got = _merge3(cur, new, old)
                    if got is None:
                        bad.append(rel)
                    else:
                        plan.append((rel, live, got))
            if bad:
                res["failed"].append("plop: %s 를 그 뒤 다른 일이 또 바꿔서 못 되돌렸어요" % ", ".join(bad[:4]))
                res["ok"] = False
                break
            for rel, live, data_ in plan:
                if data_ is None:   # 이 일이 새로 만든 파일: 지우지 않고 정리대기로
                    dst = os.path.join(trash or os.path.join(HOME, "Work", "_정리대기"), "plop-되돌림-%d" % jid, rel)
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    shutil.move(live, dst)
                else:
                    tmp = live + ".site-tmp"
                    with open(tmp, "wb") as f:
                        f.write(data_)
                    try:
                        shutil.copymode(live, tmp)
                    except OSError:
                        pass
                    os.replace(tmp, live)
                if rel.endswith(".py") and not rel.startswith("tests" + os.sep):
                    res["py"] = True
            h["state"] = "undone"
            h["undone_at"] = time.time()
            res["done"].append("plop: 파일 %d개를 고치기 전으로 되돌렸어요" % len(plan))
        rec["undone_at"] = time.time() if res["done"] else rec.get("undone_at")
        save(rec, data)
    if not res["done"] and not res["failed"]:
        res["ok"] = False
        res["failed"].append("이 일이 원본에 넣은 것이 없어서 되돌릴 게 없어요")
    return res


def drop(jid, data=None):
    with _flock():
        rec = load(jid, data)
        n = 0
        for s in rec["sites"]:
            if s.get("state") in ("open", "held"):
                _remove_worktree(s)
                s["state"] = "dropped"
                n += 1
        save(rec, data)
    return n


def status(jid, data=None):
    rec = load(jid, data)
    sites = []
    for s in rec["sites"]:
        sites.append({"name": s["name"], "origin": s["origin"], "dir": s["dir"] if os.path.isdir(s.get("dir") or "") else None,
                      "branch": s["branch"], "base_branch": s.get("base_branch"), "state": s.get("state"), "why": s.get("why"),
                      "rounds": len(s.get("rounds") or []), "reverted": sum(1 for r in s.get("rounds") or [] if r.get("reverted"))})
    hub = [{"at": h["at"], "files": [x["rel"] for x in h["files"]], "state": h.get("state")} for h in rec.get("hub") or []]
    can_undo = any(r for s in rec["sites"] for r in s.get("rounds") or [] if not r.get("reverted")) or any(h.get("state") == "merged" for h in hub)
    return {"job": int(jid), "sites": sites, "hub": hub, "can_undo": bool(can_undo),
            "held": any(s.get("state") == "held" for s in rec["sites"]) or bool(rec.get("hub_held")),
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


def after_job(worker, jid, j, text, since=None):
    """worker 가 일을 끝내기 직전에 부른다(검토 뒤). 겹쳐서 다시 세웠으면 None, 아니면 {"tail": ...}."""
    if not on():
        return {"tail": ""}
    st = worker.store
    if since is None:
        since = _run_start(st, jid)
    out = finish(jid, j.get("title") or "", since)
    if out["conflict"]:
        n = int(st.get("site_retry:%d" % int(jid)) or 0)
        if n < FIX_RETRY:
            st.set("site_retry:%d" % int(jid), n + 1)
            name, files, site = out["conflict"][0]
            st.note(jid, "다른 작업이 %s 의 같은 곳을 먼저 바꿔서, 최신을 받아 겹침을 풀고 다시 하게 했어요 (%s)." % (name, ", ".join(files[:4])), quiet=True)
            base = [s for s in load(jid)["sites"] if s["name"] == name]
            bb = base[0].get("base_branch") if base else "원본 가지"
            st.update_job(jid, status="queued", step=1, error=None, result_text=(text or "")[-4000:] or None,
                          followup=("[각자 자리] 고친 것을 원본에 합치려는데 다른 작업이 같은 곳을 먼저 바꿨다(겹친 파일: %s). "
                                    "자리 %s 에서 `git merge %s` 로 최신 원본을 받아 겹침을 풀고(다른 작업이 바꾼 것도 살린다), "
                                    "관련 시험·빌드를 다시 돌린 뒤 커밋하고 같은 형식(요약: / 파일:)으로 끝맺어라. 원본 폴더는 건드리지 않는다.")
                          % (", ".join(files[:8]), site, bb))
            worker.wake.set()
            return None
        for name, files, site in out["conflict"]:
            with _flock():
                rec = load(jid)
                for s in rec["sites"]:
                    if s["name"] == name:
                        s.update(state="held", why="겹침을 두 번 풀어도 또 겹쳤어요", held_at=time.time())
                save(rec)
            out["held"].append((name, "겹침을 두 번 풀어도 또 겹쳤어요"))
    st.set("site_retry:%d" % int(jid), 0)
    for name, n in out["merged"]:
        st.note(jid, "자리에서 고친 것을 검토 뒤 %s 원본에 합쳤어요(파일 %d개). 문제가 생기면 '되돌리기'로 한 번에 돌릴 수 있어요." % (name, n), quiet=True)
    for name, why in out["held"]:
        st.note(jid, "%s: %s. 고친 것은 자리에 그대로 있어요('그래도 합치기' 또는 '버리기')." % (name, why), quiet=True)
    for name in out["empty"]:
        st.note(jid, "%s 자리에서 바뀐 것이 없어 자리를 치웠어요." % name, quiet=True)
    return {"tail": summary_tail(out)}


_starts = {}   # 일 번호 → 이번 차례 시작 시각 (install 의 run_one 이 적는다)


def _run_start(st, jid):
    if int(jid) in _starts:
        return _starts[int(jid)]
    try:
        v = st.get("guard_run:%d" % int(jid))
        if v:
            return float(v)
    except Exception as _oops_e:
        oops.note(_oops_e)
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
        try:
            if j and not is_fix(j) and j.get("kind") not in ("review", "quick") and j.get("need") == "code":
                for origin in _thread_origins(store, j):
                    try:
                        open_site(origin, jid, j.get("title") or "")
                    except Exception as _oops_e:
                        oops.note(_oops_e)
        except Exception as e:
            sys.stderr.write("[hub] site 시작: %s\n" % type(e).__name__)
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
                base += guide(j["id"])
        except Exception as e:
            sys.stderr.write("[hub] site 안내: %s\n" % type(e).__name__)
        return base

    hooks.post(worker_mod, "read_prompt", read_prompt, by="worksite")

    # (이어 하는 차례도 work.md 를 system 으로 다시 읽으니 안내가 늘 붙는다)

    # 4. plop 자기 코드(fixws): 검토가 '안 됨'이면 합치지 않고, 합칠 때마다 전·후를 적는다
    raw_fix_merge = worker._fix_merge

    def fix_merge(jid, j, text):
        since = _run_start(store, jid)
        if verify_state(jid, since) is False:
            rec = load(jid)
            rec["hub_held"] = {"at": time.time(), "why": "직접 돌려 본 검토에서 안 된 것이 남았어요"}
            save(rec)
            store.note(jid, "직접 돌려 본 검토에서 안 된 것이 남아 plop 원본에 합치지 않았어요. 고친 사본은 그대로 있어요('그래도 합치기' 또는 '버리기').", quiet=True)
            tails[int(jid)] = " · 원본에 합치지 않고 자리에 둠"
            return {"ok": True, "files": [], "conflicts": [], "broken": [], "gone": [], "py": False, "held": True}
        here = worker_mod.HERE
        before = hub_before(here, jid)
        res = raw_fix_merge(jid, j, text)
        try:
            if res and res.get("ok") and res.get("files"):
                hub_after(here, jid, before, res)
                rec = load(jid)
                if rec.pop("hub_held", None):
                    save(rec)
                tails[int(jid)] = " · 원본에 합침(되돌리기 가능)"
        except Exception as e:
            sys.stderr.write("[hub] site hub 기록: %s\n" % type(e).__name__)
        return res

    worker._fix_merge = fix_merge

    # 5. git 자리: worker 가 끝내기 직전에 worksite.after_job 을 부른다(worker.py 한 줄). 꼬리말은 끝낼 때 요약에 붙인다
    def finish_job(jid, summary, path, result_text=None, *a, **k):
        add = tails.pop(int(jid), "") + (getattr(worker, "_site_tail", {}) or {}).pop(int(jid), "")
        if add and add.strip(" ·") not in (summary or ""):
            return {"summary": (summary or "")[:240] + add}

    hooks.pre(store, "finish_job", finish_job, by="worksite")

    # 6. 검토 AI 에게 자리를 알려 준다
    try:
        import verify
        raw_vprompt = verify.prompt

        def vprompt(j, *a, **k):
            s = raw_vprompt(j, *a, **k)
            try:
                s += verify_note(j["id"])
            except Exception as _oops_e:
                oops.note(_oops_e)
            return s

        verify.prompt = vprompt
    except Exception as _oops_e:
        oops.note(_oops_e)

    # 7. 결과 화면 단추: 되돌리기 / 그래도 합치기 / 버리기
    try:
        import nextact
        def for_done(items, done, rep, ctx):
            try:
                jid = int(done.get("id"))
                if os.path.exists(rec_path(jid)):
                    items = items + buttons(jid)
            except Exception as _oops_e:
                oops.note(_oops_e)
            return items

        hooks.post(nextact, "for_done", for_done, by="worksite")
    except Exception as _oops_e:
        oops.note(_oops_e)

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
        if act == "undo":
            try:
                import config
                trash = os.path.join(HOME, "Work", config.get().get("trash") or "_정리대기")
            except Exception:
                trash = None
            res = undo(jid, trash=trash)
            for m in res["done"]:
                store.note(jid, "되돌리기: " + m, quiet=True)
            for m in res["failed"]:
                store.note(jid, "되돌리기: " + m, quiet=True)
            if res["py"]:
                worker.restart_wanted, worker.restart_since = jid, time.time()
                worker.wake.set()
            store.changed()
            return dict(res, status=status(jid))
        if act == "merge":
            out = {"merged": [], "held": [], "conflict": [], "empty": []}
            rec = load(jid)
            if rec.get("hub_held"):
                res = raw_fix_merge(jid, j, j.get("result_text") or "")
                rec = load(jid)
                rec.pop("hub_held", None)
                save(rec)
                if res and res.get("ok"):
                    out["merged"].append(("plop", len(res.get("files") or [])))
                else:
                    out["held"].append(("plop", "합치지 못했어요"))
            o2 = finish(jid, j.get("title") or "", time.time(), force=True)
            for k_ in out:
                out[k_] += o2[k_]
            for name, n in out["merged"]:
                store.note(jid, "그래도 합치기: %s 원본에 합쳤어요(파일 %d개)." % (name, n), quiet=True)
            for name, why in out["held"]:
                store.note(jid, "그래도 합치기: %s 는 %s." % (name, why), quiet=True)
            for name, files, site in out["conflict"]:
                store.note(jid, "그래도 합치기: %s 는 다른 작업과 겹쳐서 못 합쳤어요(%s). '이어서 말하기'로 겹침을 풀게 할 수 있어요." % (name, ", ".join(files[:4])), quiet=True)
            store.changed()
            return {"ok": bool(out["merged"]) and not out["conflict"], "result": {k_: v for k_, v in out.items()}, "status": status(jid)}
        if act == "drop":
            n = drop(jid)
            rec = load(jid)
            if rec.pop("hub_held", None):
                save(rec)
                try:
                    import fixws
                    fixws.drop(worker_mod.HERE, jid)
                    n += 1
                except Exception as _oops_e:
                    oops.note(_oops_e)
            store.note(jid, "자리에 둔 것을 합치지 않고 버렸어요." if n else "버릴 자리가 없어요.", quiet=True)
            store.changed()
            return {"ok": bool(n), "status": status(jid)}
        raise srv.Bad(400, "모르는 동작이에요.")

    srv.ROUTES += [(r"/site", "GET", r_list), (r"/site/(\d+)", "GET", r_get), (r"/site/(\d+)/(undo|merge|drop)", "POST", r_act)]

    # 9. 뒤에서: 끝난 일의 자리 치우기
    def loop():
        while True:
            time.sleep(1800)
            try:
                sweep(lambda i: (store.job(i) or {}).get("status") in (None, "done", "failed", "canceled"))
            except Exception as e:
                sys.stderr.write("[hub] site 치우기: %s\n" % type(e).__name__)

    threading.Thread(target=loop, daemon=True, name="site-sweep").start()
    return True


def buttons(jid):
    s = status(jid)
    if s["held"]:
        return [{"id": "site_merge", "label": "그래도 합치기", "do": "post", "url": "/site/%d/merge" % jid, "place": "row",
                 "ask": "검토에서 안 된 것이 남았는데도 원본에 합칠까요? 나중에 되돌리기로 돌릴 수 있어요."},
                {"id": "site_drop", "label": "버리기", "do": "post", "url": "/site/%d/drop" % jid, "place": "row",
                 "ask": "자리에 둔 고친 것을 합치지 않고 버릴까요?"}]
    if s["can_undo"]:
        return [{"id": "site_undo", "label": "되돌리기", "do": "post", "url": "/site/%d/undo" % jid, "place": "row",
                 "ask": "이 일이 원본에 넣은 것을 모두 원래대로 돌릴까요? 다른 작업이 그 뒤 같은 곳을 바꿨으면 그 곳은 그대로 둬요."}]
    return []


def _thread_origins(store, j):
    """같은 줄의 앞 일들이 쓰던 저장소(자리 기록 기준)."""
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
        r = open_site(argv[1], argv[2])
        if r.get("error"):
            print(r["error"])
            return 1
        print("자리: %s" % r["dir"])
        print("가지 %s · 원본 %s 의 %s 에서%s" % (r["branch"], r["origin"], r.get("base_branch") or "(가지 없음)",
                                         "" if r.get("new") else " · 앞서 열어 둔 자리"))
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
