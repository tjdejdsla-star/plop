"""화면 한 장(web/index.html)을 조각에서 짓는다. 고칠 것은 web/page.html 과 web/ 의 조각이고, index.html 은 지어진 것이라 고치지 않는다.

page.html 의 `/* piece 이름 */` 줄 자리에 그 조각(web/이름)을 넣는다. desktop.js·desktop.css 는 web/desktop/ 의 여러 조각을 이은 것.
서버는 켤 때와 화면을 줄 때 조각이 달라졌으면 다시 짓는다. 손으로는 `python3 page.py [web 폴더]`.
"""
from contextlib import suppress
import os
import re
import sys

import safefile

WEB = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web")
JOINED = {
    "desktop.js": ["core", "navigation", "live", "water", "home", "conversation", "inspector", "beside", "changes", "screen", "terminal", "slide", "tools", "auto", "memo", "memoview", "spot", "settings", "connect", "commands", "pro", "actions", "start"],
    "desktop.css": ["drop", "layout", "conversation", "inspector", "beside", "terminal", "tools", "studio", "memo"],
    "desktop-outside.css": ["outside"],
}
PIECE = re.compile(r"^(/\*|//) piece ([\w.-]+)( \*/)?$", re.M)
_built = {}   # 폴더 → 마지막에 지을 때 조각들의 (이름, 바뀐 시각, 크기)


def files(name, web=WEB):
    ext = os.path.splitext(name)[1]
    return [os.path.join(web, "desktop", n + ext) for n in JOINED[name]] if name in JOINED else [os.path.join(web, name)]


def _read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def text(web=WEB):
    def piece(m):
        head, name, tail = m.group(1), m.group(2), m.group(3) or ""
        return "%s start %s%s\n%s%s end %s%s" % (head, name, tail, "".join(map(_read, files(name, web))), head, name, tail)
    return PIECE.sub(piece, _read(os.path.join(web, "page.html")))


def build(web=WEB):
    """조각이 달라졌으면 다시 짓고, index.html 의 자리를 준다. page.html 이 없으면 있는 그대로.
    지은 것이 전과 같으면 파일을 그대로 둔다(바뀐 시각이 열린 화면에 '새 판'으로 알려지므로). 손으로 고치지 못하게 읽기 전용으로 둔다."""
    out = os.path.join(web, "index.html")
    if not os.path.exists(os.path.join(web, "page.html")):
        return out
    with suppress(OSError, ValueError):   # 조각이 빠졌거나 쓸 수 없는 자리면 전에 지은 화면 그대로
        seen = sorted((e.path, e.stat().st_mtime_ns, e.stat().st_size) for d in (web, os.path.join(web, "desktop")) if os.path.isdir(d)
                      for e in os.scandir(d) if e.name.endswith((".js", ".css")) or e.name == "page.html")
        if _built.get(web) != seen or not os.path.exists(out):
            new = text(web)
            if not os.path.exists(out) or _read(out) != new:
                safefile.write_text(out, new, mode=0o444)
            _built[web] = seen
    return out


if __name__ == "__main__":
    print(build(*sys.argv[1:2]))
