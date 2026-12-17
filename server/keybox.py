"""키 보관소: 키 맡기기·옛 키 파일 옮기기·평문 사본 치우기 (플롭-511 → vault-1210 에서 다시 지음).

- 진짜 키 값은 Mac 열쇠고리(로그인 키체인)에만 둔다. 서비스 이름 `plop.keybox`, 계정 이름 = 키 이름.
- 열쇠고리에 넣고 꺼내는 일은 plop 전용 도우미 `bin/plop-keyhelper` 만 한다(tools/keyhelper, 서명된 작은 프로그램).
  도우미가 만든 항목은 접근 목록에 도우미 자신만 있어서 `security` 명령이나 다른 프로그램은 꺼내지 못한다.
  도우미는 부른 쪽이 launchd 가 띄운 진짜 plop 서버일 때만 키를 내준다. 그래서 이 파일의 get() 은 plop 서버 안에서만 값을 얻는다.
  (예전 1차례는 `/usr/bin/security` 로 넣었는데, 그렇게 넣은 항목은 아무 셸이나 같은 명령으로 묻지 않고 꺼낼 수 있어 버렸다.)
- 목록(이름, 끝 네 글자, 어디서 왔는지, 쓸 수 있는 곳, 빌려주는 방식, 한도, 넣은 때, 마지막 쓴 때)만 `data/keybox.json` 에 둔다.
- 키 값을 다시 꺼내 화면·주소로 돌려주는 길은 없다. plop 안에서는 `config.secret()` 이, 일 AI 에게는 keylend.py 의 문이 대신 붙여 준다.
- 시험용: 환경 변수 HUB_KEYBOX_STORE 에 폴더를 주면 열쇠고리 대신 그 폴더의 파일에 둔다(진짜 열쇠고리를 건드리지 않음).
"""
import json
import os
import re
import subprocess
import threading
import time

import config

SERVICE = "plop.keybox"
HELPER = os.path.join(config.HERE, "bin", "plop-keyhelper")
NAME_RE = re.compile(r"^[A-Za-z0-9_.-]{1,40}$")
HOST_RE = re.compile(r"^[a-z0-9]([a-z0-9-]{0,62}\.)+[a-z]{2,24}$")
MAX_LEN = 4096
AUTHS = ("bearer", "x-api-key", "x-goog-api-key", "query-key")
ASKS = ("once", "job", "always")
SKIP_FILES = {"account.json"}          # plop 계정 연결 정보: account.py 가 따로 읽는다
SKIP_EXT = (".p8", ".pem", ".json")    # 여러 줄 인증서·설정 파일은 옮기지 않는다(그 파일을 직접 읽는 부품이 있음: 푸시는 openssl 이 파일로 읽음)
EXTRA_OLD = ("shortcut.key",)          # data/ 바로 아래의 plop 자기 열쇠(단축어가 보내는 X-Hub-Key 확인용)
CACHE_SEC = 60
PING_SEC = 30

_lock = threading.Lock()
_cache = {}                            # 이름 -> (값, 꺼낸 때). 같은 키를 1분 안에 다시 쓰면 도우미를 또 부르지 않는다
_state = {"locked_at": None, "refused_at": None, "ping": None, "ping_at": 0}


class KeyboxError(Exception):
    pass


class KeyboxLocked(KeyboxError):
    pass


# ---- 목록 (값 없음)
def _list_path():
    return os.path.join(config.DATA, "keybox.json")


def _old_dir():
    return os.path.join(config.DATA, "secrets")


def _load():
    try:
        with open(_list_path(), encoding="utf-8") as f:
            d = json.load(f)
        return d if isinstance(d, dict) else {}
    except (OSError, ValueError):
        return {}


def _save(d):
    p = _list_path()
    os.makedirs(os.path.dirname(p), exist_ok=True)
    tmp = p + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, indent=1)
    try:
        os.chmod(tmp, 0o600)
    except OSError:
        pass
    os.replace(tmp, p)


# ---- 값 두는 곳: 도우미(열쇠고리), 시험 때는 폴더
def _fake_dir():
    d = os.environ.get("HUB_KEYBOX_STORE")
    if d:
        os.makedirs(d, mode=0o700, exist_ok=True)
    return d


