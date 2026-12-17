#!/usr/bin/env python3
"""웹 앱 틀: 파일 하나(index.html)로 도는 앱.  python3 gen_web.py <폴더> "보이는 이름"   (이미 있는 파일은 그대로 둔다)"""
import html
import json
import os
import sys

PAGE = """<!doctype html>
<html lang="ko">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="light dark">
<title>%(name)s</title>
<link rel="apple-touch-icon" href="icon-180.png">
<link rel="icon" href="icon-192.png">
</head>
<body>
<main><h1>%(name)s</h1></main>
<script>
if (location.protocol.startsWith('http')) document.head.append(Object.assign(document.createElement('link'), { rel: 'manifest', href: 'manifest.webmanifest' }));
// 화면 찍기용: 주소 끝 #demo&screen=이름 이면 예시 자료로 그 화면을 연다 (newapp.sh shot --screens "이름,이름")
const asked = new URLSearchParams(location.hash.slice(1)), demo = asked.has('demo'), screen0 = asked.get('screen') || '';
// 저장: plop 결과 창처럼 저장이 막힌 곳에서도 앱이 멈추지 않게 한다
const mine = location.pathname.replace(/[^/]*$/, '');   // 같은 주소에 올린 다른 앱의 저장과 섞이지 않게
const keep = {
  get(k, d) { try { return JSON.parse(localStorage.getItem(mine + k)) ?? d; } catch { return d; } },
  set(k, v) { try { localStorage.setItem(mine + k, JSON.stringify(v)); return true; } catch { return false; } },
};
</script>
</body>
</html>
"""


def main():
    root, name = os.path.abspath(sys.argv[1]), sys.argv[2]
    files = {
        "index.html": PAGE % {"name": html.escape(name)},
        "manifest.webmanifest": json.dumps({"name": name, "short_name": name, "lang": "ko", "start_url": ".", "display": "standalone",
                                            "icons": [{"src": "icon-%d.png" % n, "sizes": "%dx%d" % (n, n), "type": "image/png"} for n in (192, 512)]},
                                           ensure_ascii=False, indent=1),
        ".gitignore": "build/\n.DS_Store\n",
        ".newapp.json": json.dumps({"target": "", "name": name, "bundle": "", "team": "", "caps": [], "platform": "web"}, ensure_ascii=False, indent=1),
    }
    for f, text in files.items():
        p = os.path.join(root, f)
        if not os.path.exists(p):
            with open(p, "w", encoding="utf-8") as h:
                h.write(text)


if __name__ == "__main__":
    main()
