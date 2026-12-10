# -*- coding: utf-8 -*-
"""인스타그램 게시물 주소 읽기: 로그인 없이, 인스타그램이 남의 사이트에 붙이라고 내놓은 공개 '퍼가기(embed)' 페이지만 읽는다.

    python3 instagram.py <주소> [--save 폴더] [--max 10] [--json]

- 게시물(/p/<코드>/), 릴스(/reel/<코드>/, /reels/<코드>/), /tv/<코드>/ 와 계정 이름이 앞에 붙은 주소(/<계정>/p/<코드>/).
- 글(캡션), 올린 계정, 사진 여러 장(넘겨 보는 게시물이면 모두), 영상이면 표지 그림을 가져온다.
- --save 폴더: 그림을 받아 두고 인스타.json·인스타.md 를 함께 남긴다(AI 가 그림 파일을 직접 열어 보게).

로그인·내부 API 는 쓰지 않는다. 비공개 계정·지운 게시물·로그인해야 보이는 것은 못 읽었다고 한다.
그림은 인스타그램 그림 서버(*.cdninstagram.com, *.fbcdn.net)에서만 받는다.
2026-12-01 plop 점검: "인스타 링크를 못 받는다"(Gemini 가 주소를 열면 로그인 벽에 막힘)를 고치려고 만듦.
"""
from __future__ import annotations
import html as _html, json, os, re, sys, time, urllib.error, urllib.request

UA = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) "
      "Version/17.0 Safari/605.1.15")
PAGE_CAP = 6 * 1024 * 1024
IMG_CAP = 12 * 1024 * 1024
SHARE_RE = re.compile(r"https?://(?:www\.|m\.)?instagram\.com/share/(?:(?:p|reel|reels|tv)/)?([A-Za-z0-9_-]{5,40})[^\s<>\"'`]*", re.I)   # 12-03 앱 '공유' 단추가 주는 짧은 주소
PHONE_UA = ("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) "
            "Version/18.0 Mobile/15E148 Safari/604.1")
_resolved = {}
URL_RE = re.compile(r"https?://(?:www\.|m\.)?(?:instagram\.com|instagr\.am)/(?:[A-Za-z0-9._]{1,30}/)?(?:p|reel|reels|tv)/([A-Za-z0-9_-]{5,40})[^\s<>\"'`]*", re.I)


class InstaError(Exception):
    pass


def find_urls(text):
    out = []
    for m in list(URL_RE.finditer(str(text or ""))) + list(SHARE_RE.finditer(str(text or ""))):
        u = m.group(0).rstrip(".,;:!?)]}>")
        if u not in out:
            out.append(u)
    return out


def is_instagram(url):
    u = str(url or "").strip()
    return bool(URL_RE.match(u) or SHARE_RE.match(u))