def _helper(*args, data=None):
    if not os.path.isfile(HELPER):
        raise KeyboxError("키 보관소 도우미가 없어요. plop 설치를 다시 해 주세요(bin/plop-keyhelper).")
    try:
        return subprocess.run([HELPER] + list(args), input=data, capture_output=True, timeout=15)
    except (OSError, subprocess.TimeoutExpired):
        raise KeyboxError("키 보관소 도우미가 답하지 않아요.")


def _check_rc(r):
    if r.returncode == 0:
        _state["locked_at"] = None
        return
    if r.returncode == 3:
        _state["locked_at"] = _state["locked_at"] or time.time()
        raise KeyboxLocked("Mac 키체인이 잠겨 있어요. Mac 에 로그인하면 이어서 돼요.")
    if r.returncode == 4:
        _state["refused_at"] = time.time()
        raise KeyboxError("plop 서버 밖에서는 키 보관소를 열 수 없어요.")
    raise KeyboxError("키체인에서 문제가 생겼어요(%d)." % r.returncode)


def _store_put(name, value):
    fd = _fake_dir()
    if fd:
        with open(os.path.join(fd, name), "w", encoding="utf-8") as f:
            f.write(value)
        return
    _check_rc(_helper("put", name, data=value.encode("utf-8")))


def _store_get(name):
    fd = _fake_dir()
    if fd:
        try:
            with open(os.path.join(fd, name), encoding="utf-8") as f:
                return f.read()
        except OSError:
            return None
    r = _helper("get", name)
    if r.returncode == 2:
        return None
    _check_rc(r)
    return r.stdout.decode("utf-8", "replace") or None


def _store_del(name):
    fd = _fake_dir()
    if fd:
        p = os.path.join(fd, name)
        if os.path.exists(p):
            os.replace(p, p + ".removed-%d" % int(time.time()))   # 시험 폴더에서도 지우지 않고 이름만 바꾼다
        return
    _check_rc(_helper("del", name))


def helper_state():
    """도우미가 있는지, 열쇠고리가 풀려 있는지(30초 기억). 값은 다루지 않는다."""
    if _fake_dir():
        return {"ok": True, "locked": False, "store": "file"}
    now = time.time()
    if _state["ping"] is not None and now - _state["ping_at"] < PING_SEC:
        return _state["ping"]
    if not os.path.isfile(HELPER):
        st = {"ok": False, "locked": False, "store": "keychain", "why": "도우미가 없어요"}
    else:
        try:
            r = subprocess.run([HELPER, "ping"], capture_output=True, text=True, timeout=10)
            locked = "locked" in r.stdout and "unlocked" not in r.stdout
            st = {"ok": r.returncode in (0, 3), "locked": locked, "store": "keychain"}
            if not locked:
                _state["locked_at"] = None
        except (OSError, subprocess.TimeoutExpired):
            st = {"ok": False, "locked": False, "store": "keychain", "why": "도우미가 답하지 않아요"}
    _state.update(ping=st, ping_at=now)
    return st


def locked_since():
    return _state["locked_at"]


# ---- 바깥에서 쓰는 것
def check_name(name):
    name = str(name or "").strip()
    if name.lower().startswith("plop.direct."):
        raise KeyboxError("플롭 직접 연결용 이름은 일반 키로 쓸 수 없어요.")
    if not NAME_RE.match(name):
        raise KeyboxError("키 이름은 영문·숫자·.-_ 로 40자 안에서 지어 주세요.")
    return name


def check_value(value):
    v = str(value or "").strip()
    if not v:
        raise KeyboxError("키 값이 비어 있어요.")
    if len(v.encode("utf-8")) > MAX_LEN:
        raise KeyboxError("키 값이 너무 길어요.")
    if "\n" in v or "\r" in v:
        raise KeyboxError("지금은 한 줄짜리 키만 맡길 수 있어요.")
    return v


def _hosts(hosts):
    out = []
    for h in hosts or []:
        h = str(h or "").strip().lower()
        h = re.sub(r"^https?://", "", h).split("/")[0]
        if h and HOST_RE.match(h) and h not in out:
            out.append(h)
    return out[:20]


def guess_auth(hosts):
    """쓸 곳을 보고 키를 어디에 붙일지 짐작한다(키 화면에서 바꿀 수 있다)."""
    h = " ".join(hosts or [])
    if "anthropic.com" in h:
        return "x-api-key"
    if "googleapis.com" in h:
        return "x-goog-api-key"
    return "bearer"


