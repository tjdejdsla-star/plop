"""공개 이미지 검색 결과의 미리보기를 기존 대화 첨부로 전달한다."""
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
_THUMB = re.compile(r"https://search[0-9]+\.kakaocdn\.net/argon/[a-zA-Z0-9_]+/[a-zA-Z0-9_-]+")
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


def search(subject, limit, folder):
    """검색 화면과 그 화면이 가리킨 고정 CDN의 작은 그림만 읽는다."""
    page_url = "https://search.daum.net/search?" + urlencode({"w": "img", "q": subject})
    files, sources, seen = [], [], set()
    deadline = time.monotonic() + 10
    directory = Path(folder)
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
            if len(data) < 128:
                continue
            if data.startswith(b"\xff\xd8\xff") and data.endswith(b"\xff\xd9"):
                ext = ".jpg"
            elif data.startswith(b"\x89PNG\r\n\x1a\n") and data[-8:-4] == b"IEND":
                ext = ".png"
            elif data.startswith(b"RIFF") and data[8:12] == b"WEBP" and int.from_bytes(data[4:8], "little") == len(data) - 8:
                ext = ".webp"
            else:
                continue
            directory.mkdir(parents=True, exist_ok=True)
            dest = directory / (hashlib.sha256(data).hexdigest() + ext)
            if any(it["path"] == str(dest) for it in files):
                continue
            if dest.is_symlink():
                continue
            if not dest.exists() or dest.stat().st_size != len(data):
                with tempfile.TemporaryDirectory(dir=directory) as staging:
                    pending = Path(staging) / "image"
                    pending.write_bytes(data)
                    pending.replace(dest)
            files.append({"kind": "image", "path": str(dest), "name": "%s-%d%s" % (subject, len(files) + 1, ext)})
            sources.append(source)
    if not files:
        return "지금은 사진을 불러오지 못했어요. [이미지 검색 결과](%s)" % page_url, []
    links = " · ".join("[출처 %d](%s)" % (i, url) for i, url in enumerate(sources, 1))
    return "%s 사진 %d장이에요. %s" % (subject, len(files), links), files
