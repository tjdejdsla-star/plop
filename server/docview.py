# -*- coding: utf-8 -*-
"""한글 문서(hwp·hwpx) 미리 보기 (플롭-840).

휴대전화와 브라우저는 한글 파일을 바로 열지 못한다. plop 이 Mac 에서 쪽 그림을 그려 한 장으로 보여 준다.
  - 그리는 것: rhwp(@rhwp/core, MIT, 아래 RHWP 판). 처음 미리 볼 때 npm 에서 한 번 받아 해시를 맞춰 보고 DATA/bundle/rhwp 에 둔다
    (이 Mac 에 같은 판이 이미 있으면 복사). plop 과 함께 나눠 주지 않는다.
  - 돌리는 곳: tools/hwpview 도우미(Mac 에 원래 있는 웹킷). 나눠 주는 판은 bin/plop-hwpview 로 미리 만들어 넣고,
    없으면 이 Mac 의 스위프트(xcrun swiftc)로 DATA/bundle/rhwp 에 한 번 만든다. 크롬·node·파이썬 꾸러미는 필요 없다.
  - 쪽 그림(SVG)은 DATA/doc_preview/<열쇠>/ 에 둔다. 같은 파일·같은 수정 시각이면 다시 그리지 않는다.
  - ?preview=1 → 그 쪽들을 웹킷으로 찍은 PDF(앱 보기 창, PDFKit). ?preview=html → 쪽 그림을 차례로 붙인 한 장(웹 보기 창;
    휴대전화 브라우저는 PDF 를 바로 못 보여 준다). 그림은 <img> 의 data: 라 문서 속 글이 스크립트로 돌 수 없다.
한컴 글꼴이 없으면 비슷한 글꼴로 그려지는 '보기용'이다(제출용 PDF 는 한글에서 만든다). 그릴 수 없으면 화면은 내려받기만 보인다.
"""
import base64
import glob
import hashlib
import html
import io
import os
import shutil
import subprocess
import sys
import tarfile
import threading
import urllib.request

import oops

EXTS = (".hwp", ".hwpx")
HUB = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HUB, "tools", "hwpview", "main.swift")
RHWP = {"ver": "0.9.2", "url": "https://registry.npmjs.org/@rhwp/core/-/core-0.9.2.tgz",
        "sha512": "MfhSvPyY/O2aR3Q3Dr65my65EapHRUbkn7kZIvA1UtiQmMyk9sE7AJHvWSW5BtfG35VVmeZKBYFYHTxPvZ8OZA==",
        "files": {"rhwp.js": "ad677db3d85c6c1142e65fd374c2f0d5853c0e4fbf580c608098ac24c4b2b7a0",
                  "rhwp_bg.wasm": "a26dc0eace2b4b4a59844eb334c9efacb31e4be4483e20c73aa0360c7db7ecb5"}}
LOCAL = ("~/.claude/skills/hangeul-gosu/tools/rhwp_www",)   # 같은 판을 이미 받아 둔 자리(있으면 내려받지 않고 복사)
MAX_MB = 40
MAX_PAGES = 40
_lock = threading.Lock()   # 받기·만들기·그리기는 한 번에 하나만


def _data(data_dir=None):
    return data_dir or os.environ.get("HUB_DATA") or os.path.join(HUB, "data")


def _lib(data_dir=None):
    return os.path.join(_data(data_dir), "bundle", "rhwp")