def resolve(url, timeout=15):
    """공유 주소(instagram.com/share/…)를 따라가 게시물 주소로. 게시물 주소는 그대로.
    계정 주소로 가는 공유면 그렇다고 알린다(게시물이 아니라 읽을 글이 없음)."""
    u = str(url or "").strip()
    if not SHARE_RE.match(u):
        return u
    if u in _resolved:
        return _resolved[u]
    req = urllib.request.Request(u, headers={"User-Agent": PHONE_UA, "Accept": "text/html,*/*;q=0.8"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            final = r.geturl()
    except urllib.error.HTTPError as e:
        raise InstaError("공유 주소가 열리지 않아요 (%d)" % e.code)
    except (urllib.error.URLError, TimeoutError, OSError) as e:
        raise InstaError("공유 주소를 따라가지 못했어요 (%s)" % (getattr(e, "reason", None) or type(e).__name__))
    if URL_RE.match(final):
        _resolved[u] = final
        return final
    m = re.match(r"https?://(?:www\.)?instagram\.com/([A-Za-z0-9._]{1,30})/?(?:\?|$)", final)
    if m and m.group(1) not in ("accounts", "share", "explore"):
        raise InstaError("게시물이 아니라 @%s 계정 주소예요" % m.group(1))
    raise InstaError("공유 주소가 게시물로 이어지지 않아요")


def code_of(url):
    url = resolve(url)
    m = URL_RE.match(str(url or "").strip())
    if not m:
        raise InstaError("인스타그램 게시물 주소가 아니에요")
    return m.group(1)


def _img_host_ok(u):
    h = re.sub(r"^https?://", "", u).split("/")[0].lower()
    return u.startswith("https://") and (h.endswith(".cdninstagram.com") or h.endswith(".fbcdn.net"))


def _get(url, timeout=20, cap=PAGE_CAP):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "text/html,*/*;q=0.8", "Accept-Language": "ko-KR,ko;q=0.9,en;q=0.8"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            if "instagram.com" not in r.geturl():
                raise InstaError("인스타그램 밖으로 넘어갔어요")
            data = r.read(cap + 1)
            if len(data) > cap:
                raise InstaError("페이지가 너무 커요")
            return data.decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        raise InstaError({404: "없는 게시물이거나 비공개예요 (404)", 429: "인스타그램이 잠시 막았어요, 조금 뒤에 다시 (429)"}.get(e.code, "열리지 않아요 (%d)" % e.code))
    except (urllib.error.URLError, TimeoutError, OSError) as e:
        raise InstaError("연결하지 못했어요 (%s)" % (getattr(e, "reason", None) or type(e).__name__))


def _text(s, cap=4000):
    s = re.sub(r"<br\s*/?>", "\n", s or "", flags=re.I)
    s = _html.unescape(re.sub(r"<[^>]+>", " ", s))
    s = "\n".join(" ".join(line.split()) for line in s.splitlines())
    return re.sub(r"\n{3,}", "\n\n", s).strip()[:cap]


def _context(page):
    m = re.search(r'"contextJSON":"((?:[^"\\]|\\.)*)"', page)
    if not m:
        return None
    try:
        return json.loads(json.loads('"%s"' % m.group(1)))
    except ValueError:
        return None


def read(url, timeout=20):
    """→ {code, url, author, caption, images:[주소], video: bool, kind}"""
    code = code_of(url)
    page = _get("https://www.instagram.com/p/%s/embed/captioned/" % code, timeout=timeout)
    info = {"code": code, "url": "https://www.instagram.com/p/%s/" % code, "author": "", "caption": "", "images": [], "video": False, "kind": "post"}
    ctx = _context(page) or {}
    media = ((ctx.get("gql_data") or {}).get("shortcode_media")) or {}
    if media:
        info["author"] = ((media.get("owner") or {}).get("username")) or ""
        info["video"] = bool(media.get("is_video"))
        edges = ((media.get("edge_media_to_caption") or {}).get("edges")) or []
        if edges:
            info["caption"] = _text(((edges[0] or {}).get("node") or {}).get("text") or "")
        kids = ((media.get("edge_sidecar_to_children") or {}).get("edges")) or []
        for k in kids:
            n = (k or {}).get("node") or {}
            if n.get("display_url"):
                info["images"].append(n["display_url"])
        if not info["images"] and media.get("display_url"):
            info["images"].append(media["display_url"])
        if media.get("__typename") == "GraphSidecar":
            info["kind"] = "carousel"
        elif info["video"]:
            info["kind"] = "video"
    if not info["caption"]:   # 자료 덩어리 모양이 바뀌었으면 보이는 글에서
        m = re.search(r'class="Caption"(.*?)</div>', page, re.S)
        if m:
            info["caption"] = re.sub(r"^\s*>?\s*%s\s*" % re.escape(info["author"] or ""), "", _text(m.group(1)))
    if not info["author"]:
        m = re.search(r'class="UsernameText"[^>]*>([^<]{1,40})<', page)
        info["author"] = _html.unescape(m.group(1)).strip() if m else ""
    if not info["images"]:
        m = re.search(r'class="EmbeddedMediaImage"[^>]*src="([^"]+)"', page)
        if m:
            info["images"].append(_html.unescape(m.group(1)))
    info["images"] = [u for u in dict.fromkeys(info["images"]) if _img_host_ok(u)]
    if not info["caption"] and not info["images"]:
        raise InstaError("로그인해야 보이거나 비공개인 게시물이에요")
    return info


def save(info, folder, cap=10, timeout=25):
    os.makedirs(folder, exist_ok=True)
    got = []
    for n, u in enumerate(info["images"][:cap], 1):
        dest = os.path.join(folder, "%02d.jpg" % n)
        try:
            req = urllib.request.Request(u, headers={"User-Agent": UA, "Accept": "image/*"})
            with urllib.request.urlopen(req, timeout=timeout) as r:
                data = r.read(IMG_CAP + 1)
            if len(data) <= IMG_CAP:
                with open(dest, "wb") as f:
                    f.write(data)
                got.append(dest)
        except (urllib.error.URLError, TimeoutError, OSError):
            continue
    out = dict(info, files=got, folder=folder, at=time.time())
    with open(os.path.join(folder, "인스타.json"), "w", encoding="utf-8") as f:
        json.dump(out, f, ensure_ascii=False, indent=1)
    with open(os.path.join(folder, "인스타.md"), "w", encoding="utf-8") as f:
        f.write(text(out) + "\n")
    return out


def text(info):
    kind = {"carousel": "사진 여러 장 게시물", "video": "영상 게시물(표지 그림만 받음)", "post": "게시물"}.get(info.get("kind"), "게시물")
    lines = ["주소: %s" % info.get("url", ""), "올린 계정: @%s" % (info.get("author") or "알 수 없음"), "종류: %s" % kind]
    if info.get("caption"):
        lines.append("글:\n" + info["caption"])
    files = info.get("files") or []
    if files:
        lines.append("받아 둔 그림 %d장:" % len(files))
        lines += ["- " + p for p in files]
    elif info.get("images"):
        lines.append("그림은 받지 못했어요(주소만 있음).")
    return "\n".join(lines)


if __name__ == "__main__":
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    url, folder, cap, as_json = args[0], None, 10, "--json" in args
    if "--save" in args:
        folder = args[args.index("--save") + 1]
    if "--max" in args:
        cap = int(args[args.index("--max") + 1])
    try:
        info = read(url)
        if folder:
            info = save(info, folder, cap)
    except InstaError as e:
        sys.exit("못 읽었어요: %s" % e)
    print(json.dumps(info, ensure_ascii=False, indent=1) if as_json else text(info))
