# -*- coding: utf-8 -*-
"""통째 백업 (backup-1211, 대조 1차 231·233).

설정에 '내 자료 통째 내려받기(압축)'와, plop 을 새 판으로 바꾸기 전에 저절로 백업 하나.
압축 하나(plop-백업-YYYYMMDD-HHMM.zip)에 담는 것:
- 대화·일·줄·프로젝트·예약·메모가 모두 든 자료 파일(oldnames.db, sqlite 백업으로 쓰는 중에도 온전하게) · meter.db(쓴 양)
- memory/(기억 한 장) · addons/(내 기능) · drops/(보낸 파일) · daily/(하루 정리)
- config.json·connectors.json 등 설정 글(이름에 key·token·secret·password 가 든 값과 키처럼 생긴 값은 '(뺌)')
- 사람이 읽는 것: 예약.json(예약·자동화) · 내기능.json(붙인 기능) · 읽어보기.txt(되살리는 법)
담지 않는 것: secrets/·키 보관소·폰 연결 열쇠·푸시 기기 번호·접속 표(access-token)·AI 작업 찌꺼기(run/)·사진 미리보기·옛 .bak.
압축은 data/backups/ 에 두고 최근 KEEP 개만 남긴다(지우지 않고 오래된 것부터 휴지통으로).

API
  GET  /backup              → {"items": [{name, size, at, why}], "keep": 5, "busy": bool}
  POST /backup {"why"?}     → {"ok", "name", "size", "at", "why", "parts": {...}}   (몇 초)
  GET  /backup/<이름>        → 압축 파일 내려받기
줄 명령(설치하기.command 가 새 판으로 바꾸기 전에 부름):  PLOP_DATA=<data> python3 backup.py --why "새 판으로 바꾸기 전"
"""
from __future__ import annotations
import oops
from contextlib import suppress

import json, os, re, shutil, sqlite3, sys, tempfile, threading, time, zipfile
import config

import oldnames  # names-1222

KEEP = 5
NAME_RE = re.compile(r"^plop-백업-\d{8}-\d{6}(-\d+)?\.zip$")
DIRS = ("memory", "addons", "drops", "daily")
JSONS = ("config.json", "connectors.json", "detect.json", "i18n.json")
DBS = oldnames.DBS + ("meter.db",)   # 자료 파일은 쓰던 이름 하나만 있다
_KEYNAME = re.compile(r"(token|secret|passw|api[_-]?key|apikey|cookie|auth|bearer|private|credential|(^|_)key$|^key)", re.I)
_KEYVAL = re.compile(r"^(sk-|sk_|xox[abp]-|ghp_|gho_|github_pat_|AIza|ya29\.|eyJ)")
_LONG = re.compile(r"^[A-Za-z0-9+/_=-]{40,}$")


def _keylike(s):
    """키처럼 생긴 글: 알려진 머리, 또는 40자 넘게 이어진 글자·숫자(도구 이름 같은 '__' 든 낱말은 뺌)."""
    s = s.strip()
    if _KEYVAL.search(s):
        return True
    return bool(_LONG.match(s)) and "__" not in s and any(c.isdigit() for c in s) and any(c.isalpha() for c in s)
_lock = threading.RLock()
_busy = {"on": False}


def data_dir():
    d = os.environ.get("PLOP_DATA")
    if d:
        return os.path.realpath(os.path.expanduser(d))
    return config.DATA


def box_dir(data=None):
    return os.path.join(data or data_dir(), "backups")


def _scrub(v, key=""):
    """설정 글에서 비밀처럼 보이는 값을 뺀다(이름이나 생김새로). 구조는 그대로."""
    if isinstance(v, dict):
        return {k: _scrub(x, str(k)) for k, x in v.items()}
    if isinstance(v, list):
        return [_scrub(x, key) for x in v]
    if isinstance(v, (str, int, float)) and not isinstance(v, bool):
        if key and _KEYNAME.search(key) and v not in ("", 0):
            return "(뺌)"
        if isinstance(v, str) and _keylike(v) and "/" not in v.strip()[:1]:
            return "(뺌)"
    return v


def _db_copy(src, dst):
    s = sqlite3.connect("file:%s?mode=ro" % src, uri=True, timeout=20)
    try:
        d = sqlite3.connect(dst)
        try:
            s.backup(d)
        finally:
            d.close()
    finally:
        s.close()


@oops.give(list, sqlite3.Error)
def _sched(dbfile):
    c = sqlite3.connect(dbfile)
    c.row_factory = sqlite3.Row
    rows = [dict(r) for r in c.execute("SELECT id, text, want, kind, rule, say, status, src, created, last, runs FROM sched ORDER BY id")]
    c.close()
    return rows


