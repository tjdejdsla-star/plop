# -*- coding: utf-8 -*-
"""핀터레스트 주소 읽기: 로그인 없이, 공개 페이지만 읽는다.

    python3 pinterest.py <주소> [--save 폴더] [--max 12] [--json]

- 핀(pinterest.com/pin/<번호>/, kr.pinterest.com 등 나라별 주소, pin.it 단축 주소)
  제목, 설명, 그림 설명(alt), 핀터레스트가 붙인 낱말, 원래 출처 주소, 보드, 올린 사람, 대표 색, 저장 수,
  원본 그림 주소(여러 장 핀과 영상 핀의 표지도)를 가져온다.
- 보드(pinterest.com/<사람>/<보드>/)와 섹션: 보드 이름·설명·핀 수 + 최근 핀들(공개 RSS, 최대 25개).
- 사람(pinterest.com/<사람>/): 최근 핀들(공개 RSS).
- 그 밖의 핀터레스트 페이지(검색, 아이디어): 페이지 제목과 미리 보이는 그림들.
- --save 폴더: 그림을 그 폴더에 받아 두고, 핀.json·핀.md 를 함께 남긴다(AI 가 그림 파일을 직접 열어 보게).

표준 라이브러리만 쓴다. 공개 페이지(HTML 에 실려 오는 자료, RSS, 그림 서버)만 읽고, 로그인·내부 API 는 쓰지 않는다.
핀터레스트 밖의 주소로 넘어가면 따라가지 않는다(그림은 i.pinimg.com 에서만 받는다).
"""
from __future__ import annotations
import html as _html, json, os, re, sys, time, urllib.error, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor

UA = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) "
      "Chrome/131.0.0.0 Safari/537.36")
PAGE_CAP = 8 * 1024 * 1024
IMG_CAP = 12 * 1024 * 1024
RESERVED = {"pin", "search", "ideas", "today", "explore", "business", "_", "resource", "settings", "login", "signup",
            "password", "about", "categories", "topics", "videos", "shopping", "news_hub", "homefeed", "help"}
URL_RE = re.compile(r"https?://(?:[a-z0-9-]+\.)*(?:pinterest\.[a-z.]{2,8}|pin\.it)/[^\s<>\"'`]*", re.I)


class PinError(Exception):
    pass


# ------------------------------------------------------------ 주소
def host_of(url):
    try:
        return (urllib.parse.urlsplit(url).hostname or "").lower()
    except ValueError:
        return ""


def is_pinterest(url):
    h = host_of(url)
    return h == "pin.it" or "pinterest" in h.split(".")


def find_urls(text):
    out = []
    for u in URL_RE.findall(str(text or "")):
        u = u.rstrip(".,;:!?)]}>。，、")
        if u not in out:
            out.append(u)
    return out


def _safe_page(url):
    if not url.lower().startswith("https://") and not url.lower().startswith("http://"):
        raise PinError("핀터레스트 주소가 아니에요")
    if not is_pinterest(url) and host_of(url) != "api.pinterest.com":
        raise PinError("핀터레스트 밖으로 넘어가는 주소예요: %s" % host_of(url))