def has(name):
    return not str(name or "").lower().startswith("plop.direct.") and isinstance(_load().get(str(name or "")), dict)


def put(name, value, hosts=None, src="manual"):
    """키를 맡긴다(같은 이름이면 바꿔 넣음). 돌려주는 것은 값 없는 목록 한 줄."""
    name, value = check_name(name), check_value(value)
    with _lock:
        _store_put(name, value)
        d = _load()
        old = d.get(name) if isinstance(d.get(name), dict) else {}
        now = time.time()
        hs = _hosts(hosts) if hosts is not None else old.get("hosts", [])
        row = dict(old)
        row.pop("tested", None)   # 958-1211 새 값이면 다시 시험
        row.update({"last4": value[-4:], "from": src, "added": old.get("added", now), "changed": now,
                    "used": old.get("used"), "uses": int(old.get("uses") or 0), "hosts": hs})
        row.setdefault("auth", guess_auth(hs))
        row.setdefault("ask", "job")
        row.setdefault("limit", 0)
        d[name] = row
        _save(d)
        _cache.pop(name, None)
    return _row(name, d[name])


def get(name):
    """plop 안에서만 쓰는 값 꺼내기(config.secret·keylend 가 부른다). 목록에 없거나 못 꺼내면 None."""
    name = str(name or "")
    if not NAME_RE.match(name) or not has(name):
        return None
    now = time.time()
    hit = _cache.get(name)
    if hit and now - hit[1] < CACHE_SEC:
        return hit[0]
    try:
        v = _store_get(name)
    except KeyboxError:
        return None
    if v:
        _cache[name] = (v, now)
        _mark_used(name, now)
    return v


def _mark_used(name, now):
    with _lock:
        d = _load()
        r = d.get(name)
        if isinstance(r, dict):
            r["used"] = now
            r["uses"] = int(r.get("uses") or 0) + 1
            _save(d)


def remove(name):
    """키를 보관소에서 뺀다(사람이 화면에서 누를 때만)."""
    name = check_name(name)
    with _lock:
        d = _load()
        if name not in d:
            raise KeyboxError("그런 이름의 키가 없어요.")
        _store_del(name)
        d.pop(name, None)
        _save(d)
        _cache.pop(name, None)
    return True


def set_policy(name, hosts=None, auth=None, ask=None, limit=None):
    """쓸 수 있는 곳·붙이는 자리·빌려줄 때 묻는 방식·한 달 한도(횟수, 0 은 없음)를 바꾼다."""
    name = check_name(name)
    with _lock:
        d = _load()
        r = d.get(name)
        if not isinstance(r, dict):
            raise KeyboxError("그런 이름의 키가 없어요.")
        if hosts is not None:
            r["hosts"] = _hosts(hosts)
        if auth is not None:
            if auth not in AUTHS:
                raise KeyboxError("붙이는 자리는 %s 가운데 하나예요." % ", ".join(AUTHS))
            r["auth"] = auth
        if ask is not None:
            if ask not in ASKS:
                raise KeyboxError("묻는 방식은 once(이번만)·job(이 일 동안)·always(늘) 가운데 하나예요.")
            r["ask"] = ask
        if limit is not None:
            try:
                r["limit"] = max(0, min(1000000, int(limit)))
            except (TypeError, ValueError):
                raise KeyboxError("한도는 숫자로 적어 주세요.")
        _save(d)
        return _row(name, r)


def set_hosts(name, hosts):   # 1차례 주소(action=hosts)와 맞춤
    return set_policy(name, hosts=hosts if isinstance(hosts, list) else [])


def policy(name):
    r = _load().get(str(name or ""))
    return dict(r) if isinstance(r, dict) else None


def names():
    return sorted(n for n, r in _load().items() if isinstance(r, dict))


def _row(name, r):
    return {"name": name, "last4": r.get("last4") or "", "from": r.get("from") or "manual",
            "added": r.get("added"), "used": r.get("used"), "uses": int(r.get("uses") or 0),
            "hosts": list(r.get("hosts") or []), "auth": r.get("auth") or guess_auth(r.get("hosts")),
            "ask": r.get("ask") or "job", "limit": int(r.get("limit") or 0), "old_file": bool(_old_path(name)),
            "tested": r.get("tested")}   # 958-1211


