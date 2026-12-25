"""공개 이미지 검색 결과의 미리보기를 기존 대화 첨부로 전달한다."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import suppress
import hashlib
import html
import json
from pathlib import Path
import re
import tempfile
import time
from http.client import HTTPException
from urllib.parse import urlencode
from urllib.request import build_opener, HTTPRedirectHandler, Request


class _NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


_OPEN = build_opener(_NoRedirect)
_UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36"
_THUMB = re.compile(r"https://search[0-9]+\.(?:daum|kakao)cdn\.net/argon/[a-zA-Z0-9_]+/[a-zA-Z0-9_-]+")
SHOWN = 6   # 답 하나에 붙이는 그림 (mediaout.MAX_MEDIA)
_VALUE = r'("(?:[^"\\]|\\.)*")'


def _read(url, limit, timeout):
    with _OPEN.open(Request(url, headers={"User-Agent": _UA}), timeout=timeout) as r:
        data = r.read(limit + 1)
    return data if len(data) <= limit else b""


def _results(page):
    for card in re.split(r'\bndid64\s*:', page)[1:]:
        head = card.partition("thumbnail:")[0]
        values = {}
        for field in ("url", "docurl"):
            match = re.search(r"\b" + field + r"\s*:\s*" + _VALUE, head)
            if match:
                with suppress(ValueError):
                    values[field] = html.unescape(json.loads(match[1]))
        thumb, source = values.get("url", ""), values.get("docurl", "")
        # 대화창의 링크는 https만 열린다. 블로그 이전 주소도 같은 글로 연결한다.
        if source.startswith("http://blog.naver.com/"):
            source = "https:" + source[5:]
        if _THUMB.fullmatch(thumb) and len(source) <= 600 and re.fullmatch(r"https://[\w.-]+/[^\s<>()\"'\[\]\\]*", source):
            yield thumb, source


def keep(data, folder):
    """받은 그림 하나를 내용으로 이름 지어 둔다 → {"path"}. 끝까지 온 그림이 아니면 None."""
    if len(data) < 128:
        return None
    if data.startswith(b"\xff\xd8\xff") and data.endswith(b"\xff\xd9"):
        ext = ".jpg"
    elif data.startswith(b"\x89PNG\r\n\x1a\n") and data[-8:-4] == b"IEND":
        ext = ".png"
    elif data.startswith(b"RIFF") and data[8:12] == b"WEBP" and int.from_bytes(data[4:8], "little") == len(data) - 8:
        ext = ".webp"
    else:
        return None
    directory = Path(folder)
    directory.mkdir(parents=True, exist_ok=True)
    dest = directory / (hashlib.sha256(data).hexdigest() + ext)
    if dest.is_symlink():
        return None
    if not dest.exists() or dest.stat().st_size != len(data):
        with tempfile.TemporaryDirectory(dir=directory) as staging:
            pending = Path(staging) / "image"
            pending.write_bytes(data)
            pending.replace(dest)
    return {"path": str(dest)}


def _size(data):
    """JPEG 의 (너비, 높이). 모르면 None."""
    at = 2
    while data[:2] == b"\xff\xd8" and at + 9 < len(data) and data[at] == 0xFF:
        mark = data[at + 1]
        if 0xC0 <= mark <= 0xCF and mark not in (0xC4, 0xC8, 0xCC):
            return int.from_bytes(data[at + 7:at + 9], "big"), int.from_bytes(data[at + 5:at + 7], "big")
        at += 2 + int.from_bytes(data[at + 2:at + 4], "big")
    return None


def candidates(subject, limit, folder):
    """카드에 크게 붙일 사진 후보 → [{"path", "src", "size": (너비, 높이)}]. 찾은 차례대로."""
    rows = list(dict(_results(_read(page_of(subject), 2_000_000, 5).decode("utf-8", "replace"))).items())[:limit]

    def get(row):
        with suppress(OSError, HTTPException):
            data = _read(re.sub(r"/argon/[^/]+/", "/argon/656x0_80_wr/", row[0]), 3_000_000, 4)
            pic, size = keep(data, folder), _size(data)
            return pic and size and min(size) >= 240 and dict(pic, src=row[1], size=size)
    with ThreadPoolExecutor(max_workers=max(1, len(rows))) as pool:
        return [c for c in pool.map(get, rows) if c]


def page_of(subject):
    return "https://search.daum.net/search?" + urlencode({"w": "img", "q": subject})


def pictures(subject, limit, folder):
    """검색 화면과 그 화면이 가리킨 고정 CDN의 작은 그림만 읽는다 → (그림들, 그림마다의 출처)."""
    page_url = page_of(subject)
    files, sources, seen = [], [], set()
    deadline = time.monotonic() + 10
    with suppress(OSError, HTTPException):
        page = _read(page_url, 2_000_000, 5).decode("utf-8", "replace")
        for index, (thumb, source) in enumerate(_results(page)):
            left = deadline - time.monotonic()
            if left <= 0 or len(files) >= limit or index >= limit + 4:
                break
            if thumb in seen:
                continue
            seen.add(thumb)
            try:
                data = _read(thumb, 2_000_000, min(3, left))
            except (OSError, HTTPException):
                continue
            pic = keep(data, folder)
            if not pic:
                continue
            dest = Path(pic["path"])
            if any(it["path"] == str(dest) for it in files):
                continue
            files.append({"kind": "image", "path": str(dest), "name": "%s-%d%s" % (subject, len(files) + 1, dest.suffix)})
            sources.append(source)
    return files, sources


def search(subject, limit, folder):
    """대상 하나의 사진 → (답에 붙일 글, 그림들)."""
    files, sources = pictures(subject, limit, folder)
    if not files:
        return "지금은 사진을 불러오지 못했어요. [이미지 검색 결과](%s)" % page_of(subject), []
    links = " · ".join("[출처 %d](%s)" % (i, url) for i, url in enumerate(sources, 1))
    return "%s 사진 %d장이에요. %s" % (subject, len(files), links), files


def gather(subjects, limit, folder):
    """여러 대상의 사진을 한꺼번에. 그림마다 대상 이름을 붙이고, 찾지 못한 대상은 따로 알린다 → (답에 붙일 글, 그림들)."""
    if len(subjects) == 1:
        return search(subjects[0], limit, folder)
    with ThreadPoolExecutor(max_workers=len(subjects)) as pool:
        found = list(pool.map(lambda s: pictures(s, max(1, min(limit, SHOWN // len(subjects))), folder), subjects))
    files, links, missing, seen = [], [], [], set()
    for subject, (pics, sources) in zip(subjects, found):
        fresh = [(f, url) for f, url in zip(pics, sources) if f["path"] not in seen]
        seen.update(f["path"] for f, _ in fresh)
        files += [dict(f, caption=subject) for f, _ in fresh]
        links += ["[%s](%s)" % (subject, fresh[0][1])] if fresh else []
        missing += [] if fresh else ["[%s](%s)" % (subject, page_of(subject))]
    say = ["사진 출처: " + " · ".join(links)] if links else []
    say += ["사진을 찾지 못한 것은 검색 결과로 이어 뒀어요: " + " · ".join(missing)] if missing else []
    return "\n\n".join(say), files
