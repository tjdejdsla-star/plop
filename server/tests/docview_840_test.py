#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-840: 한글 파일 미리 보기(웹킷 도우미 + rhwp), 올리기 단추 이름(갈 곳), 검토 줄 때문에 잘못 뜨던 올리기, 고른 뒤 말풍선."""
import os
import sys
import tempfile
from pathlib import Path

HUB = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HUB))
tmp = tempfile.TemporaryDirectory(prefix="plop-docview-")
root = Path(tmp.name)
os.environ.update(HUB_DATA=str(root / "data"), HUB_CONFIG=str(root / "data/config.json"), HUB_WORK_DIR=str(root))
(root / "data").mkdir()

# 가짜 도우미: plop-hwpview <rhwp 폴더> <문서> <나올 폴더> <최대 쪽> 가 쪽 그림 두 장(r00.svg, r01.svg)과 preview.pdf 를 쓰고 'pages 3' 을 찍는다.
count = root / "count.txt"
fake = root / "plop-hwpview"
fake.write_text("#!/bin/sh\nprintf '<svg xmlns=\"http://www.w3.org/2000/svg\"><text>%%s</text></svg>' 0 > \"$3/r00.svg\"\n"
                "printf '<svg xmlns=\"http://www.w3.org/2000/svg\"/>' > \"$3/r01.svg\"\nprintf '%%%%PDF-1.4 fake' > \"$3/preview.pdf\"\nprintf x >> %s\necho 'pages 3'\n" % count)
fake.chmod(0o755)

import docview, shipgate, roundlog

fails = []


def check(name, ok, got=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  ← %r" % (got,)))
    if not ok:
        fails.append(name)


# 1. rhwp 받기: 이 Mac 의 같은 판을 해시로 맞춰 보고 복사, 다르면 쓰지 않는다
import hashlib
data = root / "data"
here = root / "local"
here.mkdir()
(here / "rhwp.js").write_text("js")
(here / "rhwp_bg.wasm").write_text("wasm")
docview.LOCAL = (str(here),)
docview.RHWP = dict(docview.RHWP, url="http://127.0.0.1:9/none", files={"rhwp.js": hashlib.sha256(b"js").hexdigest(), "rhwp_bg.wasm": hashlib.sha256(b"bad").hexdigest()})
check("해시가 다르면 받지 않는다", docview._ensure_lib(str(data)) is None)
docview.RHWP["files"]["rhwp_bg.wasm"] = hashlib.sha256(b"wasm").hexdigest()
lib = docview._ensure_lib(str(data))
check("같은 판이면 복사해 둔다", lib and (Path(lib) / "rhwp_bg.wasm").read_text() == "wasm", lib)

# 2. 쪽 그림과 한 장
docview._helper = lambda data_dir=None, build=True: str(fake)
src = root / "결과.hwpx"
src.write_bytes(b"PK fake hwpx")
it = docview.tag({"kind": "file", "url": "/jobs/3/file", "name": "결과.hwpx"})
check("hwpx 파일 칸에 preview 주소", it.get("preview") == "/jobs/3/file?preview=1", it)
check("그림 파일에는 붙이지 않는다", "preview" not in docview.tag({"kind": "file", "url": "/x", "name": "a.png"}))
got = docview.pages(str(src), str(data))
check("쪽 그림 두 장", [Path(x).name for x in got] == ["r00.svg", "r01.svg"], got)
docview.pages(str(src), str(data))
check("같은 파일은 다시 그리지 않는다", count.read_text() == "x", count.read_text())
page = docview.preview_html(str(src), str(data), "결과.hwpx").decode()
check("한 장에 쪽 그림이 img 로", page.count("<img") == 2 and "data:image/svg+xml;base64," in page and "<svg" not in page)
check("앞 쪽만 그렸으면 알려 준다", "모두 3쪽" in page, page[-300:])
pdf = docview.preview_pdf(str(src), str(data))
check("앱용 PDF", pdf and open(pdf, "rb").read().startswith(b"%PDF"), pdf)
check("wanted: =html 은 한 장, 그 밖은 PDF, 한글 파일일 때만",
      docview.wanted({"preview": ["html"]}, str(src)) == "html" and docview.wanted({"preview": ["1"]}, str(src)) == "pdf"
      and not docview.wanted({}, str(src)) and not docview.wanted({"preview": ["0"]}, str(src)) and not docview.wanted({"preview": ["1"]}, str(root / "a.png")))
src.write_bytes(b"PK fake hwpx 2")   # 고치면 새로 그린다
docview.pages(str(src), str(data))
check("파일이 바뀌면 다시 그린다", count.read_text() == "xx", count.read_text())
docview._helper = lambda data_dir=None, build=True: None
check("도우미를 만들 수 없으면 preview 를 붙이지 않는다", "preview" not in docview.tag({"kind": "file", "url": "/x", "name": "a.hwpx"}))

# 3. 올리기 단추 이름 = 갈 곳
for text, want in [("763번 아이폰·맥 반영", "아이폰·Mac 에 넣기"), ("로컬노트 아이폰에 설치", "아이폰에 넣기"),
                   ("맥 준비판 설치", "Mac 에 넣기"), ("팀 드라이브에 비교표 저장", "드라이브에 저장"),
                   ("운영 서버에 넣기", "서버에 반영"), ("가지를 GitHub 에 push", "GitHub 에 올리기"),
                   ("사용량 처리 개선", "올리기"), ("맥락 정리", "올리기")]:
    check("갈 곳: %s" % text, shipgate.where(text) == want, shipgate.where(text))
check("말풍선 부탁 말", [shipgate.please(x) for x in ("아이폰에 넣기", "올리기", "서버에 반영")]
      == ["아이폰에 넣어 주세요", "올려 주세요", "서버에 반영해 주세요"])

# 4. 검토 줄의 '설치 전에'는 못 올렸다는 말이 아니다
rep = {"head": "맥 뷰어 확인 설명을 사실에 맞게 고쳤어요. 문서 자체는 그대로 두었어요."}
text = ("요약: 설명을 고쳤어요.\n파일: /tmp/a.hwpx\n"
        "검토 확인: 통과 · 설치 전에 이미 깔려 있었는지 확인하고, 설치 스크립트를 훑은 뒤 설치하기 (흔적 없음)\n")
check("검토 줄만 있으면 올리기 단추 없음", roundlog.unshipped_text(rep, text) is False)
check("본문이 '설치는 아직 안 했어요'면 그대로 올리기", roundlog.unshipped_text(rep, "요약: 준비만 했어요. 설치는 아직 안 했어요.") is True)

print("모두 통과" if not fails else "실패 %d개" % len(fails))
sys.exit(1 if fails else 0)