def _sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as fh:
        for b in iter(lambda: fh.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def _have_lib(d):
    return all(os.path.isfile(os.path.join(d, f)) for f in RHWP["files"])


def _ensure_lib(data_dir=None):
    """rhwp 두 파일이 맞는 판으로 있으면 그 폴더, 받지 못하면 None."""
    d = _lib(data_dir)
    if _have_lib(d):
        return d
    os.makedirs(d, exist_ok=True)
    for src in (os.path.expanduser(x) for x in LOCAL):
        if all(os.path.isfile(os.path.join(src, f)) and _sha256(os.path.join(src, f)) == want for f, want in RHWP["files"].items()):
            for f in RHWP["files"]:
                shutil.copyfile(os.path.join(src, f), os.path.join(d, f + ".part"))
            lic = os.path.join(src, "RHWP_LICENSE")
            if os.path.isfile(lic):
                shutil.copyfile(lic, os.path.join(d, "LICENSE"))
            break
    else:
        try:
            with urllib.request.urlopen(RHWP["url"], timeout=120) as r:
                raw = r.read(64 * 1024 * 1024)
        except Exception as e:
            sys.stderr.write("[hub] docview: rhwp 받기 실패 %s\n" % type(e).__name__)
            return None
        if base64.b64encode(hashlib.sha512(raw).digest()).decode() != RHWP["sha512"]:
            sys.stderr.write("[hub] docview: rhwp 받은 파일의 해시가 달라요. 쓰지 않아요.\n")
            return None
        with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
            for f in list(RHWP["files"]) + ["LICENSE"]:
                m = tf.getmember("package/" + f)   # 정해 둔 이름만 꺼낸다(꾸러미 속 경로를 믿지 않음)
                with open(os.path.join(d, (f + ".part") if f in RHWP["files"] else f), "wb") as fh:
                    fh.write(tf.extractfile(m).read())
    for f, want in RHWP["files"].items():
        part = os.path.join(d, f + ".part")
        if not os.path.isfile(part) or _sha256(part) != want:
            return None
        os.replace(part, os.path.join(d, f))
    return d


def _helper(data_dir=None, build=True):
    """도우미 실행 파일 경로. 나눠 주는 판의 bin/ 에 있으면 그것, 없으면 스위프트로 만든 것. 만들 수 없으면 None."""
    shipped = os.path.join(HUB, "bin", "plop-hwpview")
    if os.access(shipped, os.X_OK):
        return shipped
    made = os.path.join(_lib(data_dir), "plop-hwpview")
    if os.access(made, os.X_OK) and os.path.getmtime(made) >= os.path.getmtime(SRC):
        return made
    if not build:
        return made if shutil.which("xcrun") and os.path.isfile(SRC) else None
    if not shutil.which("xcrun") or not os.path.isfile(SRC):
        return None
    os.makedirs(os.path.dirname(made), exist_ok=True)
    try:
        r = subprocess.run(["xcrun", "swiftc", "-O", "-suppress-warnings", SRC, "-o", made + ".part"],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=300)
        if r.returncode == 0:
            os.replace(made + ".part", made)
            return made
    except Exception as _oops_e:
        oops.note(_oops_e)
    return None


def can(name, data_dir=None):
    return os.path.splitext(str(name or ""))[1].lower() in EXTS and _helper(data_dir, build=False) is not None


def tag(item):
    """보여 줄 것 한 칸 {kind:"file", url, name}: 한글 파일이면 preview 주소(쪽 그림 한 장)를 붙인다."""
    try:
        if isinstance(item, dict) and item.get("kind") == "file" and item.get("url") and can(item.get("name") or item.get("url")):
            u = str(item["url"])
            item["preview"] = u + ("&" if "?" in u else "?") + "preview=1"
    except Exception as _oops_e:
        oops.note(_oops_e)
    return item


def wanted(qs, path):
    """'html'(쪽 그림 한 장), 'pdf'(그 밖의 값), 또는 None."""
    v = str(((qs or {}).get("preview") or [""])[0])
    if v in ("", "0", "false") or not can(path):
        return None
    return "html" if v == "html" else "pdf"


def pages(src, data_dir=None, timeout=120):
    """쪽 그림 SVG 경로 목록(못 그리면 빈 목록)."""
    if os.path.splitext(src)[1].lower() not in EXTS or not os.path.isfile(src):
        return []
    try:
        st = os.stat(src)
    except OSError:
        return []
    if st.st_size <= 0 or st.st_size > MAX_MB * 1024 * 1024:
        return []
    key = hashlib.sha1(("%s|%d|%d|%s" % (os.path.realpath(src), st.st_mtime_ns, st.st_size, RHWP["ver"])).encode("utf-8")).hexdigest()[:20]
    out = os.path.join(_data(data_dir), "doc_preview", key)
    done = os.path.join(out, ".done")
    svgs = lambda: sorted(glob.glob(os.path.join(out, "r[0-9]*.svg")))[:MAX_PAGES]
    if os.path.isfile(done):
        return svgs()
    with _lock:
        if os.path.isfile(done):
            return svgs()
        lib, exe = _ensure_lib(data_dir), _helper(data_dir)
        if not lib or not exe:
            return []
        os.makedirs(out, exist_ok=True)
        try:
            r = subprocess.run([exe, lib, src, out, str(MAX_PAGES)], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=timeout)
            if r.returncode == 0 and svgs():
                with open(done, "w") as fh:
                    fh.write(r.stdout.decode("utf-8", "replace").strip())   # 'pages <전체 쪽 수>'
                return svgs()
            sys.stderr.write("[hub] docview: 쪽 그림 실패 (종료 %s)\n" % r.returncode)   # 도구 출력에는 글이 들 수 있어 남기지 않는다
        except Exception as _oops_e:
            oops.note(_oops_e)
    return []


def preview_pdf(src, data_dir=None):
    """도우미가 함께 만든 PDF 경로 또는 None."""
    got = pages(src, data_dir)
    pdf = os.path.join(os.path.dirname(got[0]), "preview.pdf") if got else ""
    return pdf if pdf and os.path.isfile(pdf) else None


def preview_html(src, data_dir=None, title=""):
    """쪽 그림을 차례로 붙인 한 장(bytes) 또는 None."""
    svgs = pages(src, data_dir)
    if not svgs:
        return None
    imgs = []
    for n, p in enumerate(svgs, 1):
        with open(p, "rb") as fh:
            imgs.append('<img alt="%d쪽" src="data:image/svg+xml;base64,%s">' % (n, base64.b64encode(fh.read()).decode()))
    try:
        total = int(open(os.path.join(os.path.dirname(svgs[0]), ".done")).read().split()[-1])
    except (OSError, ValueError, IndexError):
        total = len(svgs)
    note = "보기용 그림이에요. 글꼴은 한글에서 연 것과 조금 다를 수 있어요."
    if total > len(svgs):
        note = "앞 %d쪽만 보여 드려요(모두 %d쪽). " % (len(svgs), total) + note
    return ("<!doctype html><html lang=ko><head><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\">"
            "<title>%s</title><style>body{margin:0;padding:16px 12px 28px;background:#ececec;font:13px/1.5 -apple-system,sans-serif;color:#5f6368}"
            "img{display:block;width:100%%;max-width:860px;margin:0 auto 14px;background:#fff;border-radius:6px;box-shadow:0 1px 3px rgba(0,0,0,.12)}"
            "p{max-width:860px;margin:0 auto;text-align:center}</style></head><body>%s<p>%s</p></body></html>"
            % (html.escape(title or "미리 보기"), "".join(imgs), note)).encode("utf-8")
