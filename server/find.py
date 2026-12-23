# -*- coding: utf-8 -*-
"""찾기 (v1.12). AI 를 쓰지 않고 이 컴퓨터의 파일·사진과 플롭이 한 일에서 바로 찾는다.

- mac(q, where)   자주 쓰는 폴더에서 파일·사진 찾기. macOS 는 Spotlight(mdfind), 그 밖에는 폴더를 직접 훑는다.
- plop(q, store)  플롭이 한 일과 결과에서 찾기.
- shots(n, kind)  "최근 스크린샷 5장"처럼 가장 최근 그림 n 개 (일에 붙일 때 씀).
- key(path) / resolve(key)  찾은 파일을 화면에서 열 때 쓰는 표. 서버만 아는 열쇠로 서명해서, 찾아 준 적 없는 경로는 열 수 없다.

설정(data/config.json 의 "find"): roots(찾는 폴더들), skip(건너뛸 경로 정규식 목록), photos(true 면 사진 보관함도), days(말이 없을 때 볼 날 수)
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import threading
import base64
import hashlib
import hmac
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import time
import unicodedata
from concurrent.futures import ThreadPoolExecutor

import config
from history_search import scorer

DATA = os.environ.get("PLOP_DATA") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")

IMG = (".png", ".jpg", ".jpeg", ".heic", ".gif", ".webp", ".tiff", ".bmp")
KINDS = {
    "image": IMG, "shot": IMG, "pdf": (".pdf",), "hwp": (".hwp", ".hwpx"), "sheet": (".xlsx", ".xls", ".csv", ".numbers"),
    "slide": (".pptx", ".ppt", ".key"), "video": (".mp4", ".mov", ".m4v", ".webm"),
    "audio": (".m4a", ".mp3", ".wav", ".aac", ".ogg", ".oga", ".opus", ".flac", ".aiff", ".aif", ".caf"),
    "doc": (".hwp", ".hwpx", ".docx", ".doc", ".pdf", ".pages", ".txt", ".md", ".rtf"),
}
KIND_WORDS = [("shot", r"스크린\s*샷|캡처|캡쳐|화면\s*찍"), ("image", r"사진|그림|이미지"), ("pdf", r"pdf|피디에프"), ("hwp", r"한글\s*(파일|문서)|hwpx?"),
              ("sheet", r"엑셀|스프레드시트|xlsx|csv"), ("slide", r"ppt|피피티|키노트|발표\s*자료"), ("video", r"영상|동영상"),
              ("audio", r"녹음|음성|소리|효과음|오디오|음악")]
# 찾을 곳을 짚은 말("다운로드 폴더에서"). "데스크탑 앱 시안"처럼 이름의 한 부분이면 아니다
PLACES = [(re.compile(r"(?:%s)\s*(?:폴더(?:\s*(?:안|쪽|속))?(?:에서|에|의)?%s)(?=\s|$)" % (name, "" if only else r"|(?:안|쪽|속)?(?:에서|에|의)"), re.I), path)
          for name, path, only in [(r"다운로드|downloads", "~/Downloads", False), (r"데스크\s*[탑톱]|바탕\s*화면|desktop", "~/Desktop", False),
                                   (r"문서|documents", "~/Documents", True), (r"작업", None, True)]]
SHOT_NAME = re.compile(r"스크린샷|screenshot|screen shot|화면 캡처|캡처|simulator screen", re.I)
# 어느 쪽을 골라도 찾지 않는 것: 비밀 파일, 숨은 폴더, 프로그램이 만든 찌꺼기
NEVER = re.compile(r"(^|/)(\.[^/]+|node_modules|site-packages|venv|__pycache__|DerivedData|Pods|Library|thumbs|cache|caches|build|dist)(/|$)"
                   r"|(^|/)(\.env[^/]*|secrets?|credentials?|id_[rd]sa[^/]*)(/|$)|\.(key|pem|p12|keychain(-db)?)$|token|oauth|\.xcassets/|\.photoslibrary/", re.I)
PACK = re.compile(r"\.(app|xcodeproj|framework|bundle|lproj)$", re.I)   # 겉은 폴더지만 속을 펼쳐 볼 것이 아니다
STOP = set("내 내가 나의 제 제가 그 저 이 좀 것 거 걸 건 파일 자료 문서 사진 그림 이미지 폴더 최근 최신 관련 관련된 있는 있던 만든 만들었던 받은 받았던 찍은 저장한 저장된 쓴 썼던 "
           "오늘 어제 그제 그저께 이번 지난 지난주 이번주 주 달 주에 달에 지난달 이번달 방금 아까 전 전에 한 했던 하던 시킨 맡긴 부탁한 저번 지난번 저번에 지난번에 예전 예전에 그때 결과 결과물 "
           "장 개 다 모두 전부 중 중에 안 안에 에서 스크린샷 캡처 캡쳐 찾기 찾아 찾아줘 찾아서 보여 보여줘 보기 있어 있나 어디".split())
ENDS = ("에서", "에게", "한테", "으로", "이랑", "하고", "했던", "하기", "하는", "한", "을", "를", "이", "가", "은", "는", "의", "에", "도", "로", "랑", "과", "와")
NUM = {"한": 1, "두": 2, "세": 3, "네": 4, "다섯": 5, "여섯": 6, "일곱": 7, "여덟": 8, "아홉": 9, "열": 10}


def conf():   # 설정 칸 읽기는 config.part 하나로
    return config.part("find")


def roots():
    """찾는 폴더들 (있는 것만). 기본은 작업 폴더, 다운로드, 데스크탑, 문서."""
    want = conf().get("roots") or [config.work_dir(), "~/Downloads", "~/Desktop", "~/Documents"]
    out = []
    for p in want:
        p = os.path.realpath(os.path.expanduser(str(p)))
        if os.path.isdir(p) and p not in out:
            out.append(p)
    return out


def root_name(path):
    """찾는 폴더 → 사람이 알아볼 이름 ("작업 폴더", "다운로드")."""
    p = os.path.realpath(path)
    if p == os.path.realpath(config.work_dir()):
        return "작업 폴더"
    return {"Downloads": "다운로드", "Desktop": "데스크탑", "Documents": "문서", "Pictures": "그림"}.get(os.path.basename(p), os.path.basename(p))


_LAST = {"blocked": False}


def photos_blocked():
    """사진 보관함을 쓰기로 했는데 마지막으로 읽으려 할 때 macOS 가 막았는가."""
    return bool(conf().get("photos")) and _LAST["blocked"]


def why_none():
    """최근 그림을 못 찾았을 때 덧붙일 까닭 한 줄."""
    if photos_blocked():
        return "Mac 의 사진 보관함을 읽을 권한이 아직 없어요."
    if not conf().get("photos"):
        return "Mac 의 폴더(%s)만 찾아봤어요." % ", ".join(root_name(r) for r in roots())
    return ""


def _skips():
    out = []
    for s in conf().get("skip") or []:
        try:
            out.append(re.compile(str(s), re.I))
        except re.error:
            continue
    return out


def allowed(path, root_list=None):
    """찾아 줘도 되는 파일인가: 찾는 폴더 안에 있고, 비밀 파일·건너뛸 경로가 아님."""
    p = os.path.realpath(path)
    extra = [os.path.realpath(os.path.join(config.work_dir(), config.workshop(), "첨부"))]
    for r in (root_list or roots()) + extra:
        if p.startswith(r + os.sep):
            rel = p[len(r):]
            if NEVER.search(rel) or any(s.search(p) for s in _skips()):
                return False
            return True
    return False


# ---- 찾을 말 풀기
def _day0(t=None):
    lt = time.localtime(t or time.time())
    return time.mktime((lt.tm_year, lt.tm_mon, lt.tm_mday, 0, 0, 0, 0, 0, -1))


def parse(q):
    """찾을 말 → {"words": [이름에 들어갈 낱말], "kind": 종류|None, "since", "until": 때(초)|None, "n": 몇 개|None, "when": 때를 이르는 말}"""
    t = " ".join(unicodedata.normalize("NFC", str(q or "")).split())
    now, d0 = time.time(), _day0()
    since = until = None
    when = ""
    wd = time.localtime().tm_wday
    for pat, s, u, w in [
        (r"오늘|방금|아까", d0, None, "오늘"), (r"어제", d0 - 86400, d0, "어제"), (r"그제|그저께", d0 - 2 * 86400, d0 - 86400, "그저께"),
        (r"이번\s*주", d0 - wd * 86400, None, "이번 주"), (r"지난\s*주|저번\s*주", d0 - (wd + 7) * 86400, d0 - wd * 86400, "지난주"),
        (r"이번\s*달", d0 - (time.localtime().tm_mday - 1) * 86400, None, "이번 달"), (r"지난\s*달|저번\s*달", d0 - (time.localtime().tm_mday + 31) * 86400, d0 - (time.localtime().tm_mday - 1) * 86400, "지난달"),
    ]:
        if re.search(pat, t):
            since, until, when = s, u, w
            break
    m = re.search(r"(\d+)\s*일\s*전", t)
    if m and since is None:
        since, until, when = d0 - int(m.group(1)) * 86400, d0 - (int(m.group(1)) - 1) * 86400, "%s일 전" % m.group(1)
    kind = next((k for k, pat in KIND_WORDS if re.search(pat, t, re.I)), None)
    n = None
    m = re.search(r"(\d+)\s*(장|개|컷)?(?=\s|$|[^\d일])", re.sub(r"\d+\s*일\s*전", "", t))
    if m and (m.group(2) or re.search(r"(스크린\s*샷|캡처|캡쳐|사진)\s*%s" % re.escape(m.group(1)), t)):
        n = int(m.group(1))
    else:
        m = re.search(r"(한|두|세|네|다섯|여섯|일곱|여덟|아홉|열)\s*(장|개)", t)
        if m:
            n = NUM[m.group(1)]
    words = []
    for w in re.split(r"[\s,./\"'“”‘’()\[\]<>~!?]+", re.sub(r"\d+\s*(장|개|컷|일\s*전)", " ", t)):
        w = w.strip()
        if not w or w in STOP:
            continue
        if any(re.fullmatch(pat, w, re.I) for _, pat in KIND_WORDS):
            continue
        for e in ENDS:
            if len(w) - len(e) >= 2 and w.endswith(e):
                w = w[:-len(e)]
                break
        if len(w) >= 2 and w not in STOP and w not in words:
            words.append(w)
    return {"words": words[:6], "kind": kind, "since": since, "until": until, "n": n, "when": when}


# ---- 이 컴퓨터에서 찾기
def _place(path):
    """경로 → 사람이 알아볼 자리 이름."""
    home = os.path.expanduser("~")
    names = {"Downloads": "다운로드", "Desktop": "데스크탑", "Documents": "문서", "Pictures": "그림"}
    d = os.path.dirname(os.path.realpath(path))
    wd = os.path.realpath(config.work_dir())
    if d == wd or d.startswith(wd + os.sep):   # 작업 폴더 안은 "작업 폴더 › 벽화"
        rest = [x for x in d[len(wd):].split("/") if x]
        return "작업 폴더" + (" › " + rest[-1] if rest else "")
    rel = d[len(home):].strip("/") if d.startswith(home) else d
    parts = [p for p in rel.split("/") if p]
    if not parts:
        return "홈 폴더"
    head = names.get(parts[0], parts[0])
    return head if len(parts) == 1 else "%s › %s" % (head, parts[-1])


def _kind_of(path):
    ext = os.path.splitext(path)[1].lower()
    if ext in IMG or ext == ".svg":
        return "image"
    if ext in KINDS["audio"]:
        return "audio"
    if ext in KINDS["video"]:
        return "video"
    return {".pdf": "pdf", ".html": "html", ".md": "text", ".txt": "text", ".csv": "text", ".json": "text"}.get(ext, "file")


def _plain(name):
    """견줄 이름. macOS 는 한글 이름을 자모로 풀어 두기도 해서 모으고, 띄어쓰기·밑줄·줄표·점은 없는 셈 친다."""
    return re.sub(r"[\s_\-·.]+", "", unicodedata.normalize("NFC", name).lower())


def _hits(rel, p):
    """찾는 폴더 아래 경로(rel)에 낱말이 몇 개 들었나 → (폴더 이름까지 보아, 파일 이름에만). 찾는 종류가 아니면 None."""
    k = p.get("kind")
    if k and not rel.lower().endswith(KINDS[k]):
        return None
    whole, name = _plain(rel), _plain(os.path.basename(rel))
    words = [_plain(w) for w in p.get("words") or []]
    return sum(w in whole for w in words), sum(w in name for w in words)


def _in_place(q, every):
    """찾을 곳을 짚은 말이면 → ([그 폴더], 나머지 말). 찾아도 되는 폴더 안일 때만."""
    for pat, path in PLACES:
        m = pat.search(q)
        there = os.path.realpath(os.path.expanduser(path or config.work_dir())) if m else ""
        if m and os.path.isdir(there) and any(there == r or there.startswith(r + os.sep) for r in every):
            return [there], " ".join((q[:m.start()] + " " + q[m.end():]).split())
    return [], q


def _spotlight(root, query, cap, end):
    """폴더 하나를 Spotlight 에 물은 답. 시계(end)가 다 되면 그때까지 온 것만. 물을 수 없으면 None."""
    out, left = [], end - time.time()
    if left <= 0.2:
        return out
    try:
        proc = subprocess.Popen(["/usr/bin/mdfind", "-onlyin", root, query], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    except OSError:
        return None
    timer = threading.Timer(left, proc.kill)   # Spotlight 가 아무 말이 없어도 시계가 끊는다
    timer.daemon = True
    timer.start()
    try:
        for line in proc.stdout:
            path = line.rstrip("\n")
            if path and not NEVER.search(path[len(root):]):
                out.append(path)
            if len(out) >= cap or time.time() > end:
                break
    finally:
        timer.cancel()
        with oops.quiet():
            proc.kill()
    return out


def _mdfind(p, root_list, cap=2500, budget=4.0, loose=False):
    """Spotlight 로 후보 경로를 모은다. 폴더마다 따로 물어 한 폴더의 찌꺼기가 다른 폴더를 가리지 않게 하고, 한꺼번에 물어 가장 느린 폴더만큼만 기다린다.
    loose 면 낱말이 하나라도 이름에 든 파일과 폴더."""
    conds = []
    names = ['kMDItemFSName == "*%s*"cd' % w.replace('\\', "").replace('"', "") for w in p.get("words") or []]
    k = p.get("kind") if not loose else None
    if k == "shot":   # 화면 찍은 것은 Spotlight 가 바로 안다. 그림 전체를 모아 하나씩 묻지 않는다
        conds.append('(kMDItemIsScreenCapture == 1 || kMDItemFSName == "*스크린샷*"cd || kMDItemFSName == "*screenshot*"cd || kMDItemFSName == "*캡처*"cd)')
    elif k == "image":
        conds.append('kMDItemContentTypeTree == "public.image"')
    conds += ["(" + " || ".join(names) + ")"] if loose else names
    if p.get("since") and not loose:   # 폴더가 바뀐 때는 그 안의 파일과 다르다
        conds.append("kMDItemFSContentChangeDate >= $time.iso(%s)" % time.strftime("%Y-%m-%dT%H:%M:%S%z", time.localtime(p["since"])))
    if p.get("until") and not loose:
        conds.append("kMDItemFSContentChangeDate < $time.iso(%s)" % time.strftime("%Y-%m-%dT%H:%M:%S%z", time.localtime(p["until"])))
    if not conds:
        return None
    query, end = " && ".join(conds), time.time() + budget   # 모든 폴더를 합쳐 이 시간 안에 (대화 답이 늦지 않게)
    with ThreadPoolExecutor(max(1, len(root_list))) as pool:
        found = list(pool.map(lambda root: _spotlight(root, query, cap, end), root_list))
    return None if None in found else [path for part in found for path in part]


def _walk(p, root_list, cap=30000, budget=None, loose=False):
    out, seen = [], 0
    end = time.time() + budget if budget else None
    for r in root_list:
        for d, dirs, files in os.walk(r):
            dirs[:] = [x for x in dirs if not NEVER.search("/" + x + "/") and not PACK.search(x)]
            if end and time.time() > end:
                return out
            for f in files:
                seen += 1
                if seen > cap:
                    return out
                if NEVER.search("/" + f):
                    continue
                hit = _hits(os.path.join(d[len(r):], f), p)
                if hit and (hit[0] if loose else hit[1] == len(p.get("words") or [])):
                    out.append(os.path.join(d, f))
    return out


def _look(p, root_list, loose, left):
    """후보 파일들. macOS 는 Spotlight 에게 묻고, 모르는 곳(색인에서 뺀 폴더, 막 만든 파일)일 수 있으면 짧게 직접 훑는다 → (경로들, Spotlight 가 골랐나)"""
    got = _mdfind(p, root_list, budget=min(4.0, left), loose=loose) if sys.platform == "darwin" and os.path.exists("/usr/bin/mdfind") else None
    if got is None:
        return _walk(p, root_list, loose=loose), False
    if loose:   # 낱말이 폴더 이름에 들었으면 그 안의 파일
        files, folders = [], []
        for path in got:
            (folders if os.path.isdir(path) and not PACK.search(path) else files).append(path)
        return files + _walk({}, folders, cap=20000, budget=1.5), False
    return (got, True) if got else (_walk(p, root_list, cap=20000, budget=min(2.0, left)), False)


def _gather(p, root_list, loose, limit, mine, end):
    p, days = dict(p), None
    if not p["words"] and not p.get("since"):   # 무엇인지 말이 없으면 최근 것부터
        days = int(conf().get("days") or 30)
        p["since"] = time.time() - days * 86400
    shop = os.path.realpath(os.path.join(config.work_dir(), config.workshop()))
    paths, spot = _look(p, root_list, loose, max(0.5, end - time.time()))
    skips = _skips()
    rows, asked = [], 0
    for path in dict.fromkeys(paths):
        root = next((r for r in root_list if path.startswith(r + os.sep)), "")
        hit = _hits(path[len(root):], p)
        if not hit or (loose and not hit[0]) or (not loose and hit[1] < len(p["words"])) or any(x.search(path) for x in skips):
            continue
        if mine and os.path.realpath(path).startswith(shop + os.sep):
            continue
        try:
            st = os.stat(path)
        except OSError:
            continue
        if not os.path.isfile(path):
            continue
        if p.get("since") and st.st_mtime < p["since"]:
            continue
        if p.get("until") and st.st_mtime >= p["until"]:
            continue
        if p.get("kind") == "shot" and not spot and not SHOT_NAME.search(os.path.basename(path)):
            asked += 1   # 이름으로 모를 때만 하나씩 묻되, 오래 걸리지 않게 앞의 몇십 개만
            if asked > 40 or not _is_shot(path):
                continue
        rows.append((hit, st.st_mtime, path, st.st_size))
    if loose:   # 낱말이 가장 많이 든 것만. 폴더 이름까지 보아 모두 들었으면 꼭 맞는 것이다
        most = max([r[0][0] for r in rows] or [0])
        rows = [r for r in rows if r[0][0] == most]
        loose = most < len(p["words"])
    rows.sort(reverse=True)
    return {"items": [item(path, mt, size) for _, mt, path, size in rows[:limit]], "total": len(rows), "words": p["words"],
            "when": p.get("when") or "", "kind": p.get("kind"), "days": days, "roots": root_list, "loose": bool(rows) and loose}


def mac(q, where="file", limit=12, mine=False, parsed=None):
    """파일·사진 찾기. → {"items": [...], "total": 찾은 수, "words", "when", "kind", "days": 말이 없어 최근 며칠로 좁혔으면 그 날 수,
    "roots": 찾아본 폴더들, "loose": 말한 그대로는 없어 비슷한 것을 찾았나}
    파일 이름에서 먼저 찾고, 없으면 폴더 이름까지 보고 비슷한 것도 찾는다. 찾을 곳을 짚은 말이면 거기부터 본다.
    mine=True 면 AI 가 만든 것이 쌓이는 작업실은 빼고 찾는다 ("내가 찍은 스크린샷")."""
    every, end = roots(), time.time() + 6
    there, rest = _in_place(q, every)
    p = dict(parsed or parse(rest))
    if where == "photo" and p.get("kind") not in ("image", "shot"):
        p["kind"] = "image"
    for root_list in ([there] if there else []) + [every]:
        for loose in (False, True) if p["words"] else (False,):
            got = _gather(p, root_list, loose, limit, mine, end)
            if got["items"]:
                return got
    return got


def _is_shot(path):
    """이름으로 알 수 없을 때 Spotlight 에 화면 찍은 것인지 묻는다 (macOS 만)."""
    if sys.platform != "darwin":
        return False
    try:
        r = subprocess.run(["/usr/bin/mdls", "-raw", "-name", "kMDItemIsScreenCapture", path], capture_output=True, text=True, timeout=2)
        return r.stdout.strip() == "1"
    except Exception:
        return False


def day_text(ts):
    lt, now = time.localtime(ts), time.localtime()
    if (lt.tm_year, lt.tm_yday) == (now.tm_year, now.tm_yday):
        return "오늘 %02d:%02d" % (lt.tm_hour, lt.tm_min)
    if _day0() - 86400 <= ts < _day0():
        return "어제 %02d:%02d" % (lt.tm_hour, lt.tm_min)
    if lt.tm_year == now.tm_year:
        return "%d월 %d일" % (lt.tm_mon, lt.tm_mday)
    return "%d년 %d월 %d일" % (lt.tm_year, lt.tm_mon, lt.tm_mday)


def item(path, mtime=None, size=None):
    if mtime is None:
        st = os.stat(path)
        mtime, size = st.st_mtime, st.st_size
    k = key(path)
    d = {"name": unicodedata.normalize("NFC", os.path.basename(path)), "where": unicodedata.normalize("NFC", _place(path)), "at": int(mtime), "day": day_text(mtime), "kind": _kind_of(path),
         "size": int(size or 0), "url": "/found/" + k}
    if d["kind"] in ("image", "video", "pdf", "text", "html"):
        d["thumb"] = "/found/%s/thumb" % k
    return d


# ---- 찾은 파일을 여는 표
def _secret():
    p = os.path.join(DATA, "found.key")
    with suppress(OSError):
        with open(p, "rb") as f:
            s = f.read()
        if len(s) >= 16:
            return s
    s = os.urandom(32)
    os.makedirs(DATA, exist_ok=True)
    fd = os.open(p, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "wb") as f:
        f.write(s)
    return s


def key(path):
    raw = os.path.realpath(path).encode("utf-8")
    sig = hmac.new(_secret(), raw, hashlib.sha256).hexdigest()[:20]
    return base64.urlsafe_b64encode(raw).decode("ascii").rstrip("=") + "." + sig


def resolve(k):
    """표 → 진짜 경로. 서명이 틀리거나, 이제는 찾아 주면 안 되는 자리면 None."""
    try:
        b, sig = str(k).rsplit(".", 1)
        raw = base64.urlsafe_b64decode(b + "=" * (-len(b) % 4))
    except Exception:
        return None
    if not hmac.compare_digest(hmac.new(_secret(), raw, hashlib.sha256).hexdigest()[:20], sig):
        return None
    path = raw.decode("utf-8", "replace")
    if not os.path.isfile(path) or not allowed(path):
        return None
    return path


# ---- 플롭이 한 일에서 찾기
def plop(q, store, limit=6):
    """끝낸 일과 결과에서 찾는다. → {"items": [{"id", "title", "day", "at", "summary", "path"}], "total", "words"}"""
    p = parse(q)
    words = [w for w in p["words"] if w not in ("플롭",)]
    needles = [w.lower() for w in words]
    score = scorer(needles)
    # 먼저 가벼운 번호로 최근 600건을 정한다. 날짜만 찾을 때는 요청 원문을 읽지 않는다.
    raw = ", j.raw" if needles else ""
    rows = store.q(f"""SELECT j.id, j.title, j.summary, j.path, j.finished, j.created{raw}
                       FROM (SELECT id FROM jobs
                             WHERE status='done' AND IFNULL(kind,'') NOT IN ('mission','review','quick')
                             ORDER BY finished DESC, id LIMIT 600) recent
                       JOIN jobs j ON j.id = recent.id ORDER BY j.finished DESC, j.id""")
    scored = []
    for r in rows:
        at = r["finished"] or r["created"] or 0
        if p.get("since") and at < p["since"]:
            continue
        if p.get("until") and at >= p["until"]:
            continue
        hit = 0
        if needles:
            hay = "%s %s %s" % (r["title"] or "", r["raw"] or "", r["summary"] or "")
            hit = score(hay)
            if not hit:
                continue
        scored.append((hit, at, r))
    scored.sort(key=lambda x: (x[0], x[1]), reverse=True)
    items = []
    for hit, at, r in scored[:limit]:
        d = {"id": r["id"], "title": r["title"], "at": int(at), "day": day_text(at)}
        if r["summary"]:
            d["summary"] = r["summary"][:160]
        if r["path"]:
            d["path"] = r["path"]
        items.append(d)
    return {"items": items, "total": len(scored), "words": words, "when": p.get("when") or ""}


# ---- 가장 최근 그림 n 개 (일에 붙이기)
def shots(n=5, kind="shot", since=None):
    """→ [(경로, 찍은 때)] 최근 것부터. 사진 보관함을 쓰기로 했으면(설정 find.photos) 거기서 먼저, 없으면 폴더에서."""
    n = max(1, min(int(n or 5), 10))
    out = []
    if conf().get("photos"):
        try:
            out = photos(n, kind, since)
            _LAST["blocked"] = False
        except PermissionError:
            out, _LAST["blocked"] = [], True
        except Exception:
            out = []
    if len(out) < n:
        p = {"words": [], "kind": kind, "since": since or time.time() - 30 * 86400, "until": None, "n": n, "when": ""}
        got = mac("", "photo", limit=n, mine=True, parsed=p)
        have = set(x[0] for x in out)
        for it in got["items"]:
            path = resolve(it["url"].split("/found/", 1)[1])
            if path and path not in have:
                out.append((path, it["at"]))
    out.sort(key=lambda x: x[1], reverse=True)
    return out[:n]


def photos_dir():
    return os.path.expanduser(str(conf().get("photos_library") or "~/Pictures/Photos Library.photoslibrary"))


def photos(n=5, kind="shot", since=None):
    """macOS 사진 보관함에서 최근 그림. 보관함을 읽을 허락(개인정보 보호 › 사진)이 없으면 PermissionError.
    → [(읽을 수 있는 파일 경로, 찍은 때)]. 원본이 Mac 에 없으면(저장 공간 최적화) 보관함이 만들어 둔 작은 사본을 준다."""
    lib = photos_dir()
    db = os.path.join(lib, "database", "Photos.sqlite")
    if not os.path.exists(db):
        if os.path.lexists(lib):   # 보관함은 있는데 안을 볼 수 없다: macOS 가 막은 것
            try:
                os.listdir(os.path.join(lib, "database"))
            except PermissionError:
                raise
            except OSError:
                pass
        return []
    try:
        con = sqlite3.connect("file:%s?mode=ro" % db.replace("?", "%3f"), uri=True, timeout=3)
        con.row_factory = sqlite3.Row
        cols = set(r["name"] for r in con.execute("PRAGMA table_info(ZASSET)"))
    except sqlite3.DatabaseError as e:   # macOS 가 막으면 "authorization denied" (DatabaseError)
        raise PermissionError(str(e))
    if not cols:
        return []
    where = ["ZTRASHEDSTATE = 0"] if "ZTRASHEDSTATE" in cols else []
    if "ZHIDDEN" in cols:
        where.append("ZHIDDEN = 0")
    if "ZKIND" in cols:
        where.append("ZKIND = 0")   # 사진만 (영상 제외)
    if kind == "shot":
        if "ZISDETECTEDSCREENSHOT" in cols:
            where.append("ZISDETECTEDSCREENSHOT = 1")
        elif "ZKINDSUBTYPE" in cols:
            where.append("ZKINDSUBTYPE = 10")
    APPLE = 978307200   # 2001-01-01
    if since:
        where.append("ZDATECREATED >= %f" % (since - APPLE))
    sql = "SELECT ZUUID, ZFILENAME, ZDIRECTORY, ZDATECREATED FROM ZASSET" + (" WHERE " + " AND ".join(where) if where else "") + " ORDER BY ZDATECREATED DESC LIMIT %d" % (n * 3)
    out = []
    try:
        rows = con.execute(sql).fetchall()
    finally:
        con.close()
    for r in rows:
        uuid, name, d = r["ZUUID"], r["ZFILENAME"] or "", r["ZDIRECTORY"] or ""
        cands = [os.path.join(lib, "resources", "derivatives", d, "%s_1_105_c.jpeg" % uuid),
                 os.path.join(lib, "resources", "derivatives", d, "%s_1_102_o.jpeg" % uuid),
                 os.path.join(lib, "originals", d, name)]
        if name.lower().endswith((".png", ".jpg", ".jpeg")):
            cands.insert(0, cands.pop())   # 원본이 바로 읽을 수 있는 형식이면 원본 먼저
        path = next((c for c in cands if os.path.isfile(c)), None)
        if path:
            out.append((path, (r["ZDATECREATED"] or 0) + APPLE))
        if len(out) >= n:
            break
    return out


def attach(paths, work_dir=None):
    """찾은 그림을 작업실의 첨부 폴더로 복사하고, AI 에게 줄 [첨부] 글 덩어리를 돌려준다 (server.save_files 와 같은 꼴)."""
    if not paths:
        return ""
    folder = os.path.join(work_dir or config.work_dir(), config.workshop(), "첨부", time.strftime("%Y-%m-%d"))
    os.makedirs(folder, exist_ok=True)
    stamp, lines = time.strftime("%H%M%S"), []
    for i, (src, at) in enumerate(paths, 1):
        ext = os.path.splitext(src)[1].lower() or ".png"
        dst = os.path.join(folder, "%s-찾음-%d%s" % (stamp, i, ext))
        try:
            shutil.copyfile(src, dst)
        except OSError:
            continue
        if ext == ".heic" and sys.platform == "darwin":   # AI 가 바로 읽을 수 있는 형식으로
            jpg = dst[:-5] + ".jpg"
            with oops.quiet():
                subprocess.run(["/usr/bin/sips", "-s", "format", "jpeg", dst, "--out", jpg], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
                if os.path.isfile(jpg) and os.path.getsize(jpg) > 0:
                    dst = jpg
        lines.append("- 사진: %s (%s에 찍음)" % (dst, day_text(at)))
    if not lines:
        return ""
    return "\n\n[첨부]\n" + "\n".join(lines) + "\n(사진은 Read 도구로 그 파일을 열어 내용을 직접 보고 처리한다. 사용자가 말한 최근 스크린샷·사진을 plop 이 찾아 붙인 것이다.)"


# ---- "최근 스크린샷 5장 참고해서 …": 일에 붙일 그림을 말로 가리켰는가
_REF_KIND = re.compile(r"스크린\s*샷|캡처|캡쳐|화면\s*찍")
_REF_CUE = re.compile(r"최근|방금|아까|오늘|어제|마지막|요즘|찍은|찍어\s*[둔놓]|캡처한|캡쳐한|캡처해\s*[둔놓]|참고|\d\s*(장|개)|[한두세네]\s*장")


def wanted(text):
    """맡기는 말이 최근 스크린샷(또는 최근에 찍은 사진)을 가리키면 {"n", "kind", "since"}, 아니면 None."""
    t = " ".join(str(text or "").split())
    shot = bool(_REF_KIND.search(t))
    photo = bool(re.search(r"(최근|방금|아까|오늘|어제).{0,8}(찍은|받은)?\s*(사진|이미지)|찍은\s*(사진|이미지)", t))
    if not ((shot and _REF_CUE.search(t)) or photo):
        return None
    p = parse(t)
    top = int(conf().get("max_attach") or 10)
    n = p["n"] or (top if re.search(r"(스크린\s*샷|캡처|캡쳐|사진)\s*(들|중|가운데)|캡처한\s*(거|것)|전부|모두|다\s", t) else 5)
    return {"n": max(1, min(n, top)), "kind": "shot" if shot else "image", "since": p["since"]}


VIEW = (".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".bmp", ".avif",
        ".mp4", ".mov", ".m4v", ".webm",
        ".mp3", ".m4a", ".wav", ".aac", ".ogg", ".oga", ".opus", ".flac", ".aiff", ".aif", ".caf",
        ".md", ".txt", ".csv", ".json", ".html", ".pdf", ".hwp", ".hwpx", ".xlsx", ".docx", ".pptx", ".xls", ".doc", ".ppt", ".zip")


def viewable(rel):
    """일의 결과 경로가 화면에서 열 수 있는 파일인가 (서버의 /jobs/N/file 과 같은 기준의 가벼운 확인)."""
    if not rel:
        return False
    root = os.path.realpath(os.path.join(config.work_dir(), config.workshop()))
    p = os.path.realpath(os.path.join(config.work_dir(), rel))
    return p.startswith(root + os.sep) and p.lower().endswith(VIEW) and os.path.isfile(p)