def _addons(data):
    out = []
    base = os.path.join(data, "addons")
    for n in sorted(os.listdir(base)) if os.path.isdir(base) else []:
        f = os.path.join(base, n, "addon.json")
        if n.startswith(".") or not os.path.isfile(f):
            continue
        try:
            a = json.load(open(f, encoding="utf-8"))
        except (OSError, ValueError):
            a = {}
        out.append({"id": n, "name": a.get("name") or n, "kind": a.get("kind") or "addon", "off": bool(a.get("off")),
                    "when": a.get("when") or a.get("schedule")})
    return out


README = """plop 통째 백업

만든 때: {at}
까닭: {why}
plop 판: {ver}

안에 든 것
- {db}: 대화·일·줄·프로젝트·예약·메모 모두
- meter.db: AI 가 쓴 양 기록
- memory/: 기억 한 장, addons/: 내 기능, drops/: 보낸 파일, daily/: 하루 정리
- config.json 등: 설정(키·비밀번호 같은 값은 빼고 '(뺌)'으로 적었어요)
- 예약.json: 예약·자동화 목록, 내기능.json: 붙인 기능 목록(읽어 보기용)

들어 있지 않은 것: 맡겨 둔 AI 키(Mac 키체인에 그대로 있어요), 폰 연결 열쇠, AI 작업 찌꺼기.

되살리는 법
1. plop 을 끕니다(Mac 메뉴 막대 plop > 끄기, 또는 지우기 없이 그냥 끄기).
2. ~/Library/Application Support/plop/data 안의 같은 이름 파일·폴더를 이 압축 안의 것으로 바꿉니다.
   설정(config.json)은 '(뺌)' 값이 있으니 바꾸지 말고 그대로 두는 게 좋아요.
3. plop 을 다시 켭니다.
"""


def _version(data):
    """server.py 의 VERSION 한 줄(서버를 불러오지 않고)."""
    with suppress(OSError):
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "server.py"), encoding="utf-8") as f:
            for ln in f:
                m = re.match(r'^VERSION\s*=\s*"([^"]+)"', ln)
                if m:
                    return m.group(1)
    return "?"


def _trash(path):
    """지우지 않고 휴지통으로(되살릴 수 있게). 휴지통이 없으면 backups/.old 로."""
    home = os.path.expanduser("~/.Trash")
    dst_dir = home if os.path.isdir(home) and os.access(home, os.W_OK) else os.path.join(os.path.dirname(path), ".old")
    os.makedirs(dst_dir, exist_ok=True)
    dst = os.path.join(dst_dir, os.path.basename(path))
    if os.path.exists(dst):
        dst = dst[:-4] + "-%d.zip" % int(time.time())
    shutil.move(path, dst)


def listing(data=None):
    box = box_dir(data)
    items = []
    meta = {}
    with suppress(OSError, ValueError):
        meta = json.load(open(os.path.join(box, "index.json"), encoding="utf-8"))
    for n in sorted(os.listdir(box)) if os.path.isdir(box) else []:
        if NAME_RE.match(n):
            st = os.stat(os.path.join(box, n))
            items.append({"name": n, "size": st.st_size, "at": int(st.st_mtime), "why": (meta.get(n) or {}).get("why") or "", "_t": st.st_mtime})
    items.sort(key=lambda x: (x["_t"], x["name"]), reverse=True)   # 만든 차례(새것이 위)
    for x in items:
        x.pop("_t", None)
    return {"items": items, "keep": KEEP, "busy": _busy["on"]}