def _old_path(name):
    for p in (os.path.join(_old_dir(), name), os.path.join(config.DATA, name) if name in EXTRA_OLD else None):
        if p and os.path.isfile(p):
            return p
    return None


def old_files():
    """옮길 수 있는 옛 키 파일 이름들(한 줄짜리, 계정·인증서 파일 제외). 값은 읽지 않고 모양만 본다."""
    out = []
    try:
        names_ = sorted(os.listdir(_old_dir()))
    except OSError:
        names_ = []
    for n in list(names_) + [x for x in EXTRA_OLD if os.path.isfile(os.path.join(config.DATA, x))]:
        p = _old_path(n)
        if not p or n.startswith(".") or n in SKIP_FILES or n.lower().endswith(SKIP_EXT):
            continue
        if not NAME_RE.match(n) or n in out:
            continue
        try:
            if os.path.getsize(p) > MAX_LEN or os.path.getsize(p) == 0:
                continue
        except OSError:
            continue
        out.append(n)
    return out


def migrate():
    """옛 키 파일을 같은 이름으로 열쇠고리에 옮긴다. 이미 같은 값이 있으면 건너뛴다. 옛 파일은 그대로 둔다(치우기는 clean)."""
    moved, same, skipped = [], [], []
    for n in old_files():
        p = _old_path(n)
        try:
            with open(p, encoding="utf-8") as f:
                v = f.read().strip()
        except (OSError, UnicodeDecodeError):
            skipped.append({"name": n, "why": "읽을 수 없는 파일"})
            continue
        try:
            v = check_value(v)
        except KeyboxError:
            skipped.append({"name": n, "why": "한 줄짜리 키가 아님"})
            continue
        try:
            if has(n) and _store_get(n) == v:
                same.append(n)
                continue
            put(n, v, src="file")
        except KeyboxError as e:
            skipped.append({"name": n, "why": str(e)})
            continue
        moved.append(n)
    return {"moved": moved, "same": same, "skipped": skipped}


# ---- 평문 사본 치우기 (사람이 허락한 뒤에만: POST /keybox action=clean)
def plain_copies():
    """보관소로 옮긴 뒤 남은 평문 사본(값은 읽지 않음, 자리와 까닭만).
    safe=True 는 보관소에 같은 이름이 있어 지워도 plop 이 그대로 도는 것."""
    out = []
    kept = set(names())
    for n in old_files():
        out.append({"path": _old_path(n), "name": n, "safe": n in kept,
                    "why": "보관소에 옮김" if n in kept else "아직 보관소에 없음(먼저 옮기기)"})
    docs = os.path.join(config.HERE, "docs")
    try:
        for f in sorted(os.listdir(docs)):
            if f.startswith("단축어-열쇠."):
                out.append({"path": os.path.join(docs, f), "name": f, "safe": "shortcut.key" in kept,
                            "why": "단축어 키를 사람이 보려고 둔 사본"})
    except OSError:
        pass
    return out


def clean(paths):
    """고른 평문 사본을 덮어쓴 뒤 지운다. plain_copies() 에 있고 safe 인 것만. 돌려주는 것: 지운 것, 건너뛴 것."""
    allow = {c["path"]: c for c in plain_copies() if c["safe"]}
    done, skipped = [], []
    for p in paths or []:
        c = allow.get(p)
        if not c:
            skipped.append({"path": p, "why": "치울 수 있는 목록에 없음"})
            continue
        try:
            n = os.path.getsize(p)
            with open(p, "r+b") as f:
                f.write(os.urandom(max(n, 1)))
                f.flush()
                os.fsync(f.fileno())
            os.remove(p)
            done.append(p)
        except OSError as e:
            skipped.append({"path": p, "why": type(e).__name__})
    return {"cleaned": done, "skipped": skipped}


def status():
    """화면용 목록. 값은 담지 않는다."""
    d = _load()
    rows = [_row(n, r) for n, r in sorted(d.items()) if isinstance(r, dict)]
    waiting = [n for n in old_files() if n not in d]
    hs = helper_state()
    return {"keys": rows, "old_waiting": waiting, "old_left": [r["name"] for r in rows if r["old_file"]],
            "plain": [{"name": c["name"], "safe": c["safe"], "why": c["why"]} for c in plain_copies()],
            "store": hs.get("store"), "helper": hs.get("ok"), "locked": bool(hs.get("locked") or _state["locked_at"])}
