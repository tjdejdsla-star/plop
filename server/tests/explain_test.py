#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-86 시험: 결과 옆의 설명 그림(결과이름-설명.svg/.png)을 찾는다. 작업실 밖·비밀 경로·설명 그림 자체는 찾지 않는다.
python3 tests/explain_test.py"""
import os, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop86-"))
WORK = tmp + "/Work"
os.makedirs(WORK + "/_AI작업실/drafts")
os.makedirs(tmp + "/data")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=WORK, PLOP_RAM_GATE="0", PYTHONDONTWRITEBYTECODE="1")
open(tmp + "/data/config.json", "w").write("{}")
sys.path.insert(0, os.path.dirname(HERE))
import server  # noqa: E402

D = WORK + "/_AI작업실/drafts/"
open(D + "플롭-1-보고.md", "w").write("# 보고\n")
open(D + "플롭-1-보고-설명.svg", "w").write('<svg xmlns="http://www.w3.org/2000/svg" width="800" height="450"/>')
open(D + "플롭-2-표.html", "w").write("<p>표</p>")
open(D + "플롭-2-표-설명.png", "wb").write(b"\x89PNG\r\n")
open(D + "플롭-3-없음.md", "w").write("# 그림 없음\n")
open(WORK + "/밖-설명.svg", "w").write("<svg/>")
open(WORK + "/밖.md", "w").write("x")

bad = 0
def check(name, ok):
    global bad
    print(("통과 " if ok else "실패 ") + name)
    bad += 0 if ok else 1

H = server.H
f = H._explain_file("_AI작업실/drafts/플롭-1-보고.md")
check("md 결과 옆의 svg 를 찾는다", bool(f) and f[0].endswith("플롭-1-보고-설명.svg") and f[2] == "image/svg+xml")
f = H._explain_file("_AI작업실/drafts/플롭-2-표.html")
check("html 결과 옆의 png 를 찾는다", bool(f) and f[0].endswith("-설명.png"))
check("그림이 없으면 None", H._explain_file("_AI작업실/drafts/플롭-3-없음.md") is None)
check("결과가 설명 그림 자체면 None", H._explain_file("_AI작업실/drafts/플롭-1-보고-설명.svg") is None)
check("작업실 밖은 None", H._explain_file("밖.md") is None)
check("빈 경로는 None", H._explain_file("") is None and H._explain_file(None) is None)
check("../ 로 나가도 None", H._explain_file("_AI작업실/../밖.md") is None)

# plopfix-468: 0바이트·깨진 그림 거르기 & SVG→PNG 변환 & show_for 표시 조건
open(D + "플롭-4-빈그림.md", "w").write("# 빈 그림\n")
open(D + "플롭-4-빈그림-설명.svg", "w").write("")
check("0바이트 설명 svg 는 None", H._explain_file("_AI작업실/drafts/플롭-4-빈그림.md") is None)

open(D + "플롭-5-깨진그림.md", "w").write("# 깨진 그림\n")
open(D + "플롭-5-깨진그림-설명.svg", "w").write("<svg><rect")
check("XML 깨진 설명 svg 는 None", H._explain_file("_AI작업실/drafts/플롭-5-깨진그림.md") is None)

open(D + "플롭-6-가짜png.md", "w").write("# 가짜 png\n")
open(D + "플롭-6-가짜png-설명.png", "w").write("not a png")
check("헤더 틀린 설명 png 는 None", H._explain_file("_AI작업실/drafts/플롭-6-가짜png.md") is None)

open(D + "플롭-7-빈jpg.jpg", "wb").write(b"")
open(D + "플롭-7-깨진jpg.jpg", "w").write("hello")
check("빈·깨진 jpg 는 _result_file 에서 None", H._result_file("_AI작업실/drafts/플롭-7-빈jpg.jpg") is None and H._result_file("_AI작업실/drafts/플롭-7-깨진jpg.jpg") is None)

# 깨진 svg 옆에 정상 png 가 있으면 정상 png 를 고른다
open(D + "플롭-8-대체.md", "w").write("# 대체\n")
open(D + "플롭-8-대체-설명.svg", "w").write("broken")
open(D + "플롭-8-대체-설명.png", "wb").write(b"\x89PNG\r\n\x1a\n")
f8 = H._explain_file("_AI작업실/drafts/플롭-8-대체.md")
check("깨진 svg 를 건너뛰고 정상 png 를 찾는다", bool(f8) and f8[0].endswith("-설명.png"))

# 정상 SVG 는 앱에서도 바로 보이게 PNG 로 변환(?raw=1 은 원본 SVG)
real_svg = D + "플롭-9-정상-설명.svg"
open(real_svg, "w", encoding="utf-8").write(
    '<svg xmlns="http://www.w3.org/2000/svg" width="800" height="480" viewBox="0 0 800 480">'
    '<rect width="800" height="480" fill="#ffffff"/><rect x="40" y="40" width="720" height="400" rx="16" fill="#dbeafe"/>'
    '<text x="400" y="250" text-anchor="middle" font-size="28" fill="#1e3a8a">설명 그림 시험</text></svg>'
)
body_png, ctype_png = H._image_body(real_svg, "image/svg+xml", raw=False)
body_raw, ctype_raw = H._image_body(real_svg, "image/svg+xml", raw=True)
check("정상 svg 는 image/png 로 변환된다", ctype_png == "image/png" and body_png.startswith(b"\x89PNG"))
check("raw=True 는 원본 svg 를 돌려준다", ctype_raw == "image/svg+xml" and b"<svg" in body_raw)

# readable.show_for 에서 실제 그림이 없는 항목은 그림 표시가 생기지 않고, 정상 그림은 생긴다
import readable as R
show_bad, _ = R.show_for(
    {"id": 4, "title": "빈 그림 일", "path": "_AI작업실/drafts/플롭-4-빈그림.md", "explain": "/done/4/explain",
     "file": {"url": "/jobs/4/file", "kind": "text"}},
    {"show_files": [{"path": "_AI작업실/drafts/플롭-7-깨진jpg.jpg", "caption": "깨진 사진"}]},
    H,
)
check("실제 그림이 없는 항목은 show 에 image 가 생기지 않는다", not any(x.get("kind") == "image" for x in show_bad))

open(D + "플롭-9-정상.md", "w").write("# 정상\n")
show_ok, _ = R.show_for(
    {"id": 9, "title": "정상 그림 일", "path": "_AI작업실/drafts/플롭-9-정상.md", "explain": "/done/9/explain",
     "file": {"url": "/jobs/9/file", "kind": "text"}},
    {},
    H,
)
check("정상 설명 그림이 있으면 show 에 image(한눈에 보기) 가 생긴다",
      any(x.get("kind") == "image" and x.get("caption") == "한눈에 보기" for x in show_ok))

print("모두 통과" if not bad else "실패 %d개" % bad)
sys.exit(1 if bad else 0)
