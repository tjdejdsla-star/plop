# -*- coding: utf-8 -*-
"""덮어쓰기 지킴이 (guard-1203).

2026-12-03 22:03 사용자: "지금 좋아요랑 고칠곳 말하기밖에 없는데, 지금 이미 클로드로 만드는 게 덮어씌일 것 같아…
이런 경우를 대비해서 선택지를 주거나 다른 방안을 마련해 줘."

하는 일
  1. 알아내기  줄(스레드)이 다룬 git 저장소를 일의 기록에서 찾고, 같은 저장소의 다른 작업 폴더(worktree)·가지가
               이 일의 결과가 나온 뒤(또는 하는 동안) 바뀌었는지 본다. 다른 AI 가 그 폴더에서 돌고 있으면 '지금 손보는 중'.
  2. 카드      내 차례 카드(check·ship)에 clash{text, sub, ai[], live, overlap} 와 press(누르면 무엇을 하는지) 를 싣고,
               단추를 늘린다. check: 좋아요 / 고칠 곳 말하기 / [보류] / 반영하지 않고 끝내기.
               ship: (겹치면) 맞춰 올리기 / 보류 / 반영하지 않고 끝내기, (아니면) 올리기 / 나중에 / 반영하지 않고 끝내기.
               셋째 단추부터는 place "more" (옛 앱은 앞 둘만 보인다).
  3. 백업      일의 차례가 시작될 때 그 줄이 다룬 저장소의 가지 끝을 모두 적어 두고(data/guard/bak/*.json),
               저장 안 한 바뀜은 git stash create 로 커밋을 만들어 refs/plop/backup/<일>-<시각> 에 묶는다(작업 폴더는 그대로).
  4. AI 에게   work.md 끝에 [덮어쓰기 지킴] 안내. 다른 작업이 같은 앱을 바꿨으면 그 목록·겹치는 파일·지킬 것.
               '맞춰 올리기'를 골랐으면 최신 위에 다시 맞춰 올리라고, '반영하지 않고 끝내기'를 골랐으면 합치지 말라고.
  5. 훅        Claude 로 도는 일에는 PreToolUse 훅(guard_hook.py)을 --settings 에 더한다: 강제 올리기는 막고,
               다른 작업이 손보는 폴더에 처음 쓰려 하면 한 번 멈춰 까닭을 알린다. 처음 만지는 저장소는 그때 백업.

API
  POST /guard/hold   {"ref": "ask:N"|"mine:mN", "thread"?}   보류: 내 차례에서 내려 두고, 다른 작업이 조용해지면(또는 12시간 뒤) 다시 올린다
  POST /guard/unhold {"ref"}
  POST /guard/skip   {"ref", "thread"?}                     반영하지 않고 끝내기
  POST /guard/ship/<ask> {"how": "rebase"}                  최신 위에 맞춰 올리기(올리기 허락 + 맞추기 안내)
  GET  /guard/line/<줄>                                     그 줄의 겹침 상태와 백업(새로 살핀다)
  GET  /guard/backups?job=N                                 백업 목록
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210

import hooks   # 본체에 끼어드는 자리 (hooks.py)
import glob, hashlib, json, os, re, subprocess, sys, threading, time
_LSOF = "/usr/sbin/lsof" if os.path.exists("/usr/sbin/lsof") else "lsof"   # lsof-1211: plop 은 launchd 로 떠서 PATH 에 /usr/sbin 이 없음

HOME = os.path.expanduser("~")
HERE = os.path.dirname(os.path.abspath(__file__))
LIVE_SEC = 20 * 60          # 이 안에 바뀌었거나 AI 가 그 폴더에서 돌고 있으면 '지금 손보는 중'
SCAN_TTL = 90               # 살핀 결과를 이만큼 다시 쓴다
LOOP_EVERY = 120
HOLD_MAX = 12 * 3600        # 보류는 길어도 이만큼
QUIET_SEC = 20 * 60         # 다른 작업이 이만큼 조용하면 보류를 푼다
KEEP_BAK = 14 * 86400
MAX_FILES = 400
AI_PROCS = ("claude", "codex", "gemini", "xcodebuild", "swift-frontend")
_HUB_UP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))   # plop 폴더의 윗자리 (예: <작업실>/projects)
SKIP_PARTS = (os.path.join(_HUB_UP, os.path.basename(os.path.dirname(os.path.abspath(__file__)))) + "/",
              os.path.join(_HUB_UP, "plop-고치기사본") + "/", "/.claude/", "/Library/")   # plop 자기 코드·고치기 사본은 지키지 않음

HOLD = "guard_hold:%s"      # ref → {"at", "tid", "why"}
SKIP = "guard_skip:%d"      # 일 → {"at", "ref"}
REBASE = "guard_rebase:%d"  # 일 → {"at", "aid"}
RUN = "guard_run:%d"        # 일 → 이번 차례 시작 시각
CLASH = "guard_clash:%d"    # 일 → 하는 동안 겹친 것 {"at", "files", "who"}

ACT_SKIP = {"id": "skip", "label": "반영하지 않고 끝내기", "place": "more"}
ACT_HOLD = {"id": "hold", "label": "보류", "place": "more"}

_lock = threading.RLock()
_cache = {}                 # (tid, jid) → (at, result)
_watch = {}                 # (tid, jid) → since
_root_cache = {}            # dir → (top, common) | None
_wt_cache = {}              # common → (at, [worktree])
_trace_cache = {}           # jid → (key, text)
_proc_cache = {"at": 0.0, "v": []}
_tl = threading.local()
_SRV = {}


def _now():
    return time.time()


# ------------------------------------------------------------ git
def git(d, *args, timeout=8, inp=None):
    try:
        p = subprocess.run(["git", "-C", d] + [str(a) for a in args], capture_output=True, text=True, timeout=timeout,
                           input=inp, env=dict(os.environ, GIT_OPTIONAL_LOCKS="0", LC_ALL="C", GIT_TERMINAL_PROMPT="0"))
        return p.stdout if p.returncode == 0 else None
    except Exception:
        return None


def root_of(path):
    """경로 → (작업 폴더 맨 위, 저장소 공통 .git) 또는 None."""
    p = os.path.abspath(os.path.expanduser(str(path)))
    d = p if os.path.isdir(p) else os.path.dirname(p)
    probe = d
    for _ in range(40):
        if os.path.isdir(probe):
            break
        nxt = os.path.dirname(probe)
        if nxt == probe:
            return None
        probe = nxt
    d = probe
    with _lock:
        if d in _root_cache:
            return _root_cache[d]
    out = git(d, "rev-parse", "--show-toplevel", "--git-common-dir", timeout=4)
    got = None
    if out:
        ls = [x.strip() for x in out.splitlines() if x.strip()]
        if len(ls) >= 2:
            top = ls[0]
            common = ls[1] if os.path.isabs(ls[1]) else os.path.normpath(os.path.join(d, ls[1]))
            if top not in (HOME, HOME + "/Work"):   # 집 폴더·Work 전체를 저장소로 보지 않는다
                got = (top, os.path.realpath(common))
    with _lock:
        _root_cache[d] = got
    return got


def worktrees(common, any_top):
    """같은 저장소의 작업 폴더들 [{"dir", "head", "branch"}]."""
    with _lock:
        c = _wt_cache.get(common)
        if c and _now() - c[0] < 60:
            return c[1]
    out = git(any_top, "worktree", "list", "--porcelain", timeout=6) or ""
    wts, cur = [], {}
    for line in out.splitlines() + [""]:
        if not line.strip():
            if cur.get("dir") and os.path.isdir(cur["dir"]):
                wts.append(cur)
            cur = {}
        elif line.startswith("worktree "):
            cur = {"dir": line[9:].strip(), "head": "", "branch": ""}
        elif line.startswith("HEAD "):
            cur["head"] = line[5:].strip()
        elif line.startswith("branch "):
            cur["branch"] = line[7:].strip().replace("refs/heads/", "", 1)
    if not wts:
        wts = [{"dir": any_top, "head": "", "branch": ""}]
    with _lock:
        _wt_cache[common] = (_now(), wts)
    return wts


# ------------------------------------------------------------ 일의 기록 → 저장소
_PATH = re.compile(r"(?:(?<=[\s\"'=(:,\[])|^)((?:/Users/|~/)[^\s\"'`;|&)<>\]\\]+)", re.M)


def traces(store, j):
    """일이 다룬 경로가 나오는 글: 확인 기록 + Claude 대화 기록(appupdate.job_traces) + 결과 글 + 실행 출력(다른 AI)."""
    jid = int(j["id"])
    key = (j.get("status"), j.get("finished"), j.get("session_id"))
    with _lock:
        c = _trace_cache.get(jid)
        if c and c[0] == key and j.get("status") not in ("running", "planning"):
            return c[1]
    parts = []
    try:
        import appupdate
        parts.append(appupdate.job_traces(store, j))
    except Exception as _oops_e:
        oops.note(_oops_e)
    for k in ("result_text", "path", "summary"):
        if j.get(k):
            parts.append(str(j[k])[-20000:])
    try:
        data = _data_dir()
        f = os.path.join(data, "run", "live", str(jid), "out.jsonl")
        if os.path.exists(f):
            with open(f, "rb") as fh:
                fh.seek(max(0, os.path.getsize(f) - 2_000_000))
                parts.append(fh.read().decode("utf-8", "replace"))
    except Exception as _oops_e:
        oops.note(_oops_e)
    text = "\n".join(p for p in parts if p)
    with _lock:
        _trace_cache[jid] = (key, text)
    return text


def tops_in(text):
    """글에 나온 경로 → {작업 폴더 맨 위: 공통 .git}."""
    out, seen = {}, set()
    for m in _PATH.finditer(text or ""):
        p = m.group(1).rstrip(".,:)")
        p = p.replace("\\/", "/")
        if p.startswith("~/"):
            p = HOME + p[1:]
        if any(s in p + "/" for s in SKIP_PARTS):
            continue
        d = p if os.path.isdir(p) else os.path.dirname(p)
        if d in seen:
            continue
        seen.add(d)
        if len(seen) > 300:
            break
        r = root_of(p)
        if r:
            out[r[0]] = r[1]
    return out


def _data_dir():
    srv = _SRV.get("srv")
    if srv is not None and getattr(srv, "DATA", None):
        return srv.DATA
    return os.environ.get("HUB_DATA") or os.path.join(HERE, "data")


# ------------------------------------------------------------ 다른 작업 살피기
def ai_cwds():
    """돌고 있는 AI·빌드 프로세스의 작업 폴더."""
    with _lock:
        if _now() - _proc_cache["at"] < 30:
            return _proc_cache["v"]
    cmd = [_LSOF, "-a", "-d", "cwd", "-Fn"]
    for n in AI_PROCS:
        cmd += ["-c", n]
    v = []
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=6)
        v = [ln[1:] for ln in p.stdout.splitlines() if ln.startswith("n/")]
    except Exception:
        v = []
    with _lock:
        _proc_cache.update(at=_now(), v=v)
    return v


def _ai_of_branch(store, br, trailer=""):
    if re.search(r"claude", trailer or "", re.I) or br.startswith("claude/"):
        return "claude"
    if re.search(r"codex|openai", trailer or "", re.I) or br.startswith("codex/"):
        return "codex"
    if re.search(r"gemini", trailer or "", re.I):
        return "gemini"
    m = re.search(r"plop-(\d+)", br)
    if m and store is not None:
        try:
            j = store.job(int(m.group(1))) or {}
            return j.get("engine") or None
        except Exception:
            return None
    return None


def _dirty(top, since):
    """저장 안 한 바뀜 가운데 since 뒤에 고친 것 [(상대 경로, 고친 때)]."""
    out = git(top, "status", "--porcelain", "-z", "--untracked-files=normal", timeout=8)
    if not out:
        return []
    got = []
    items = out.split("\0")
    i = 0
    while i < len(items):
        it = items[i]
        i += 1
        if len(it) < 4:
            continue
        code, rel = it[:2], it[3:]
        if code[0] in "RC":
            i += 1   # 옛 이름
        try:
            mt = os.path.getmtime(os.path.join(top, rel))
        except OSError:
            mt = 0
        if mt >= since:
            got.append((rel, mt))
        if len(got) >= MAX_FILES:
            break
    return got


_MUTATE = re.compile(r"\bgit\b[^;&|\n]*\b(commit|push|reset|checkout|restore|clean|merge|rebase|cherry-pick|stash|am|apply|switch|pull|revert|add|worktree)\b"
                    r"|(^|[\s;&|(])(rm|mv|cp|rsync|tee|truncate|ditto|xcodebuild|swift|make|npm|pnpm|yarn)\s|sed\s+-i|\s>>?\s*[\w~/\"'.]")
_CD = re.compile(r"(?:^|[;&|(]\s*)cd\s+(\"[^\"]+\"|'[^']+'|[^\s;&|]+)|\bgit\s+-C\s+(\"[^\"]+\"|'[^']+'|[^\s;&|]+)")


def touched_tops(store, j):
    """일이 실제로 고친 작업 폴더 {top: common}. 읽기만 한 곳은 뺀다.
    Claude 기록의 도구 입력: Edit·Write·MultiEdit 의 file_path, 바꾸는 명령(Bash)의 cd·git -C·경로. 그리고 결과 글에 적힌 경로.
    다른 AI(기록이 없는 것)는 실행 출력에 나온 경로."""
    jid = int(j["id"])
    key = ("t", j.get("status"), j.get("finished"), j.get("session_id"))
    with _lock:
        c = _trace_cache.get(("tops", jid))
        if c and c[0] == key and j.get("status") not in ("running", "planning"):
            return c[1]
    paths = []
    raw = ""
    try:
        import appupdate
        raw = appupdate.job_traces(store, j) or ""
    except Exception:
        raw = ""
    for line in raw.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if not isinstance(d, dict):
            continue
        fp = d.get("file_path") or d.get("notebook_path")
        if fp and any(k in d for k in ("old_string", "content", "edits", "new_source")):
            paths.append(str(fp))
        cmd = d.get("command")
        if isinstance(cmd, str) and _MUTATE.search(cmd):
            for m in _CD.finditer(cmd):
                x = (m.group(1) or m.group(2) or "").strip("\"'")
                if x.startswith(("/", "~")):
                    paths.append(x)
            paths += [m.group(1) for m in _PATH.finditer(cmd)]
    text = "\n".join(paths)
    for k in ("result_text", "summary", "path"):
        if j.get(k):
            text += "\n" + str(j[k])[-20000:]
    if (j.get("engine") or "claude") != "claude":
        try:
            f = os.path.join(_data_dir(), "run", "live", str(jid), "out.jsonl")
            if os.path.exists(f):
                with open(f, "rb") as fh:
                    fh.seek(max(0, os.path.getsize(f) - 2_000_000))
                    text += "\n" + fh.read().decode("utf-8", "replace")
        except Exception as _oops_e:
            oops.note(_oops_e)
    tops = tops_in(text)
    with _lock:
        _trace_cache[("tops", jid)] = (key, tops)
    return tops


def own_dirs(store, tid, jobs, fam=None):
    """이 줄이 고친 작업 폴더 {top: common}."""
    out = {}
    for j in jobs[-12:]:
        try:
            out.update(touched_tops(store, j))
        except Exception:
            continue
    return out


def _windows(store, fam):
    """이 줄의 일이 돌던 때 [(시작, 끝)]."""
    out = []
    for i in fam or []:
        try:
            j = store.job(int(i)) or {}
        except Exception:
            continue
        if j.get("started"):
            out.append((float(j["started"]) - 60, float(j.get("finished") or _now()) + 60))
    return out


def scan(store, tid, since, fam=None, jobs=None, tops=None):
    """줄 하나의 겹침 상태.
    {"repos": [{"top", "name"}], "busy", "live", "at", "who": [...], "files_n", "overlap": [...], "since", "own": [dir]}
    내 것: plop-<이 줄의 일> 가지와 그 작업 폴더, 그 가지에 이미 들어간 커밋, 이 줄의 일이 돌던 때 이 줄이 고친 폴더에서 생긴 바뀜.
    남의 것: 그 밖에 since 뒤로 움직인 가지의 커밋(claude/·codex/ 가지는 늘 남의 것), 다른 작업 폴더의 저장 안 한 바뀜, 그 폴더에서 도는 AI."""
    if jobs is None or fam is None:
        import flow
        if jobs is None:
            jobs = flow._jobs(store, tid)
        if fam is None:
            fam = flow._family(store, jobs) if jobs else []
    tops = tops if tops is not None else own_dirs(store, tid, jobs, fam)
    res = {"repos": [], "busy": False, "live": False, "at": 0, "who": [], "files_n": 0, "overlap": [], "since": since,
           "own": sorted(tops), "checked": _now()}
    if not tops:
        return res
    groups = {}
    for top, common in tops.items():
        groups.setdefault(common, []).append(top)
    plop_br = re.compile(r"(^|/)(feat/)?plop-(%s)(\D|$)" % "|".join(str(i) for i in fam)) if fam else None
    try:   # site-1211(180·56) 이름을 바꾸거나 접두가 다른 가지도 이 줄의 것(자리 기록의 가지 이름)
        import worksite as _ws
        _nm = sorted({s["branch"] for i in fam for s in _ws.load(i).get("sites") or [] if s.get("branch")}) if fam else []
        if _nm:
            plop_br = re.compile(r"(^|/)(feat/)?plop-(%s)(\D|$)|(^|/)(%s)$" % ("|".join(str(i) for i in fam), "|".join(re.escape(n) for n in _nm)))
    except Exception as _oops_e:
        oops.note(_oops_e)
    wins = _windows(store, fam)

    def in_win(ts):
        return any(a <= ts <= b for a, b in wins)

    cwds = ai_cwds()
    now = _now()
    for common, mine in groups.items():
        wts = worktrees(common, mine[0])
        touched = set(os.path.realpath(t) for t in mine)
        own_wt, own_br = set(), set()
        for w in wts:
            if plop_br and plop_br.search(w["branch"] or ""):
                own_wt.add(os.path.realpath(w["dir"]))
                own_br.add(w["branch"])
        name = os.path.basename(min(mine, key=len))
        res["repos"].append({"top": min(mine, key=len), "name": name, "common": common})
        theirs_files, mine_files = set(), set()
        refs = git(mine[0], "for-each-ref", "--format=%(refname)%09%(committerdate:unix)%09%(objectname)",
                   "refs/heads", "refs/remotes", timeout=6) or ""
        rows = []
        for line in refs.splitlines():
            try:
                ref, ts, sha = line.split("\t")
                ts = float(ts)
            except ValueError:
                continue
            short = re.sub(r"^refs/(heads|remotes/[^/]+)/", "", ref)
            if short != "HEAD" and ts >= since:
                rows.append((ref, short, ts, sha))
        own_tips = [sha for ref, short, ts, sha in rows if short in own_br or (plop_br and plop_br.search(short))]
        own_commits = set((git(mine[0], "rev-list", "--since=@%d" % int(since - 86400), *own_tips, timeout=8) or "").split()) if own_tips else set()
        seen_br = set()
        for ref, short, ts, sha in rows:
            is_own = short in own_br or (plop_br and plop_br.search(short))
            log = git(mine[0], "log", "--since=@%d" % int(since), "--format=%x01%H%x09%ct%x09%(trailers:key=Co-Authored-By,valueonly,separator=%x2C)",
                      "--name-only", "-n", "60", sha, timeout=8) or ""
            other_kind = short.startswith(("claude/", "codex/"))
            files, trailer, last = set(), "", 0
            for blk in log.split("\x01")[1:]:
                head, _, rest = blk.partition("\n")
                bits = head.split("\t")
                if len(bits) < 2:
                    continue
                h, t0, tr = bits[0], bits[1], (bits[2] if len(bits) > 2 else "")
                try:
                    t0 = float(t0)
                except ValueError:
                    continue
                fs = set(x.strip() for x in rest.splitlines() if x.strip())
                if is_own or h in own_commits or (in_win(t0) and not other_kind):
                    mine_files |= fs
                    continue
                last = max(last, t0)
                trailer = trailer or tr
                files |= fs
            if is_own or not last:
                continue
            if short in seen_br:
                continue
            seen_br.add(short)
            theirs_files |= files
            res["who"].append({"kind": "branch", "name": short, "at": last, "ai": _ai_of_branch(store, short, trailer), "files": len(files)})
        for w in wts:
            rd = os.path.realpath(w["dir"])
            d = _dirty(w["dir"], since)
            live_proc = any(c == rd or c.startswith(rd + "/") for c in cwds)
            if rd in own_wt:
                mine_files |= set(r for r, _ in d)
                continue
            if rd in touched:   # 이 줄이 고친 폴더: 이 줄의 일이 돌던 때 바뀐 것은 내 것
                mine_files |= set(r for r, mt in d if in_win(mt))
                d = [(r, mt) for r, mt in d if not in_win(mt)]
            if not d and not live_proc:
                continue
            last = max([mt for _, mt in d] or [0])
            theirs_files |= set(r for r, _ in d)
            res["who"].append({"kind": "edit", "name": os.path.basename(w["dir"]), "branch": w.get("branch") or "",
                               "dir": w["dir"], "at": last or now, "files": len(d), "running": live_proc,
                               "ai": _ai_of_branch(store, w.get("branch") or "")})
        res["files_n"] += len(theirs_files)
        res["overlap"] += sorted(theirs_files & mine_files)[:50]
    if res["who"]:
        res["busy"] = True
        res["at"] = max(float(w.get("at") or 0) for w in res["who"])
        res["live"] = any(w.get("running") for w in res["who"]) or now - res["at"] < LIVE_SEC
        res["who"].sort(key=lambda w: -float(w.get("at") or 0))
        res["who"] = res["who"][:8]
    return res


# ------------------------------------------------------------ 화면 글
def ago(ts):
    s = max(0, _now() - float(ts or 0))
    if s < 90:
        return "방금"
    if s < 3600:
        return "%d분 전" % (s // 60)
    if s < 86400:
        return "%d시간 전" % (s // 3600)
    return "%d일 전" % (s // 86400)


def clash_of(g):
    """scan 결과 → 카드에 싣는 clash. 겹침이 없으면 None."""
    if not g or not g.get("busy"):
        return None
    live = bool(g.get("live"))
    if not live and not g.get("overlap"):
        return None   # 지난 바뀜이 이 결과와 겹치지 않으면 카드에는 알리지 않는다(AI 안내에는 남는다)
    text = "같은 앱을 다른 작업이 지금 손보고 있어요" if live else "이 결과가 나온 뒤 다른 작업이 같은 앱을 바꿨어요"
    bits = [ago(g.get("at"))]
    if g.get("overlap"):
        bits.append("겹치는 파일 %d개" % len(g["overlap"]))
    ais = []
    for w in g.get("who") or []:
        a = w.get("ai")
        if a and a not in ais:
            ais.append(a)
    return {"text": text, "sub": " · ".join(bits), "ai": ais[:3], "live": live, "overlap": len(g.get("overlap") or []),
            "at": g.get("at")}


def press_of(kind, clash):
    if kind == "check":
        return "좋아요는 확인했다는 표시만 해요. 앱이나 파일은 바뀌지 않아요."
    if kind == "ship":
        if clash:
            return "맞춰 올리기는 다른 작업이 바꾼 것을 그대로 두고, 최신 위에 이 결과만 얹어서 올려요. 올리기 전 상태는 백업해 둬요."
        return "올리기 전 상태는 백업해 둬요. 그사이 다른 작업이 같은 앱을 바꿨으면 최신 위에 맞춰서 올려요."
    return None


def decorate_need(n, tid, clash, held_ok=True):
    """need 에 clash·press·단추를 더한다."""
    kind = n.get("kind")
    ref = n.get("ref")
    body = {"ref": ref, "thread": tid}
    acts = [dict(a) for a in (n.get("acts") or [])]
    skip = dict(ACT_SKIP, call={"path": "/guard/skip", "body": body})
    hold = dict(ACT_HOLD, call={"path": "/guard/hold", "body": body})
    if kind == "ship":
        aid = ref.split(":", 1)[1] if ref and ref.startswith("ask:") else None
        if clash and aid:
            hold2 = {k: v for k, v in hold.items() if k != "place"}
            acts = [{"id": "rebase", "label": "맞춰 올리기", "call": {"path": "/guard/ship/%s" % aid, "body": {"how": "rebase"}}},
                    hold2, skip]
        else:
            acts = acts[:2] + [skip]
    elif kind == "check":
        acts = acts[:2] + ([hold] if clash and held_ok else []) + [skip]
    n["acts"] = acts
    if clash:
        n["clash"] = clash
    p = press_of(kind, clash)
    if p:
        n["press"] = p
    return n


# ------------------------------------------------------------ 백업
def backup(top, jid, why="start", data_dir=None):
    """가지 끝을 모두 적어 두고, 저장 안 한 바뀜은 stash create 커밋을 refs/plop/backup 에 묶는다. 작업 폴더는 건드리지 않는다."""
    data_dir = data_dir or _data_dir()
    now = _now()
    head = (git(top, "rev-parse", "HEAD", timeout=4) or "").strip()
    if not head:
        return None
    branch = (git(top, "rev-parse", "--abbrev-ref", "HEAD", timeout=4) or "").strip()
    refs = {}
    for line in (git(top, "for-each-ref", "--format=%(refname)%09%(objectname)", "refs/heads", "refs/remotes", timeout=6) or "").splitlines():
        if "\t" in line:
            k, v = line.split("\t", 1)
            refs[k] = v
    wip = None
    st = git(top, "status", "--porcelain", "--untracked-files=no", timeout=8)
    if st and st.strip():
        sha = (git(top, "stash", "create", "plop 백업 일 %s (%s)" % (jid, why), timeout=20) or "").strip()
        if re.match(r"^[0-9a-f]{40}$", sha):
            ref = "refs/plop/backup/%s-%d" % (jid, int(now))
            if git(top, "update-ref", ref, sha, timeout=4) is not None:
                wip = ref
    rec = {"at": now, "job": jid, "why": why, "top": top, "head": head, "branch": branch, "wip": wip, "refs": refs}
    d = os.path.join(data_dir, "guard", "bak")
    os.makedirs(d, exist_ok=True)
    name = "%s-%d-%s.json" % (jid, int(now * 1000), hashlib.sha1(top.encode("utf-8")).hexdigest()[:8])
    f = os.path.join(d, name)
    safefile.write_json(f, rec)
    rec["file"] = f
    return rec


def backups(jid=None, data_dir=None, n=30):
    d = os.path.join(data_dir or _data_dir(), "guard", "bak")
    pat = "%s-*.json" % jid if jid is not None else "*.json"
    out = []
    for f in sorted(glob.glob(os.path.join(d, pat)), key=os.path.getmtime, reverse=True)[:n]:
        try:
            with open(f, encoding="utf-8") as fh:
                r = json.load(fh)
            out.append({"at": r.get("at"), "job": r.get("job"), "why": r.get("why"), "top": r.get("top"), "head": r.get("head"),
                        "branch": r.get("branch"), "wip": r.get("wip"), "file": f, "refs": len(r.get("refs") or {})})
        except Exception:
            continue
    return out


def prune(data_dir=None):
    d = os.path.join(data_dir or _data_dir(), "guard", "bak")
    cut = _now() - KEEP_BAK
    for f in glob.glob(os.path.join(d, "*.json")):
        try:
            if os.path.getmtime(f) < cut:
                with open(f, encoding="utf-8") as fh:
                    r = json.load(fh)
                if r.get("wip") and r.get("top") and os.path.isdir(r["top"]):
                    git(r["top"], "update-ref", "-d", r["wip"], timeout=4)
                os.remove(f)
        except Exception:
            continue


# ------------------------------------------------------------ AI 에게 주는 안내
GENERIC = ("\n\n[덮어쓰기 지킴]\n"
           "- git 저장소에서는 강제 올리기(push --force), reset --hard, 남이 고친 것을 지우는 checkout·restore·clean 을 쓰지 않아요. "
           "올리거나 합칠 때는 최신을 받아 그 위에 맞춰요. 시작 전 상태는 plop 이 백업해 둬요.\n")


def guide_text(g, owner="사용자", rebase=False, skipped=None, baks=None):
    out = GENERIC
    if skipped:
        out += ("- %s 님이 이 줄의 앞 결과(일 %s)는 반영하지 않기로 했어요. 그 결과를 다른 가지·판·운영에 합치거나 올리지 마세요. "
                "다시 반영해 달라고 하면 그때 해요.\n" % (owner, ", ".join(str(x) for x in skipped)))
    if rebase:
        out += ("- %s 님이 '맞춰 올리기'를 골랐어요. 올리기 전에 원격까지 최신을 받아(fetch) 이 일의 바뀜만 그 위에 다시 얹고"
                "(rebase 또는 merge), 다른 작업이 바꾼 것이 빠지지 않았는지 확인한 뒤 빌드·올리기를 해요.\n" % owner)
    if g and g.get("busy"):
        out += "- 이 일과 같은 저장소를 다른 작업도 바꾸고 있어요%s:\n" % (" (지금 손보는 중)" if g.get("live") else "")
        for w in (g.get("who") or [])[:6]:
            if w["kind"] == "branch":
                out += "  · 가지 %s: %s, 커밋 속 파일 %d개\n" % (w["name"], ago(w.get("at")), w.get("files") or 0)
            else:
                out += "  · 작업 폴더 %s (가지 %s): 저장 안 한 바뀜 %d개, %s%s\n" % (
                    w.get("dir"), w.get("branch") or "-", w.get("files") or 0, ago(w.get("at")), ", 지금 AI 가 그 폴더에서 돌고 있음" if w.get("running") else "")
        if g.get("overlap"):
            out += "  · 이 일과 겹치는 파일: %s\n" % ", ".join(g["overlap"][:12])
        out += ("  지킬 것: 위 작업 폴더는 읽기만 해요(고치거나 git 으로 바꾸지 않기). 같은 가지에 올릴 때는 최신을 받아 그 위에 맞추고, "
                "겹치는 파일은 양쪽 바뀜을 모두 살려 합쳐요. 어느 쪽을 버려야 할지 판단이 서지 않으면 멈추고 결과 끝 '확인할 것'에 무엇이 겹쳤는지 적어요. "
                "아이폰·TestFlight 판은 최신 위에 맞춘 것으로만 만들고, 다른 작업이 넣은 더 새 판보다 옛 판을 올리지 않아요.\n")
    if baks:
        out += "- 되돌릴 자리(이번 차례 시작 전): %s\n" % "; ".join(
            "%s 의 %s%s" % (b["top"], (b.get("head") or "")[:10], (" + 저장 안 한 바뀜 " + b["wip"]) if b.get("wip") else "") for b in baks[:4])
    return out


# ------------------------------------------------------------ 줄·일 잇기
def job_of_ref(store, ref):
    try:
        kind, _, v = str(ref or "").partition(":")
        if kind == "ask":
            a = store.ask(int(v)) or {}
            return a.get("job_id")
        if kind == "mine":
            m = store.mine(int(v.lstrip("m"))) or {}
            return m.get("job_id")
    except Exception:
        return None
    return None


def since_of(store, jid):
    if not jid:
        return _now() - LIVE_SEC
    try:
        r = store.get(RUN % int(jid))
        if r:
            return float(r)
        j = store.job(int(jid)) or {}
        return float(j.get("started") or j.get("created") or (_now() - LIVE_SEC))
    except Exception:
        return _now() - LIVE_SEC


def held(store, ref):
    try:
        h = store.get(HOLD % ref)
    except Exception:
        return False
    return bool(h and _now() - float(h.get("at") or 0) < HOLD_MAX)


def cached(store, tid, jid):
    key = (int(tid), int(jid or 0))
    with _lock:
        c = _cache.get(key)
        _watch[key] = _now()
    if c:
        if _now() - c[0] > SCAN_TTL:
            _kick(store, key)
        return c[1]
    _kick(store, key)
    return None


_running = set()


def _kick(store, key):
    with _lock:
        if key in _running:
            return
        _running.add(key)

    def go():
        try:
            refresh(store, key[0], key[1] or None)
        finally:
            with _lock:
                _running.discard(key)
    threading.Thread(target=go, daemon=True, name="guard-scan").start()


def refresh(store, tid, jid):
    key = (int(tid), int(jid or 0))
    old = (_cache.get(key) or (0, None))[1]
    try:
        g = scan(store, int(tid), since_of(store, jid))
    except Exception as e:
        sys.stderr.write("[hub] guard scan: %s %s\n" % (type(e).__name__, str(e)[:160]))
        return None
    with _lock:
        _cache[key] = (_now(), g)
    if bool((old or {}).get("busy")) != bool(g.get("busy")) or bool((old or {}).get("live")) != bool(g.get("live")) or old is None and g.get("busy"):
        try:
            import flow
            flow.bump()
            store.changed()
        except Exception as _oops_e:
            oops.note(_oops_e)
    return g


# ------------------------------------------------------------ 붙이기
def install(srv):
    """server 모듈. flow.install 뒤에 부른다."""
    import flow
    import worker as worker_mod
    store, H = srv.STORE, srv.H
    _SRV.update(srv=srv)
    worker = srv.WORKER
    fix_tag = getattr(worker_mod, "PLOPFIX_TAG", "[플롭 고치기] ")
    conf = {}
    try:
        import config
        conf = config.get().get("guard") or {}
    except Exception as _oops_e:
        oops.note(_oops_e)
    if conf.get("off"):
        return False

    def owner():
        try:
            import config
            return config.owner_name()
        except Exception:
            return "사용자"

    def is_fix(j):
        return str(j.get("body") or "").startswith(fix_tag) or str(j.get("raw") or "").startswith(fix_tag)

    # ---- 1. 카드: clash·press·단추
    raw_need = flow._need

    def need(st, jobs, fam):
        n = raw_need(st, jobs, fam)
        if not n or n.get("kind") not in ("ship", "check"):
            return n
        try:
            if held(st, n.get("ref")):
                return None
            tid = flow._thread_of_job(st, jobs[0]["id"]) or 0
            jid = job_of_ref(st, n.get("ref")) or jobs[-1]["id"]
            g = cached(st, tid, jid) if tid else None
            return decorate_need(n, tid, clash_of(g))
        except Exception as e:
            sys.stderr.write("[hub] guard need: %s %s\n" % (type(e).__name__, str(e)[:160]))
            return n

    flow._need = need

    # ---- 2. 차례 시작: 백업, 안내
    def run_one(raw_run_one, jid, *a, **k):   # c2-1210 끼울 자리 worker._run_one
        j = store.job(jid) or {}
        _tl.g = None
        _tl.baks = []
        _tl.job = j
        if j and not is_fix(j) and j.get("kind") not in ("review", "quick"):
            try:
                start = _now()
                store.set(RUN % int(jid), start)
                tid = flow._thread_of_job(store, jid)
                jobs = flow._jobs(store, tid) if tid else [j]
                prev = [x for x in jobs if x["id"] != jid and x.get("finished")]
                tops = own_dirs(store, tid, jobs)
                d = os.path.join(_data_dir(), "guard", "run")
                os.makedirs(d, exist_ok=True)
                with open(os.path.join(d, str(jid)), "w", encoding="utf-8") as fh:   # 훅이 읽는다: 차례 시작 시각, 이 줄이 다루던 작업 폴더
                    json.dump({"at": start, "own": sorted(tops)}, fh, ensure_ascii=False)
                for top in list(tops)[:6]:
                    try:
                        b = backup(top, jid, "차례 시작")
                        if b:
                            _tl.baks.append(b)
                    except Exception as e:
                        sys.stderr.write("[hub] guard backup: %s\n" % type(e).__name__)
                if tops:
                    since = max([float(x.get("finished") or 0) for x in prev] or [_now() - LIVE_SEC])
                    fam = flow._family(store, jobs) if tid else [jid]
                    _tl.g = scan(store, tid or 0, since, fam=fam, jobs=jobs, tops=tops)
                    if _tl.g.get("busy"):
                        store.note(jid, "같은 앱을 다른 작업도 바꾸고 있어서, 그 바뀜을 지키며 이어 하라고 일러 뒀어요.", quiet=True)
            except Exception as e:
                sys.stderr.write("[hub] guard 시작: %s %s\n" % (type(e).__name__, str(e)[:160]))
        try:
            return raw_run_one(jid, *a, **k)
        finally:
            _tl.job = None

    hooks.around(worker, "_run_one", run_one, by="guard")

    def read_prompt(base, name):
        try:
            j = getattr(_tl, "job", None)
            if name == "work.md" and j and not is_fix(j) and j.get("kind") not in ("review", "quick"):
                tid = flow._thread_of_job(store, j["id"])
                jobs = flow._jobs(store, tid) if tid else [j]
                skipped = [x["id"] for x in jobs if store.get(SKIP % int(x["id"]))]
                rb = store.get(REBASE % int(j["id"]))
                rebase = bool(rb and _now() - float(rb.get("at") or 0) < 86400 and str(j.get("followup") or "").startswith("[올리기 허락]"))
                base += guide_text(getattr(_tl, "g", None), owner(), rebase=rebase, skipped=skipped, baks=getattr(_tl, "baks", None))
        except Exception as e:
            sys.stderr.write("[hub] guard 안내: %s\n" % type(e).__name__)
        return base

    hooks.post(worker_mod, "read_prompt", read_prompt, by="guard")

    # ---- 3. 끝날 때: 하는 동안 다른 작업이 같은 파일을 바꿨는지
    def finish_job(_out, jid, summary, path, result_text=None, *a, **k):
        def later():
            try:
                time.sleep(4)
                tid = flow._thread_of_job(store, jid)
                if not tid:
                    return
                g = refresh(store, tid, jid)
                if g and g.get("busy"):
                    store.set(CLASH % int(jid), {"at": _now(), "files": (g.get("overlap") or [])[:20],
                                                 "who": [w.get("name") for w in g.get("who") or []][:6]})
                    if g.get("overlap"):
                        store.note(jid, "이 일을 하는 동안 다른 작업도 같은 파일 %d개를 바꿨어요." % len(g["overlap"]), quiet=True)
            except Exception as e:
                sys.stderr.write("[hub] guard 끝: %s %s\n" % (type(e).__name__, str(e)[:160]))
        threading.Thread(target=later, daemon=True, name="guard-finish").start()

    hooks.post(store, "finish_job", finish_job, by="guard")

    # ---- 4. 훅: Claude 로 도는 일에 PreToolUse 훅을 더한다
    try:
        import kit
        raw_ps = kit.plugin_settings

        def plugin_settings(info, text="", names=None, c=None):
            s = raw_ps(info, text, names, c)
            try:
                jid = int((info or {}).get("id") or 0)
                if not jid or is_fix(info or {}) or conf.get("hook_off"):
                    return s
                base = json.loads(s) if s else {}
                cmd = "%s %s %d %s" % (_q(sys.executable or "python3"), _q(os.path.join(HERE, "guard_hook.py")), jid, _q(_data_dir()))
                hook = {"matcher": "Edit|Write|MultiEdit|NotebookEdit|Bash", "hooks": [{"type": "command", "command": cmd, "timeout": 20}]}
                hk = base.setdefault("hooks", {})
                hk["PreToolUse"] = list(hk.get("PreToolUse") or []) + [hook]
                return json.dumps(base, ensure_ascii=False)
            except Exception:
                return s

        kit.plugin_settings = plugin_settings
    except Exception as e:
        sys.stderr.write("[hub] guard 훅: %s\n" % type(e).__name__)

    # ---- 5. 결과 화면 '올리기' 단추: 반영하지 않기로 한 일에는 두지 않는다
    try:
        import nextact
        def for_done(items, done, rep, ctx):
            try:
                if store.get(SKIP % int(done.get("id"))):
                    items = [b for b in items if b.get("id") != "ship"]
            except Exception as _oops_e:
                oops.note(_oops_e)
            return items

        hooks.post(nextact, "for_done", for_done, by="guard")
    except Exception as _oops_e:
        oops.note(_oops_e)

    # ---- 6. 주소
    def _ref(h):
        d = h.body() or {}
        ref = str(d.get("ref") or "")
        if not re.match(r"^(ask:\d+|mine:m?\d+)$", ref):
            raise srv.Bad(400, "ref 는 \"ask:N\" 또는 \"mine:mN\" 이어야 해요.")
        return ref, d

    def r_hold(h, qs, *g):
        ref, d = _ref(h)
        jid = job_of_ref(store, ref)
        tid = d.get("thread") or (flow._thread_of_job(store, jid) if jid else None)
        store.set(HOLD % ref, {"at": _now(), "tid": tid, "job": jid, "why": "user"})
        if jid:
            store.note(jid, "미뤄 뒀어요. 다른 일이 조용해지면 다시 알릴게요.", quiet=True)
        flow.bump()
        store.changed()
        return {"ok": True, "ref": ref, "until": "quiet"}

    def r_unhold(h, qs, *g):
        ref, d = _ref(h)
        store.set(HOLD % ref, None)
        flow.bump()
        store.changed()
        return {"ok": True, "ref": ref}

    def r_skip(h, qs, *g):
        ref, d = _ref(h)
        jid = job_of_ref(store, ref)
        kind, _, v = ref.partition(":")
        if kind == "ask":
            a = store.ask(int(v)) or {}
            if a.get("status") == "pending":
                store.decide(int(v), False, note="반영하지 않고 끝내기")
            if jid:
                store.set("ship_quiet:%d" % int(jid), None)
        else:
            store.x("UPDATE mine SET status='dropped', done_at=? WHERE id=?", (_now(), int(v.lstrip("m"))))
        if jid:
            store.set(SKIP % int(jid), {"at": _now(), "ref": ref})
            store.note(jid, "반영하지 않고 끝냈어요. 이 결과는 다른 곳에 합치거나 올리지 않아요.", quiet=True)
        store.set(HOLD % ref, None)
        tid = d.get("thread") or (flow._thread_of_job(store, jid) if jid else None)
        if tid:
            try:
                store.x("UPDATE threads SET seen_at=? WHERE id=?", (_now() + 1, int(tid)))
            except Exception as _oops_e:
                oops.note(_oops_e)
        flow.bump()
        store.changed()
        return {"ok": True, "ref": ref, "job": jid}

    def r_ship(h, qs, aid):
        d = h.body() or {}
        a = store.ask(int(aid)) or {}
        if not a or a.get("status") != "pending":
            raise srv.Bad(409, "이미 답했거나 없는 확인이에요.")
        jid = a.get("job_id")
        if jid and d.get("how") == "rebase":
            store.set(REBASE % int(jid), {"at": _now(), "aid": int(aid)})
            store.note(jid, "맞춰 올리기: 다른 작업이 바꾼 것을 지키며 최신 위에 맞춰 올려요.", quiet=True)
        store.set(HOLD % ("ask:%s" % aid), None)
        if not store.decide(int(aid), True):
            raise srv.Bad(409, "이미 답했거나 없는 확인이에요.")
        worker.wake.set()
        return {"ok": True, "job": jid}

    def r_line(h, qs, tid):
        jobs = flow._jobs(store, int(tid))
        jid = jobs[-1]["id"] if jobs else None
        g = refresh(store, int(tid), jid) if jobs else None
        fam = flow._family(store, jobs) if jobs else []
        return {"thread": int(tid), "job": jid, "scan": g, "clash": clash_of(g),
                "backups": [b for jj in fam[-6:] for b in backups(jj, n=5)]}

    def r_backups(h, qs, *g):
        jid = (qs.get("job") or [None])[0] if isinstance(qs, dict) else None
        return {"items": backups(int(jid) if jid and str(jid).isdigit() else None)}

    srv.ROUTES += [(r"/guard/hold", "POST", r_hold), (r"/guard/unhold", "POST", r_unhold), (r"/guard/skip", "POST", r_skip),
                   (r"/guard/ship/(\d+)", "POST", r_ship), (r"/guard/line/(\d+)", "GET", r_line), (r"/guard/backups", "GET", r_backups)]

    # ---- 7. 뒤에서: 보고 있는 카드 다시 살피기, 보류 풀기, 오래된 백업 정리
    def loop():
        n = 0
        while True:
            time.sleep(LOOP_EVERY)
            n += 1
            try:
                now = _now()
                with _lock:
                    keys = [k for k, t in _watch.items() if now - t < 1800]
                    for k in [k for k, t in _watch.items() if now - t >= 1800]:
                        _watch.pop(k, None)
                for key in keys[:20]:
                    refresh(store, key[0], key[1] or None)
                for r in store.q("SELECT k, v FROM kv WHERE k LIKE 'guard_hold:%'"):
                    try:
                        hv = json.loads(r["v"]) if isinstance(r["v"], str) else r["v"]
                    except Exception:
                        hv = None
                    if not isinstance(hv, dict):
                        continue
                    ref = r["k"][len("guard_hold:"):]
                    old = now - float(hv.get("at") or 0) >= HOLD_MAX
                    quiet = False
                    if hv.get("tid") and now - float(hv.get("at") or 0) > 300:
                        g = refresh(store, int(hv["tid"]), hv.get("job"))
                        quiet = bool(g) and (not g.get("busy") or (not g.get("live") and now - float(g.get("at") or 0) > QUIET_SEC))
                    if old or quiet:
                        store.set(HOLD % ref, None)
                        if hv.get("job"):
                            store.note(int(hv["job"]), "보류를 풀었어요. 다른 작업이 조용해졌어요." if quiet else "보류한 지 오래돼서 다시 올려 뒀어요.", quiet=True)
                        flow.bump()
                        store.changed()
                        try:   # 다시 내 차례가 됐으면 내 차례 푸시 하나
                            import dispatch
                            t = dispatch.thread(store, int(hv["tid"])) if hv.get("tid") else None
                            if t and flow.phase(store, t)["phase"] == "me":
                                flow._decide_done(store, int(hv["tid"]), "done", "", "", {})
                        except Exception as _oops_e:
                            oops.note(_oops_e)
                if n % 30 == 1:
                    prune()
            except Exception as e:
                sys.stderr.write("[hub] guard loop: %s %s\n" % (type(e).__name__, str(e)[:160]))

    threading.Thread(target=loop, daemon=True, name="guard-loop").start()
    return True


def _q(s):
    s = str(s)
    return "'" + s.replace("'", "'\\''") + "'"