class _Redir(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        _safe_page(newurl)   # 핀터레스트 밖으로는 따라가지 않는다
        return super().redirect_request(req, fp, code, msg, headers, newurl)


_OPENER = urllib.request.build_opener(_Redir)


def _get(url, timeout=20, cap=PAGE_CAP, accept="text/html,application/xhtml+xml,*/*;q=0.8"):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": accept, "Accept-Language": "ko-KR,ko;q=0.9,en;q=0.8"})
    try:
        with _OPENER.open(req, timeout=timeout) as r:
            data = r.read(cap + 1)
            if len(data) > cap:
                raise PinError("페이지가 너무 커요")
            return r.geturl(), data, r.headers.get("Content-Type", "")
    except urllib.error.HTTPError as e:
        raise PinError({404: "없는 핀이거나 비공개예요 (404)", 403: "핀터레스트가 막았어요 (403)",
                        429: "핀터레스트가 잠시 막았어요, 조금 뒤에 다시 (429)"}.get(e.code, "열리지 않아요 (%d)" % e.code))
    except (urllib.error.URLError, TimeoutError, OSError) as e:
        raise PinError("연결하지 못했어요 (%s)" % (getattr(e, "reason", None) or type(e).__name__))


class _NoRedir(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


def _resolve(url, hops=5):
    """단축 주소를 페이지를 받지 않고 넘어가는 곳만 따라가 푼다."""
    op = urllib.request.build_opener(_NoRedir)
    for _ in range(hops):
        _safe_page(url)
        req = urllib.request.Request(url, headers={"User-Agent": UA}, method="HEAD")
        try:
            with op.open(req, timeout=15) as r:
                return r.geturl()
        except urllib.error.HTTPError as e:
            loc = e.headers.get("Location")
            if e.code in (301, 302, 303, 307, 308) and loc:
                url = urllib.parse.urljoin(url, loc)
                if host_of(url) not in ("pin.it", "api.pinterest.com"):
                    _safe_page(url)
                    return url
                continue
            if e.code == 405:   # HEAD 를 안 받으면 보통 받기로
                return _get(url, timeout=15)[0]
            raise PinError("단축 주소를 풀지 못했어요 (%d)" % e.code)
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            raise PinError("연결하지 못했어요 (%s)" % (getattr(e, "reason", None) or type(e).__name__))
    raise PinError("단축 주소가 너무 여러 번 넘어가요")


def where(url):
    """→ ("pin", 번호) | ("board", "사람/보드") | ("section", "사람/보드/섹션") | ("profile", "사람") | ("page", 경로)"""
    p = [s for s in urllib.parse.urlsplit(url).path.split("/") if s]
    if len(p) >= 2 and p[0] == "pin":
        return "pin", p[1]
    if not p or p[0].lower() in RESERVED:
        return "page", "/".join(p)
    if len(p) == 1:
        return "profile", p[0]
    if len(p) == 2:
        return "board", "/".join(p[:2])
    return "section", "/".join(p[:3])


def canon(url):
    """단축 주소(pin.it)는 실제 주소로 풀고, 나라별 주소·추적값을 걷어 낸 www.pinterest.com 주소."""
    _safe_page(url)
    short = host_of(url) == "pin.it"
    if short:
        url = _resolve(url)
    kind, key = where(url)
    if kind == "page":
        if short and not key:
            raise PinError("단축 주소가 가리키는 핀을 찾지 못했어요 (지워졌거나 잘못된 주소)")
        return url, kind, key
    path = {"pin": "/pin/%s/", "board": "/%s/", "section": "/%s/", "profile": "/%s/"}[kind] % key
    return "https://www.pinterest.com" + path, kind, key


# ------------------------------------------------------------ 페이지 안의 자료
def _relay(page):
    dec, out = json.JSONDecoder(), []
    for m in re.finditer(r"__PWS_RELAY_REGISTER_COMPLETED_REQUEST__\(\"[^\"]*\",\s*", page):
        try:
            o, _ = dec.raw_decode(page, m.end())
        except ValueError:
            continue
        if isinstance(o, dict):
            out.append(o.get("data") or {})
    return out


def _script_json(page, sid):
    m = re.search(r'<script[^>]*id="%s"[^>]*>(.*?)</script>' % sid, page, re.S)
    if not m:
        return None
    try:
        return json.loads(m.group(1))
    except ValueError:
        return None


def _ldjson(page):
    for m in re.finditer(r'<script[^>]*application/ld\+json[^>]*>(.*?)</script>', page, re.S):
        try:
            o = json.loads(m.group(1))
        except ValueError:
            continue
        if isinstance(o, dict):
            return o
    return {}


def _meta(page):
    out = {}
    for m in re.finditer(r"<meta\b[^>]*>", page):
        tag = m.group(0)
        k = re.search(r'(?:property|name)="([^"]+)"', tag)
        v = re.search(r'content="([^"]*)"', tag)
        if k and v and k.group(1) not in out:
            out[k.group(1)] = _html.unescape(v.group(1))
    return out


def _walk(o, fn):
    if isinstance(o, dict):
        fn(o)
        for v in o.values():
            _walk(v, fn)
    elif isinstance(o, list):
        for v in o:
            _walk(v, fn)


def _clean(s, cap=2000):
    s = _html.unescape(str(s or ""))
    s = re.sub(r"<[^>]+>", " ", s)
    return re.sub(r"\s+", " ", s).strip()[:cap]


def _longest(*xs):
    xs = [_clean(x) for x in xs if isinstance(x, str) and _clean(x)]
    return max(xs, key=len) if xs else ""


_IMG = re.compile(r"https://i\.pinimg\.com/(?:originals|1200x|736x|564x|474x)/[0-9a-f]{2}/[0-9a-f]{2}/[0-9a-f]{2}/[0-9a-f]{32}\.(?:jpg|jpeg|png|gif|webp)", re.I)


def _sig(u):
    m = re.search(r"([0-9a-f]{32})", u)
    return m.group(1) if m else u


def big(u):
    """작은 그림 주소를 원본 크기 주소로(같은 그림)."""
    return re.sub(r"i\.pinimg\.com/(?:\d+x\d*|\d+x)(?:_RS)?/", "i.pinimg.com/736x/", u) if u else u


def _imgs_in(o):
    """o 안의 그림 주소를 그림마다 가장 큰 것 하나씩."""
    rank = {"originals": 5, "1200x": 4, "736x": 3, "564x": 2, "474x": 1}
    best = {}
    for u in _IMG.findall(json.dumps(o)):
        s, r = _sig(u), rank.get(u.split("/")[3], 0)
        if s not in best or r > best[s][0]:
            best[s] = (r, u)
    return [u for _, u in best.values()]


def _video(o):
    urls = []
    _walk(o, lambda d: urls.extend(v for v in d.values() if isinstance(v, str) and re.search(r"\.(mp4|m3u8)(\?|$)", v)))
    mp4 = [u for u in urls if ".mp4" in u]
    def res(u):
        m = re.search(r"(\d{3,4})[pP]", u)
        return int(m.group(1)) if m else 0
    pick = sorted(mp4, key=res)
    return (pick[-1] if pick else (urls[0] if urls else "")) or ""


_SNAKE = {"grid_title": "gridTitle", "dominant_color": "dominantColor", "auto_alt_text": "autoAltText", "carousel_data": "carouselData",
          "story_pin_data": "storyPinData", "created_at": "createdAt", "repin_count": "repinCount", "seo_alt_text": "seoAltText",
          "closeup_unified_description": "closeupUnifiedDescription", "rich_metadata": "richMetadata", "pin_join": "pinJoin"}


def _snake_pin(page, pid):
    """예전 모양(이름에 밑줄)으로 실려 온 핀 자료를 지금 모양으로 옮긴다."""
    hits = []
    for sid in ("__PWS_INITIAL_PROPS__", "__PWS_DATA__"):
        _walk(_script_json(page, sid) or {}, lambda d: hits.append(d) if str(d.get("id")) == str(pid) and "images" in d else None)
    if not hits:
        return None
    d = max(hits, key=len)
    out = {"entityId": str(pid)}
    for k, v in d.items():
        out[_SNAKE.get(k, k)] = v
    imgs = d.get("images") if isinstance(d.get("images"), dict) else {}
    if imgs.get("orig"):
        out["images_orig"] = imgs["orig"]
    if imgs.get("736x"):
        out["images_736x"] = imgs["736x"]
    for who in ("pinner", "native_creator"):
        if isinstance(d.get(who), dict):
            out["pinner" if who == "pinner" else "nativeCreator"] = dict(d[who], fullName=d[who].get("full_name"))
    if isinstance((out.get("pinJoin") or {}).get("visual_annotation"), list):
        out["pinJoin"] = dict(out["pinJoin"], visualAnnotation=out["pinJoin"]["visual_annotation"])
    return out


_BOILER = re.compile(r"[^.。]*님이 찾은 핀입니다\.?|Pinterest에서 회원님만의 핀을 찾아 저장하세요\.?|This Pin was discovered by [^.]*\.?|"
                     r"Discover \(and save!\) your own Pins on Pinterest\.?", re.I)


def read_pin(pid, url=None, timeout=20):
    url = url or "https://www.pinterest.com/pin/%s/" % pid
    for attempt in (1, 2):   # 가끔 핀 자료 없이 빈 껍데기만 오는 때가 있어 한 번 더 받는다
        final, raw, _ = _get(url, timeout=timeout)
        page = raw.decode("utf-8", "replace")
        pins = []
        for d in _relay(page):
            for k, q in d.items():
                dd = (q or {}).get("data") if isinstance(q, dict) else None
                if k.startswith("v3GetPinQuery") and isinstance(dd, dict) and dd.get("entityId"):
                    pins.append(dd)
        if not pins:
            sn = _snake_pin(page, pid)
            pins = [sn] if sn else []
        if pins or "PinNotFound" in page:
            break
        time.sleep(0.6)
    if not pins and "PinNotFound" in page:
        raise PinError("로그인 없이는 열리지 않는 핀이에요 (광고·상품 핀이거나 비공개)")
    same = [dd for dd in pins if str(dd.get("entityId")) == str(pid)]
    if not same and pins:   # RSS 의 핀 주소처럼 번호가 아닌 이름으로 열었으면 페이지가 말하는 번호로
        pid = str(pins[0]["entityId"])
        same = [dd for dd in pins if str(dd.get("entityId")) == pid]
    pins = same
    p = {}
    for dd in sorted(pins, key=lambda x: -len(x)):   # 큰 것을 먼저, 빈 곳만 작은 것으로 채운다
        for k, v in dd.items():
            if v not in (None, "", [], {}) and k not in p:
                p[k] = v
    ld, meta = _ldjson(page), _meta(page)
    if not p and not ld and not meta.get("og:image"):
        raise PinError("핀 내용을 찾지 못했어요 (비공개이거나 페이지 모양이 바뀜)")
    g = lambda *ks: next((p[k] for k in ks if p.get(k)), None)
    img = ((g("images_orig") or {}).get("url") or g("imageLargeUrl") or (g("images_736x") or {}).get("url")
           or ld.get("image") or meta.get("og:image") or "")
    if isinstance(img, list):
        img = img[0] if img else ""
    rich = g("richMetadata") or {}
    board = g("board") or {}
    pinner = g("pinner") or {}
    attrib = g("closeupUnifiedAttribution") or g("nativeCreator") or {}
    join = g("pinJoin") or {}
    extra = [u for u in _imgs_in({k: p.get(k) for k in ("carouselData", "storyPinData", "storyPinDataId") if p.get(k)}) if _sig(u) != _sig(img)]
    vid = _video({k: p.get(k) for k in ("videos", "storyPinData") if p.get(k)})
    stats = (g("aggregatedPinData") or {}).get("aggregatedStats") or {}
    out = {
        "kind": "pin", "id": str(pid), "url": "https://www.pinterest.com/pin/%s/" % pid,
        "title": _clean(g("title", "gridTitle", "closeupUnifiedTitle") or ld.get("headline") or meta.get("og:title"), 300),
        "description": _longest(g("closeupUnifiedDescription"), g("description"), rich.get("description"), g("descriptionHtml"),
                                ld.get("articleBody") if not p else ""),
        "alt": _clean(g("autoAltText", "altText") or "", 600),
        "tags": [t for t in (join.get("visualAnnotation") or []) if isinstance(t, str)][:12],
        "topics": [b.get("name") for b in (join.get("seoBreadcrumbs") or []) if isinstance(b, dict) and b.get("name")][:4],
        "source": g("link", "trackedLink") or ((ld.get("sharedContent") or {}).get("url") if isinstance(ld.get("sharedContent"), dict) else "") or "",
        "domain": g("domain") or "",
        "board": {"name": board.get("name") or "", "url": ("https://www.pinterest.com" + board["url"]) if str(board.get("url") or "").startswith("/") else ""},
        "pinner": pinner.get("fullName") or pinner.get("username") or ((ld.get("author") or {}).get("name") if isinstance(ld.get("author"), dict) else "") or "",
        "made_by": attrib.get("fullName") or attrib.get("username") or "",
        "color": g("dominantColor") or "",
        "image": img, "size": [(g("images_orig") or {}).get("width"), (g("images_orig") or {}).get("height")],
        "more_images": extra[:12], "video": vid,
        "saves": stats.get("saves") or g("repinCount") or 0,
        "created": g("createdAt") or ld.get("datePublished") or "",
    }
    out["description"] = _BOILER.sub(" ", out["description"]).strip(" |")
    if not out["description"] and g("seoDescription"):
        out["description"] = _BOILER.sub(" ", _clean(g("seoDescription"))).strip(" |")
    sa = _clean(g("seoAltText") or "", 600)
    k = min(40, len(out["description"]))
    if not out["alt"] and sa and not (k >= 10 and sa[:k] == out["description"][:k]):   # 설명 앞부분 + 낱말을 이어 붙인 것은 겹치니 뺀다
        out["alt"] = sa
    return out


def _rss(path, cap, timeout=20):
    _, raw, _ = _get("https://www.pinterest.com/%s" % path, timeout=timeout, accept="application/rss+xml,application/xml,*/*")
    x = raw.decode("utf-8", "replace")
    pins = []
    for it in re.findall(r"<item>(.*?)</item>", x, re.S):
        link = re.search(r"<link>(.*?)</link>", it, re.S)
        title = re.search(r"<title>(.*?)</title>", it, re.S)
        desc = re.search(r"<description>(.*?)</description>", it, re.S)
        d = _html.unescape(desc.group(1)) if desc else ""
        img = re.search(r'<img src="([^"]+)"', d)
        pins.append({"url": (link.group(1).strip() if link else ""), "title": _clean(title.group(1) if title else "", 200),
                     "description": _clean(re.sub(r"<a[^>]*>.*?</a>", " ", d, flags=re.S), 400),
                     "image": big(img.group(1)) if img else ""})
        if len(pins) >= cap:
            break
    return pins


def read_board(key, cap=25, timeout=20):
    url = "https://www.pinterest.com/%s/" % key
    final, raw, _ = _get(url, timeout=timeout)
    page = raw.decode("utf-8", "replace")
    meta, slug = _meta(page), "/%s/" % key
    info = {}

    def grab(d):
        if not info and d.get("url") == slug and "pin_count" in d and d.get("name"):
            info.update(d)
    for sid in ("__PWS_INITIAL_PROPS__", "__PWS_DATA__"):
        _walk(_script_json(page, sid) or {}, grab)
    pins = []
    if key.count("/") == 1:
        try:
            pins = _rss("%s.rss" % key, cap, timeout)
        except PinError:
            pins = []
    if not pins:   # 섹션처럼 RSS 가 없으면 페이지에 미리 실려 온 그림들
        pins = [{"url": "", "title": "", "description": "", "image": u} for u in _imgs_in(re.findall(r'imageSrcSet="([^"]+)"', page))][:cap]
    owner = info.get("owner") or {}
    return {"kind": "board" if key.count("/") == 1 else "section", "id": key, "url": url,
            "title": _clean(info.get("name") or _untitle(meta.get("og:title", "")), 200),
            "description": _clean(info.get("description") or "", 1000),
            "owner": owner.get("full_name") or owner.get("username") or key.split("/")[0],
            "count": info.get("pin_count"), "followers": info.get("follower_count"),
            "image": meta.get("og:image", ""), "pins": pins}


def _untitle(t):
    t = re.sub(r"\s+on Pinterest$", "", t or "")
    return re.sub(r"^Pinterest\s*상의\s*", "", t)


def read_profile(user, cap=25, timeout=20):
    pins = _rss("%s/feed.rss" % user, cap, timeout)
    return {"kind": "profile", "id": user, "url": "https://www.pinterest.com/%s/" % user, "title": user, "description": "",
            "pins": pins}


def read_page(url, cap=25, timeout=20):
    final, raw, _ = _get(url, timeout=timeout)
    page = raw.decode("utf-8", "replace")
    meta = _meta(page)
    imgs = _imgs_in(re.findall(r'imageSrcSet="([^"]+)"', page))[:cap]
    return {"kind": "page", "id": "", "url": final, "title": _clean(meta.get("og:title") or "", 200),
            "description": _clean(meta.get("og:description") or "", 600),
            "pins": [{"url": "", "title": "", "description": "", "image": u} for u in imgs]}


def read(url, cap=25, timeout=20):
    """핀터레스트 주소 하나 → 읽은 것(dict). 못 읽으면 PinError."""
    full, kind, key = canon(url)
    if kind == "pin":
        return read_pin(key, timeout=timeout)
    if kind in ("board", "section"):
        return read_board(key, cap, timeout)
    if kind == "profile":
        return read_profile(key, cap, timeout)
    return read_page(full, cap, timeout)


# ------------------------------------------------------------ 그림 받기
def _ext(u):
    m = re.search(r"\.(jpg|jpeg|png|gif|webp)(?:\?|$)", u, re.I)
    return "." + (m.group(1).lower() if m else "jpg")


def fetch_image(u, dest, timeout=25):
    if host_of(u) != "i.pinimg.com":
        return None
    tries = [u] + ([u.replace("/originals/", "/736x/")] if "/originals/" in u else [])
    for t in tries:
        try:
            req = urllib.request.Request(t, headers={"User-Agent": UA, "Accept": "image/*"})
            with urllib.request.urlopen(req, timeout=timeout) as r:
                data = r.read(IMG_CAP + 1)
            if len(data) > IMG_CAP:   # 너무 큰 원본은 736 폭으로
                continue
            with open(dest, "wb") as f:
                f.write(data)
            return dest
        except (urllib.error.URLError, TimeoutError, OSError):
            continue
    return None


HERE = os.path.dirname(os.path.abspath(__file__))
SWIFT = "/usr/bin/swift"
VIEW_CAP = 1500 * 1024        # 이보다 큰 그림은 AI 가 보기 좋게 줄인 것을 따로 둔다
VIDEO_CAP = 40 * 1024 * 1024  # 영상 핀은 이만큼까지만 받아 장면을 뽑고 바로 지운다


def _swift(script, args, timeout=90):
    path = os.path.join(HERE, script)
    if not (os.path.isfile(path) and os.path.exists(SWIFT)):
        return {}
    try:
        import subprocess
        out = subprocess.run([SWIFT, path] + [str(x) for x in args], capture_output=True, text=True, timeout=timeout).stdout
        return json.loads(out.strip().splitlines()[-1]) if out.strip() else {}
    except Exception:
        return {}


def _shots(info, folder):
    """움직이는 그림은 고르게 몇 장, 큰 그림은 보기용 한 장, 영상 핀은 받아서 장면 몇 장을 뽑고 영상은 지운다."""
    f = info.get("file")
    base = os.path.join(folder, info["id"])
    if info.get("video") and ".mp4" in info["video"] and host_of(info["video"]).endswith("pinimg.com"):
        tmp = base + "-영상.mp4"
        try:
            req = urllib.request.Request(info["video"], headers={"User-Agent": UA})
            with urllib.request.urlopen(req, timeout=40) as r:
                data = r.read(VIDEO_CAP + 1)
            if len(data) <= VIDEO_CAP:
                with open(tmp, "wb") as fh:
                    fh.write(data)
                got = _swift("videoshot.swift", [tmp, base + "-장면", 6], timeout=180)
                shots = [x for x in got.get("shots") or [] if os.path.isfile(x)]
                if shots:
                    info["frames"], info["seconds"] = shots, got.get("seconds")
        except (urllib.error.URLError, TimeoutError, OSError):
            pass
        finally:
            if os.path.exists(tmp):
                os.remove(tmp)   # 영상은 장면을 뽑은 뒤 바로 지운다
        if info.get("frames"):
            return
    if not f or not os.path.isfile(f):
        return
    big_ = os.path.getsize(f) > VIEW_CAP
    if f.lower().endswith((".gif", ".webp", ".png")) or big_:
        got = _swift("gifshot.swift", [f, base + "-장면", 6, 1024])
        shots = [x for x in got.get("shots") or [] if os.path.isfile(x)]
        if int(got.get("frames") or 0) > 1 and shots:
            info["frames"], info["seconds"], info["animated"] = shots, got.get("seconds"), int(got["frames"])
            return
        for x in shots[1:]:
            os.remove(x)
        if shots and big_:
            view = base + "-보기.jpg"
            os.replace(shots[0], view)
            info["view"] = view
        elif shots:
            os.remove(shots[0])


def save(info, folder, max_images=12):
    """그림을 받아 두고 info 의 각 자리에 "file" 을 적는다. 핀.json·핀.md 도 남긴다."""
    os.makedirs(folder, exist_ok=True)
    jobs = []
    if info["kind"] == "pin":
        if info.get("image"):
            jobs.append((info, "image", "file", info["image"], "%s%s" % (info["id"], _ext(info["image"]))))
        info["more_files"] = [None] * len(info.get("more_images") or [])
        for n, u in enumerate((info.get("more_images") or [])[:max_images - 1], 2):
            jobs.append((info, None, n - 2, u, "%s-%d%s" % (info["id"], n, _ext(u))))
    else:
        for n, p in enumerate(info.get("pins") or [], 1):
            if n > max_images:
                break
            if p.get("image"):
                jobs.append((p, "image", "file", p["image"], "%02d-%s%s" % (n, _sig(p["image"])[:8], _ext(p["image"]))))

    def one(j):
        holder, _, slot, u, name = j
        got = fetch_image(u, os.path.abspath(os.path.join(folder, name)))
        if slot == "file":
            holder["file"] = got
        else:
            holder["more_files"][slot] = got
    with ThreadPoolExecutor(max_workers=4) as ex:
        list(ex.map(one, jobs))
    info["more_files"] = [f for f in info.get("more_files") or [] if f]
    if info["kind"] == "pin":
        _shots(info, os.path.abspath(folder))
    info["folder"] = os.path.abspath(folder)
    info["read_at"] = time.strftime("%Y-%m-%d %H:%M")
    with open(os.path.join(folder, "핀.json"), "w", encoding="utf-8") as f:
        json.dump(info, f, ensure_ascii=False, indent=1)
    with open(os.path.join(folder, "핀.md"), "w", encoding="utf-8") as f:
        f.write(text(info) + "\n")
    return info


# ------------------------------------------------------------ 사람과 AI 가 읽을 글
def text(info):
    L = []
    if info["kind"] == "pin":
        L.append("핀터레스트 핀: %s" % (info.get("title") or "(제목 없음)"))
        L.append("주소: %s" % info["url"])
        if info.get("description"):
            L.append("설명: %s" % info["description"])
        if info.get("alt"):
            L.append("그림 설명: %s" % info["alt"])
        if info.get("tags"):
            L.append("핀터레스트가 붙인 낱말: %s" % ", ".join(info["tags"]))
        if info.get("topics"):
            L.append("분류: %s" % " > ".join(info["topics"]))
        who = " / ".join(x for x in (info.get("made_by"), info.get("pinner")) if x)
        if who:
            L.append("만든 곳 / 저장한 사람: %s" % who)
        if info.get("board", {}).get("name"):
            L.append("보드: %s %s" % (info["board"]["name"], info["board"].get("url") or ""))
        if info.get("source"):
            L.append("원래 출처: %s" % info["source"])
        bits = []
        if info.get("color"):
            bits.append("대표 색 %s" % info["color"])
        if info.get("size") and all(info["size"]):
            bits.append("원본 %dx%d" % tuple(info["size"]))
        if info.get("saves"):
            bits.append("저장 %s회" % info["saves"])
        if info.get("video"):
            bits.append("영상 핀(그림은 표지)")
        if info.get("more_images"):
            bits.append("그림 %d장짜리" % (1 + len(info["more_images"])))
        if bits:
            L.append("정보: %s" % ", ".join(bits))
        if info.get("frames"):
            what = "움직이는 그림(%s초, %d장면)" % (info.get("seconds"), info["animated"]) if info.get("animated") else "영상(%s초)" % info.get("seconds")
            L.append("받아 둔 그림: %s 에서 고르게 뽑은 장면 %d장, 차례대로: %s" % (what, len(info["frames"]), ", ".join(info["frames"])))
            if info.get("file"):
                L.append("원본: %s" % info["file"])
        else:
            files = [f for f in [info.get("view") or info.get("file")] + list(info.get("more_files") or []) if f]
            if files:
                L.append("받아 둔 그림: %s" % ", ".join(files))
                if info.get("view"):
                    L.append("원본(큰 파일): %s" % info["file"])
            elif info.get("image"):
                L.append("그림 주소: %s" % info["image"])
        if info.get("video") and not info.get("frames"):
            L.append("영상 주소: %s (장면을 뽑지 못해 표지 그림만 받음)" % info["video"])
    else:
        name = {"board": "보드", "section": "보드 섹션", "profile": "사람", "page": "페이지"}[info["kind"]]
        L.append("핀터레스트 %s: %s" % (name, info.get("title") or info.get("id") or ""))
        L.append("주소: %s" % info["url"])
        if info.get("owner"):
            L.append("만든 사람: %s" % info["owner"])
        if info.get("description"):
            L.append("설명: %s" % info["description"])
        if info.get("count"):
            L.append("핀 %s개 (여기에는 최근 것 %d개)" % (info["count"], len(info.get("pins") or [])))
        for n, p in enumerate(info.get("pins") or [], 1):
            line = "%d. %s" % (n, p.get("title") or p.get("description") or "(제목 없음)")
            if p.get("file"):
                line += " - 그림: %s" % p["file"]
            elif p.get("image"):
                line += " - 그림 주소: %s" % p["image"]
            if p.get("url"):
                line += " (%s)" % p["url"]
            L.append(line)
        if not info.get("pins"):
            L.append("(이 페이지의 핀들은 로그인해야 보여서 읽지 못했어요. 핀 하나나 보드 주소를 보내 주면 읽을 수 있어요.)")
    return "\n".join(L)


def main(argv):
    import argparse
    ap = argparse.ArgumentParser(description="핀터레스트 주소 읽기 (로그인 없이)")
    ap.add_argument("url")
    ap.add_argument("--save", help="그림을 받아 둘 폴더")
    ap.add_argument("--max", type=int, default=12, help="받을 그림 수 (보드, 기본 12)")
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args(argv)
    try:
        info = read(a.url, cap=max(a.max, 1))
        if a.save:
            info = save(info, os.path.expanduser(a.save), a.max)
    except PinError as e:
        print("못 읽음: %s" % e, file=sys.stderr)
        return 2
    print(json.dumps(info, ensure_ascii=False, indent=1) if a.json else text(info))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
