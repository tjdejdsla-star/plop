# -*- coding: utf-8 -*-
"""검색 도구가 준 거쳐 가는 주소를 진짜 주소로 바꾼다. Gemini 의 검색 결과는 며칠 뒤면 열리지 않는 긴 주소로 온다."""
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPException
import re
from urllib.error import HTTPError
from urllib.request import Request, build_opener

from webphotos import _NoRedirect

_VIA = re.compile(r"https://vertexaisearch\.cloud\.google\.com/grounding-api-redirect/[\w=-]+")
_REAL = re.compile(r"https?://[^\s<>()\"'\[\]\\]+")
_OPEN = build_opener(_NoRedirect)
WAIT, MOST = 3, 12


def _ask(url):
    """이 주소가 가리키는 곳. 따라가지는 않고 어디로 보내는지만 본다."""
    try:
        with _OPEN.open(Request(url, method="HEAD"), timeout=WAIT):
            return ""
    except HTTPError as e:
        to = e.headers.get("Location") or ""
        return to if len(to) <= 600 and _REAL.fullmatch(to) else ""
    except (OSError, HTTPException, ValueError):
        return ""


def fix(text, ask=_ask):
    urls = list(dict.fromkeys(_VIA.findall(text or "")))[:MOST]
    if not urls:
        return text
    with ThreadPoolExecutor(max_workers=len(urls)) as pool:
        real = dict(zip(urls, pool.map(ask, urls)))
    return _VIA.sub(lambda m: real.get(m[0]) or m[0], text)
