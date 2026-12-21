# -*- coding: utf-8 -*-
"""term-1211 "어디서" 하나로: 터미널·파일·스크립트가 같은 말로 폴더를 고른다 (조각이 아니라 도우미).

where 값
  site:N      일 N 의 작업 자리(worksite). 열린 자리 → 남은 자리 → 그 원본
  thread:T    줄 T 의 앞 일들이 쓰던 자리·저장소, 없으면 줄의 프로젝트, 없으면 작업 폴더
  project:P   프로젝트 규칙의 dir → 그 프로젝트 일들이 쓰던 저장소
  path:/..    그 폴더 그대로
작업 폴더(roots) = plop 작업 폴더(HUB_WORK_DIR) + 첫 실행에서 고른 폴더 + 작업 자리 모음 + 일들이 쓰던 저장소 + 프로젝트 규칙 dir.
그 밖은 Super 단계(permmode)일 때만. 비밀 파일은 permissions.SECRET_FILE 규칙을 그대로 쓴다.
"""
from __future__ import annotations
import oops  # c1-1210
import glob, json, os, re, threading, time

import config

HOME = os.path.expanduser("~")
_lock = threading.Lock()
_cache = {"at": 0.0, "roots": None, "origins": None}
STORE = {"s": None}   # 조각이 install 때 꽂는다