def make(why="손으로", data=None, now=None):
    data = data or data_dir()
    why = " ".join(str(why or "손으로").split())[:40] or "손으로"
    with _lock:
        _busy["on"] = True
        try:
            box = box_dir(data)
            os.makedirs(box, exist_ok=True)
            t = time.localtime(now or time.time())
            name = time.strftime("plop-백업-%Y%m%d-%H%M%S.zip", t)
            final = os.path.join(box, name)
            n = 1
            while os.path.exists(final):
                final = os.path.join(box, name[:-4] + "-%d.zip" % n)
                n += 1
            name = os.path.basename(final)
            tmpd = tempfile.mkdtemp(prefix="plop-backup-", dir=box)
            parts = {}
            try:
                part = os.path.join(tmpd, "part.zip")
                with zipfile.ZipFile(part, "w", zipfile.ZIP_DEFLATED, allowZip64=True) as z:
                    for db in DBS:
                        src = os.path.join(data, db)
                        if os.path.isfile(src):
                            cp = os.path.join(tmpd, db)
                            _db_copy(src, cp)
                            z.write(cp, db)
                            parts[db] = os.path.getsize(cp)
                    for j in JSONS:
                        src = os.path.join(data, j)
                        if not os.path.isfile(src):
                            continue
                        try:
                            v = json.load(open(src, encoding="utf-8"))
                        except (OSError, ValueError):
                            continue
                        z.writestr(j, json.dumps(_scrub(v), ensure_ascii=False, indent=1))
                        parts[j] = 1
                    for d in DIRS:
                        base = os.path.join(data, d)
                        cnt = 0
                        for root, dirs, files in os.walk(base):
                            dirs[:] = [x for x in dirs if not x.startswith(".") and x != "__pycache__"]
                            for f in files:
                                if f.startswith(".") or ".bak" in f:
                                    continue
                                p = os.path.join(root, f)
                                if os.path.islink(p) or not os.path.isfile(p):
                                    continue
                                z.write(p, os.path.relpath(p, data))
                                cnt += 1
                        if cnt:
                            parts[d + "/"] = cnt
                    main = os.path.join(tmpd, os.path.basename(oldnames.db(data)))
                    sch = _sched(main) if os.path.isfile(main) else []
                    z.writestr("예약.json", json.dumps(sch, ensure_ascii=False, indent=1))
                    ads = _addons(data)
                    z.writestr("내기능.json", json.dumps(ads, ensure_ascii=False, indent=1))
                    parts["예약"] = len(sch)
                    parts["내 기능"] = len(ads)
                    z.writestr("읽어보기.txt", README.format(at=time.strftime("%Y-%m-%d %H:%M", t), why=why, ver=_version(data), db=os.path.basename(main)))
                os.replace(part, final)
            finally:
                shutil.rmtree(tmpd, ignore_errors=True)
            # 기록과 오래된 것 정리
            idx = os.path.join(box, "index.json")
            try:
                meta = json.load(open(idx, encoding="utf-8"))
            except (OSError, ValueError):
                meta = {}
            meta[name] = {"why": why}
            have = [x["name"] for x in listing(data)["items"]]   # 새것이 위
            olds = [x for x in have[KEEP:] if x != name]
            for o in olds:
                with suppress(OSError):
                    _trash(os.path.join(box, o))
                meta.pop(o, None)
            tmp = idx + ".tmp"
            with open(tmp, "w", encoding="utf-8") as f:
                json.dump(meta, f, ensure_ascii=False, indent=1)
            os.replace(tmp, idx)
            st = os.stat(final)
            return {"ok": True, "name": name, "size": st.st_size, "at": int(st.st_mtime), "why": why, "parts": parts}
        finally:
            _busy["on"] = False


def install(srv):
    Bad = srv.Bad

    def r_list(h, qs):
        return listing()

    def r_make(h, qs):
        d = h.body() or {}
        # 확인과 잡기를 한 번에: 전에는 두 번째 요청이 409 대신 자물쇠에서 몇 분씩 기다렸다(12-17 점검 중간)
        if _busy["on"] or not _lock.acquire(blocking=False):
            raise Bad(409, "백업을 만드는 중이에요. 조금 뒤에 다시 해 주세요.")
        try:
            return make(d.get("why") or "손으로")
        except (OSError, sqlite3.Error, zipfile.BadZipFile) as e:
            raise Bad(500, "백업을 만들지 못했어요(%s)." % type(e).__name__)
        finally:
            _lock.release()

    def r_get(h, qs, name):
        from urllib.parse import unquote
        name = unquote(name)
        if not NAME_RE.match(name):
            raise Bad(404, "그런 백업이 없어요.")
        p = os.path.join(box_dir(), name)
        if not os.path.isfile(p):
            raise Bad(404, "그런 백업이 없어요.")
        h._send_file_range(p, "application/zip", attachment_name=name)

    srv.ROUTES += [(r"/backup", "GET", r_list), (r"/backup", "POST", r_make), (r"/backup/([^/]+)", "GET", r_get)]
    return True


if __name__ == "__main__":
    why = "새 판으로 바꾸기 전"
    if "--why" in sys.argv and sys.argv.index("--why") + 1 < len(sys.argv):
        why = sys.argv[sys.argv.index("--why") + 1]
    d = data_dir()
    if not os.path.isfile(oldnames.db(d)):
        print("아직 자료가 없어 백업을 건너뛰었어요.")
        sys.exit(0)
    try:
        out = make(why, d)
        print("백업을 남겼어요: %s" % os.path.join(box_dir(d), out["name"]))
    except Exception as e:
        print("백업을 남기지 못했어요(%s). 설치는 이어 가요." % type(e).__name__)
    sys.exit(0)