class Err(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code, self.msg = code, msg


# ------------------------------------------------------------ 권한
def super_on():
    try:
        import permmode
        return bool(permmode.ultra())
    except Exception as _oops_e:
        oops.note(_oops_e)
        return False


_SECRET_DIR = re.compile(r"(^|/)(secrets?|credentials?|\.ssh|\.gnupg|\.aws|\.cloudflared|keybox)(/|$)|(^|/)\.env(\.[\w-]+)?$|(^|/)(telegram|credentials)\.json$", re.I)


def is_secret(path):
    p = str(path or "")
    rp = os.path.realpath(p) if os.path.isabs(p) else p
    if rp != os.path.normpath(p) and _secret_text(rp):
        return True   # 링크를 푼 대상도 본다: 'notes.txt → …/secrets/token' 같은 링크로 비밀이 열리던 것(12-17 점검 중간)
    return _secret_text(p)


def _secret_text(p):
    try:
        import permissions
        if permissions.SECRET_FILE.search("/" + p.lstrip("/")):
            return True
    except Exception as _oops_e:
        oops.note(_oops_e)
    if _SECRET_DIR.search(p):
        return True
    # plop 자료 폴더의 설정(토큰이 들 수 있음)
    rp = os.path.realpath(p) if os.path.isabs(p) else p
    if os.path.isabs(p) and (rp + os.sep).startswith(os.path.realpath(config.DATA) + os.sep):
        return True   # plop 자료 폴더 전체(키·hub.db·터미널 기록): 파일 보기·zip 으로 통째로 받던 것(12-17 점검 중간). b6-1211 브라우저 자리 포함
    return os.path.basename(rp) == "config.json" and os.path.dirname(rp) == os.path.realpath(config.DATA)


def blocked(path):
    """운영 서버(설정 blocked_dirs) 안인가."""
    rp = os.path.realpath(path)
    for b in config.get().get("blocked_dirs") or []:
        bb = os.path.realpath(os.path.expanduser(str(b)))
        if bb and (rp == bb or rp.startswith(bb.rstrip("/") + "/")):
            return True
    return False


# ------------------------------------------------------------ 작업 폴더
def _site_records():
    import worksite
    out = []
    for f in glob.glob(os.path.join(worksite.data_dir(), "site", "*.json")):
        try:
            with open(f, encoding="utf-8") as fh:
                rec = json.load(fh)
            jid = int(os.path.basename(f)[:-5])
        except (OSError, ValueError):
            continue
        out.append((jid, rec.get("sites") or []))
    return out


def origins():
    """일들이 쓰던 저장소 [(jid, origin, dir, state)] 새것부터. 60초 기억."""
    try:   # 새 자리 기록이 생기면 바로 다시 읽음
        import worksite
        sig = os.stat(os.path.join(worksite.data_dir(), "site")).st_mtime_ns
    except (OSError, ImportError):
        sig = 0
    with _lock:
        if _cache["origins"] is not None and time.time() - _cache["at"] < 60 and _cache.get("sig") == sig:
            return list(_cache["origins"])
    rows = []
    try:
        for jid, sites in _site_records():
            for s in sites:
                if s.get("origin"):
                    rows.append((jid, s["origin"], s.get("dir") or "", s.get("state") or ""))
    except Exception as _oops_e:
        oops.note(_oops_e)
    rows.sort(key=lambda x: -x[0])
    with _lock:
        _cache.update(origins=rows, at=time.time(), roots=None, sig=sig)
    return list(rows)


def roots():
    with _lock:
        if _cache["roots"] is not None and time.time() - _cache["at"] < 60:
            return list(_cache["roots"])
    got = [config.work_dir()]
    try:
        import worksite
        got.append(worksite.root())
    except Exception as _oops_e:
        oops.note(_oops_e)
    st = STORE["s"]
    if st is not None:
        try:
            import firstrun
            got += list(firstrun._rec(st).get("folders") or [])
        except Exception as _oops_e:
            oops.note(_oops_e)
    got += [o for _, o, _, _ in origins()]
    try:
        import siteopts
        got += [r.get("dir") for r in siteopts.all_rules().values() if isinstance(r, dict) and r.get("dir")]
        for r in siteopts.all_rules().values():   # proj2-1211(196)
            if isinstance(r, dict):
                got += [x for x in r.get("dirs") or [] if isinstance(x, str)]
    except Exception as _oops_e:
        oops.note(_oops_e)
    out = []
    for g in got:
        if isinstance(g, str) and g.strip():
            rp = os.path.realpath(os.path.expanduser(g))
            if rp not in out and rp != "/" and rp != os.path.realpath(HOME):
                out.append(rp)
    with _lock:
        _cache["roots"] = out
    return list(out)


def inside(path, root):
    rp, rr = os.path.realpath(path), os.path.realpath(root)
    return rp == rr or rp.startswith(rr.rstrip("/") + "/")


def in_roots(path):
    return any(inside(path, r) for r in roots())


def need_ok(path, what="그 폴더"):
    """작업 폴더 안이거나 Super 여야 한다."""
    if in_roots(path) and not blocked(path):
        return
    if blocked(path):   # 운영 서버 폴더는 Super 여도 열지 않는다(12-17 점검 중간)
        raise Err(403, "%s는 운영 중인 서버 폴더라 plop 에서 열지 않아요." % what)
    if super_on():
        return
    raise Err(403, "%s는 작업 폴더 밖이라 Super 단계에서만 열 수 있어요." % what)


# ------------------------------------------------------------ where → 폴더
def _site_dir(jid):
    import worksite
    sites = worksite.load(int(jid)).get("sites") or []
    for want in ("open", None):
        for s in sites:
            if (want is None or s.get("state") == want) and os.path.isdir(s.get("dir") or ""):
                return s["dir"]
    for s in sites:
        if os.path.isdir(s.get("origin") or ""):
            return s["origin"]
    return None


def project_dir(name):
    if STORE["s"] is not None:
        import workfolders
        preferred = workfolders.remembered(STORE["s"], name)
        if preferred:
            return preferred
    try:
        import siteopts
        d = (siteopts.all_rules().get(name) or {}).get("dir")
        if d and os.path.isdir(os.path.expanduser(d)):
            return os.path.realpath(os.path.expanduser(d))
    except Exception as _oops_e:
        oops.note(_oops_e)
    st = STORE["s"]
    if st is not None:
        try:
            ids = {int(r["id"]) for r in st.q("SELECT id FROM jobs WHERE topic=? ORDER BY id DESC LIMIT 200", (name,))}
            for jid, o, _, _ in origins():
                if jid in ids and os.path.isdir(o):
                    return o
        except Exception as _oops_e:
            oops.note(_oops_e)
    return None


def thread_dir(tid):
    st = STORE["s"]
    if st is None:
        return None
    try:
        import flow
        jobs = flow._jobs(st, int(tid))
    except Exception:
        jobs = []
    import workfolders
    for j in reversed(jobs):
        selection = workfolders.for_job(st, j)
        if selection and not selection.get("none"):
            if not workfolders.still_here(selection):
                raise Err(409, "작업 폴더가 바뀌었어요. 대화의 ‘폴더 찾기’에서 다시 선택해 주세요.")
            return workfolders.start_folder(selection, None, j["id"])
        d = _site_dir(j["id"])
        if d:
            return d
    try:
        r = st.q("SELECT project FROM threads WHERE id=?", (int(tid),))
        if r and r[0]["project"]:
            d = project_dir(r[0]["project"])
            if d:
                return d
    except Exception as _oops_e:
        oops.note(_oops_e)
    return config.work_dir() if jobs or tid else None


def resolve(where):
    """where → 실제 폴더(realpath). 틀리면 Err."""
    w = str(where or "").strip()
    if not w:
        w = "path:" + config.work_dir()
    kind, _, val = w.partition(":")
    d = None
    if kind == "site" and val.isdigit():
        d = _site_dir(val)
        if not d:
            raise Err(404, "그 일의 작업 자리가 없어요.")
    elif kind == "thread" and val.isdigit():
        d = thread_dir(val)
    elif kind == "project" and val.strip():
        d = project_dir(val.strip())
        if not d:
            raise Err(404, "그 프로젝트의 폴더를 아직 몰라요. 대화에서 ‘폴더 찾기’를 열고 이 프로젝트의 위치를 기억해 주세요.")
    elif kind == "path" and val.strip():
        d = os.path.expanduser(val.strip())
    else:
        raise Err(400, "where 는 site:번호, thread:번호, project:이름, path:/폴더 중 하나예요.")
    if not d or not os.path.isdir(d):
        raise Err(404, "그 폴더가 없어요.")
    d = os.path.realpath(d)
    need_ok(d)
    return d


def under(root, rel):
    """root 안의 상대 경로 → 실제 경로. 밖으로 나가면(.. 이나 링크) Super 일 때만."""
    rel = str(rel or "").strip().lstrip("/")
    if "\x00" in rel:
        raise Err(400, "경로가 맞지 않아요.")
    p = os.path.normpath(os.path.join(root, rel))
    if not inside(p, root):
        need_ok(p, "그 경로")
    return p


def rel_of(root, p):
    r = os.path.relpath(p, root)
    return "" if r == "." else r
