# -*- coding: utf-8 -*-
"""어떤 파일이든 받는다 (anyfile-1225, 사용자 "뭐는 안되고 되고가 아니고 AI 가 할 수 있는 모든 유형은 다 가능하도록").

사진·음성·영상·문서로 알려진 것은 server.save_files 가 하던 대로 다루고, 나머지는 여기서 한 번 살펴
AI 가 바로 읽을 수 있는 것을 옆에 만들어 둔다. 받은 파일은 절대 실행하지 않는다.
  - 다른 꼴의 사진(heic·tiff·psd·raw…)과 소리(flac·aiff·amr…): 볼 수 있는 사진·들을 수 있는 소리로 바꾼 사본을 함께 준다.
  - 묶음(zip·7z·rar·tar·iso·pkg·apk…): 옆 폴더에 풀고 목록과 안에 든 문서의 글을 준다. 메일(eml·msg)은 본문과 붙은 파일.
  - 프로그램(exe·dll·앱): 만든 곳·판·쓰는 기능·들어 있는 글.
  - 데이터베이스(sqlite): 표와 앞줄. 글로 된 것은 무엇이든 그대로. 그 밖: 종류와 Quick Look 그림, 들어 있는 글.
AI 에게 가는 줄은 문서와 같은 꼴("- 문서: 경로" + "뽑은 글:")이라 대화·일·메모·다시 하기가 모두 그대로 쓴다.

큰 파일은 나눠 받는다: POST /upload {id?, name, type, size, at, data(base64)} → {id, got, done}
  첫 조각은 id 없이. 답의 got 부터 이어 보낸다(끊겨도 그 자리부터). 다 보냈으면 /capture 의 files 에 {"up": id}.
"""
import base64
import binascii
import json
import mmap
import os
import re
import secrets
import shutil
import sqlite3
import struct
import subprocess
import threading
import time
import zipfile

import listen
import oops

PART = 12 * 1024 * 1024            # 조각 하나를 실은 요청의 크기
MAX_UP = 2 * 1024 * 1024 * 1024    # 나눠 보내는 파일 하나
KEEP_FREE = 3 * 1024 * 1024 * 1024
OUT_FILES, OUT_BYTES = 3000, 1024 * 1024 * 1024   # 묶음을 풀 때의 끝
SHOW = 25
UP_ID = re.compile(r"up-[0-9a-f]{24}")
PICS = {".heic", ".heif", ".avif", ".tif", ".tiff", ".bmp", ".psd", ".ico", ".icns", ".jp2", ".dng", ".cr2", ".cr3", ".nef", ".arw", ".raf", ".orf", ".rw2", ".tga", ".exr", ".jxl"}
SOUNDS = {".flac", ".aif", ".aiff", ".aifc", ".amr", ".caf", ".opus", ".3gp", ".au", ".snd", ".ac3"}
DRAWN = {".key", ".pages", ".numbers", ".stl", ".obj", ".usdz", ".usda", ".usdc", ".dae", ".ply", ".ttf", ".otf", ".ttc", ".ai", ".eps", ".ps", ".webarchive", ".rtfd", ".graffle"}
RUNS = {".exe", ".msi", ".dll", ".app", ".dmg", ".pkg", ".command", ".sh", ".bat", ".cmd", ".ps1", ".jar", ".apk", ".scr", ".vbs", ".deb", ".rpm", ".run"}
_BASE = {"dir": None}
_lock = threading.Lock()


def _run(cmd, timeout=30, **kw):
    try:
        r = subprocess.run(cmd, capture_output=True, timeout=timeout, env=dict(os.environ, LC_ALL="en_US.UTF-8"), **kw)
        return r.returncode, r.stdout.decode("utf-8", "replace")
    except (OSError, subprocess.SubprocessError):
        return -1, ""


def clean(name, cap=120):
    """받은 이름을 한 줄 글로. 경로와 줄바꿈은 뗀다(AI 에게 주는 덩어리의 꼴이 깨지지 않게)."""
    name = re.sub(r"[\x00-\x1f\x7f\u2028\u2029]", " ", str(name or "")).replace("\\", "/").rstrip("/").split("/")[-1]
    return " ".join(name.split())[-cap:]


def ext_of(name, typ=""):
    """저장할 확장자. 이름에 없으면 종류에서 짐작하고, 그래도 모르면 빈 글."""
    m = re.search(r"((?:\.tar)?\.[a-z0-9]{1,10})$", clean(name).lower())
    if m:
        return m.group(1)
    import mimetypes
    return mimetypes.guess_extension(str(typ or "")) or ""


def size(n):
    return "%.1fGB" % (n / 2 ** 30) if n >= 2 ** 30 else "%.1fMB" % (n / 2 ** 20) if n >= 2 ** 20 else "%dKB" % max(1, n // 1024)


# ------------------------------------------------------------ 나눠 받기
def _updir():
    d = os.path.join(_BASE["dir"], ".올리는-중")
    os.makedirs(d, exist_ok=True)
    return d


def _meta(uid):
    if not isinstance(uid, str) or not UP_ID.fullmatch(uid):
        return None
    try:
        with open(os.path.join(_updir(), uid + ".json"), encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def _sweep():
    """하루가 지난 조각은 치운다(다 받은 것은 이미 첨부 폴더에 이어져 있다)."""
    d = _updir()
    for n in os.listdir(d):
        with oops.quiet(OSError):
            if time.time() - os.path.getmtime(os.path.join(d, n)) > 86400:
                os.remove(os.path.join(d, n))


def put(d, Bad):
    """조각 하나를 받는다. 자리가 맞지 않으면 쓰지 않고 받은 데까지만 알려 준다."""
    try:
        raw = base64.b64decode(str(d.get("data") or ""), validate=True)
    except (ValueError, binascii.Error):
        raise Bad(400, "파일 조각을 읽지 못했어요. 다시 보내 주세요.")
    with _lock:
        uid = d.get("id")
        if uid is None:
            n = d.get("size")
            if type(n) is not int or n <= 0:
                raise Bad(400, "첨부 파일이 비어 있어요.")
            if n > MAX_UP:
                raise Bad(413, "파일 하나는 2GB까지 붙일 수 있어요.")
            _sweep()
            if shutil.disk_usage(_updir()).free < n + KEEP_FREE:
                raise Bad(507, "컴퓨터에 남은 저장 공간이 모자라요. 공간을 비운 뒤 다시 보내 주세요.")
            uid = "up-" + secrets.token_hex(12)
            meta = {"size": n, "name": clean(d.get("name")), "type": str(d.get("type") or "")[:100]}
            open(os.path.join(_updir(), uid), "wb").close()
            with open(os.path.join(_updir(), uid + ".json"), "w", encoding="utf-8") as f:
                json.dump(meta, f, ensure_ascii=False)
        else:
            meta = _meta(uid)
        p = os.path.join(_updir(), str(uid))
        if not meta or not os.path.isfile(p):
            raise Bad(404, "올리던 파일을 찾지 못했어요. 처음부터 다시 붙여 주세요.")
        got = os.path.getsize(p)
        if raw and d.get("at", 0) == got:
            if got + len(raw) > meta["size"]:
                raise Bad(400, "보낸 파일의 크기가 처음과 달라요. 다시 붙여 주세요.")
            with open(p, "ab") as f:
                f.write(raw)
            got += len(raw)
    return {"ok": True, "id": uid, "got": got, "done": got == meta["size"]}


def claim(f, Bad):
    """/capture 의 {"up": id} → (받아 둔 자리, 이름, 종류). 같은 말을 다시 보낼 수 있으니 옮기지 않는다."""
    meta = _meta(f.get("up"))
    p = os.path.join(_updir(), str(f.get("up"))) if meta else ""
    if not meta or not os.path.isfile(p):
        raise Bad(404, "올린 파일을 찾지 못했어요. 다시 붙여 주세요.")
    if os.path.getsize(p) != meta["size"]:
        raise Bad(409, "파일을 아직 다 올리지 못했어요. 잠시 뒤 다시 보내 주세요.")
    return p, meta["name"], meta["type"]


def inline(files, Bad):
    """다른 Mac 으로 넘기는 말: 여기에 올려 둔 파일은 그 Mac 에 없으니 내용을 실어 보낸다."""
    out = []
    for f in files:
        if isinstance(f, dict) and f.get("up"):
            p, name, typ = claim(f, Bad)
            if os.path.getsize(p) > 70 * 1024 * 1024:
                raise Bad(413, "다른 Mac으로는 파일 하나를 70MB까지 보낼 수 있어요.")
            with open(p, "rb") as fh:
                f = {"type": typ or "application/octet-stream", "name": name, "data": base64.b64encode(fh.read()).decode()}
        out.append(f)
    return out


def place(src, dst):
    try:
        os.link(src, dst)
    except OSError:
        shutil.copyfile(src, dst)


# ------------------------------------------------------------ 살피기
def decode(raw, cut=False):
    """글이면 글로, 아니면 None. cut: 파일 앞부분만 읽은 것(끝 글자가 잘렸을 수 있다)."""
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return raw[:len(raw) // 2 * 2].decode("utf-16", "replace")
    if b"\0" in raw:
        return None
    for enc in ("utf-8-sig", "cp949"):
        for tail in range(4 if cut else 1):
            try:
                t = raw[:len(raw) - tail].decode(enc)
            except UnicodeDecodeError:
                continue
            odd = sum(1 for c in t[:4000] if ord(c) < 32 and c not in "\t\n\r\f\x1b")
            return t if odd * 50 <= len(t[:4000]) else None
    return None


def _side(path, tail, text):
    with open(path + tail, "w", encoding="utf-8") as f:
        f.write(text)
    return path + tail


def _file(path):
    _, out = _run(["/usr/bin/file", "-b", "--mime-type", path], 10)
    _, desc = _run(["/usr/bin/file", "-b", path], 10)
    return out.strip(), " ".join(desc.split())[:300]


def _strings(b, cap=400):
    """프로그램 안에 든 사람이 읽을 글. 주소는 앞에."""
    seen, urls, out = set(), [], []
    for m in re.finditer(rb"[\x20-\x7e]{8,200}|(?:[\x20-\x7e]\0){8,200}", b):
        s = m.group().replace(b"\0", b"").decode("ascii").strip()
        if s in seen or sum(c.isalpha() or c == " " for c in s) < len(s) * .6:
            continue
        seen.add(s)
        (urls if "://" in s else out).append(s)
        if len(out) >= cap:
            break
    return urls[:60] + out


def _pe(b):
    """윈도우 프로그램의 머리글. 실행하지 않고 읽기만 한다."""
    at = struct.unpack_from("<I", b, 60)[0]
    if b[at:at + 4] != b"PE\0\0":
        return "DOS 프로그램", []
    cpu, n_sec, made = struct.unpack_from("<HHI", b, at + 4)
    opt_size, flags = struct.unpack_from("<HH", b, at + 20)
    opt = at + 24
    wide = struct.unpack_from("<H", b, opt)[0] == 0x20B
    out = ["만든 때(적힌 값): " + time.strftime("%Y-%m-%d", time.gmtime(made))] if 6e8 < made < time.time() else []
    dirs = opt + (112 if wide else 96)
    imp = struct.unpack_from("<I", b, dirs + 8)[0]
    out.append("전자 서명: " + ("붙어 있음(맞는지는 확인하지 않음)" if struct.unpack_from("<I", b, dirs + 36)[0] else "없음"))
    net = struct.unpack_from("<I", b, dirs + 14 * 8)[0]
    secs = [struct.unpack_from("<8sIIII", b, opt + opt_size + i * 40) for i in range(min(n_sec, 96))]

    def off(rva):
        for _, vs, va, rs, ro in secs:
            if va <= rva < va + max(vs, rs):
                return rva - va + ro
        return 0
    dlls, i = [], off(imp) if imp else 0
    while i and len(dlls) < 200:
        name = struct.unpack_from("<I", b, i + 12)[0]
        if not name or not off(name):
            break
        j = off(name)
        dlls.append(b[j:j + 80].split(b"\0")[0].decode("latin-1"))
        i += 20
    for key in ("FileDescription", "ProductName", "CompanyName", "FileVersion", "ProductVersion", "OriginalFilename", "LegalCopyright", "Comments"):
        k = b.find(key.encode("utf-16-le") + b"\0\0")
        if k >= 0:
            j = k + len(key) * 2 + 2
            v = b[j:j + 400].decode("utf-16-le", "ignore").lstrip("\0").split("\0")[0].strip()
            if v and v.isprintable():
                out.append("%s: %s" % (key, v))
    if dlls:
        out.append("쓰는 윈도우 기능(DLL): " + ", ".join(dlls))
    kind = {0x14C: "32비트", 0x8664: "64비트", 0xAA64: "ARM 64비트"}.get(cpu, "")
    return "윈도우 %s%s%s" % ("라이브러리(DLL)" if flags & 0x2000 else "프로그램(exe)", " " + kind if kind else "", ", .NET 으로 만든 것" if net else ""), out


def _program(path, desc):
    with open(path, "rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as b:
        what, info = desc, []
        if b[:2] == b"MZ":
            try:
                what, info = _pe(b)
            except struct.error:
                what = "윈도우 프로그램(머리글이 깨져 있음)"
        words = _strings(b[:6 << 20])
    return what, "\n".join([what, desc, ""] + info + ["", "[프로그램 안에 들어 있는 글]"] + words)


def _sqlite(path):
    import pathlib
    con = sqlite3.connect(pathlib.Path(path).as_uri() + "?mode=ro&immutable=1", uri=True, timeout=5)
    stop = time.time() + 20
    con.set_progress_handler(lambda: time.time() > stop, 100000)
    try:
        con.text_factory = lambda b: b.decode("utf-8", "replace")
        out = []
        for name, sql in con.execute("SELECT name, sql FROM sqlite_master WHERE type='table' ORDER BY name").fetchall()[:80]:
            q = '"%s"' % name.replace('"', '""')
            try:
                n = con.execute("SELECT COUNT(*) FROM " + q).fetchone()[0]
                cur = con.execute("SELECT * FROM %s LIMIT 5" % q)
                rows = ["\t".join(c[0] for c in cur.description)] + ["\t".join(str(v if not isinstance(v, bytes) else "(%d바이트)" % len(v))[:200] for v in r) for r in cur]
            except sqlite3.Error as e:
                n, rows = "?", [str(e)]
            out.append("[표 %s] %s줄\n%s\n%s" % (name, n, sql or "", "\n".join(rows)))
        return "\n\n".join(out)
    finally:
        con.close()


# ---- 묶음 풀기
class _Full(Exception):
    pass


def _join(root, name):
    """묶음 속 이름 → root 안의 자리. 위로 나가는 이름과 조종 글자는 뗀다."""
    parts = [re.sub(r'[\x00-\x1f\x7f:]', "_", x)[:120] for x in name.replace("\\", "/").split("/") if x not in ("", ".", "..")]
    return os.path.join(root, *parts) if parts else None


def _zip_name(i):
    if i.flag_bits & 0x800:
        return i.filename
    raw = i.filename.encode("cp437", "replace")
    for enc in ("utf-8", "cp949"):    # 한국어 윈도우에서 묶은 zip 은 이름이 cp949 로 들어 있다
        try:
            return raw.decode(enc)
        except UnicodeDecodeError:
            pass
    return i.filename


def _unzip(path, root):
    """→ (덧붙일 말, 묶음 속 전체 이름)"""
    note, names, left, n = "", [], OUT_BYTES, 0
    with zipfile.ZipFile(path) as z:
        for i in z.infolist():
            name = _zip_name(i)
            if name.endswith("/") or "__MACOSX/" in name or name.endswith(".DS_Store"):
                continue
            names.append("%s\t%s" % (clean(name.replace("/", " / "), 400), size(i.file_size)))
            to = _join(root, name)
            if not to or note:
                continue
            if i.flag_bits & 1:
                note = "비밀번호가 걸려 있어 풀지 못했다. 사용자에게 비밀번호를 물어본다"
                continue
            n += 1
            if n > OUT_FILES:
                note = "너무 많아 앞의 %d개만 풀었다" % OUT_FILES
                continue
            with oops.quiet(OSError, RuntimeError, zipfile.BadZipFile, NotImplementedError, ValueError, EOFError):
                os.makedirs(os.path.dirname(to), exist_ok=True)
                with z.open(i) as a, open(to, "wb") as b:
                    while left > 0:
                        part = a.read(1 << 20)
                        if not part:
                            break
                        left -= len(part)
                        b.write(part)
            if left <= 0:
                note = "너무 커서 앞의 %s만 풀었다" % size(OUT_BYTES)
    return note, names


def _untar(path, root):
    """zip 이 아닌 묶음은 Mac 에 원래 있는 bsdtar 로. 풀린 크기를 보다가 넘치면 멈춘다."""
    tar = shutil.which("bsdtar")
    if not tar:
        return "이 컴퓨터에는 이 묶음을 푸는 도구가 없다", []
    code, out = _run([tar, "-tf", path], 40, stdin=subprocess.DEVNULL)
    names = [clean(x.replace("/", " / "), 400) for x in out.splitlines() if x and not x.endswith("/")]
    if not names:
        return "", []
    note = ""
    run = subprocess.Popen([tar, "-xf", path, "-C", root, "--no-same-owner", "--no-same-permissions"], stdin=subprocess.DEVNULL,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=dict(os.environ, LC_ALL="en_US.UTF-8"))
    stop = time.time() + 90
    while True:
        try:
            if run.wait(.4) and not note:
                note = "일부를 풀지 못했다(비밀번호가 걸렸거나 깨진 묶음일 수 있다)"
            return note, names
        except subprocess.TimeoutExpired:
            pass
        n = total = 0
        for d, _, fs in os.walk(root):
            n += len(fs)
            for f in fs:
                with oops.quiet(OSError):
                    total += os.lstat(os.path.join(d, f)).st_size
        if n > OUT_FILES or total > OUT_BYTES or time.time() > stop:
            note = "너무 크거나 많아 일부만 풀었다"
            run.kill()


def _gunzip(path, root, name):
    """묶음이 아니라 파일 하나를 눌러 둔 것(gz·bz2·xz)."""
    import bz2
    import gzip
    import lzma
    with open(path, "rb") as f:
        head = f.read(6)
    op = gzip.open if head[:2] == b"\x1f\x8b" else bz2.open if head[:3] == b"BZh" else lzma.open if head == b"\xfd7zXZ\0" else None
    if not op:
        return "", []
    to = _join(root, re.sub(r"\.(gz|bz2|xz)$", "", name, flags=re.I) or "파일")
    left = OUT_BYTES
    with oops.quiet(OSError, EOFError, ValueError, lzma.LZMAError), op(path) as a, open(to, "wb") as b:
        while left > 0:
            part = a.read(1 << 20)
            if not part:
                break
            left -= len(part)
            b.write(part)
    return "" if left > 0 else "너무 커서 앞의 %s만 풀었다" % size(OUT_BYTES), [os.path.basename(to)] if os.path.isfile(to) else []


def _tame(root):
    """푼 것에서 바깥을 가리키는 이음과 실행 표시를 뗀다. → 남은 파일들"""
    got = []
    for d, ds, fs in os.walk(root):
        for x in ds + fs:
            p = os.path.join(d, x)
            if os.path.islink(p) or not (os.path.isfile(p) or os.path.isdir(p)):
                with oops.quiet(OSError):
                    os.remove(p)
            elif os.path.isfile(p):
                with oops.quiet(OSError):
                    os.chmod(p, 0o644)
                got.append(p)
            else:
                with oops.quiet(OSError):
                    os.chmod(p, 0o755)
    return sorted(got)


def _inner(files):
    """묶음 안의 문서도 글을 뽑아 옆에 두고, 못 여는 사진은 바꿔 둔다."""
    import dropin
    n = 0
    for p in files:
        e = os.path.splitext(p)[1].lower()
        if n >= 40:
            break
        if e in PICS:
            n += 1
            _picture(p)
        elif e in dropin.TEXTED or e in (".txt", ".csv", ".md"):
            n += 1
            with oops.quiet():
                dropin.doc_line(p)


def _bundle(path, name, desc):
    root = os.path.splitext(path)[0] + "-푼것"
    os.makedirs(root, exist_ok=True)
    note, names = "", []
    if zipfile.is_zipfile(path):
        with oops.quiet(zipfile.BadZipFile, OSError, ValueError):
            note, names = _unzip(path, root)
    if not names:
        note, names = _untar(path, root)
    if not names:
        note, names = _gunzip(path, root, name)
    files = _tame(root)
    if not files:
        shutil.rmtree(root, ignore_errors=True)
        if not names:
            return None
    else:
        _inner(files)
    side = _side(path, ".txt", "\n".join([desc, "들어 있는 파일 %d개%s" % (len(names), " (%s)" % note if note else ""), ""] + names))
    show = [x.split("\t")[0] for x in names[:SHOW]]
    more = " 외 %d개" % (len(names) - SHOW) if len(names) > SHOW else ""
    return side, ("\n  푼 자리: %s (파일 %d개. Read·Glob 으로 바로 볼 수 있고, 안에 든 문서의 글은 같은 이름 뒤에 .txt)" % (root, len(files)) if files else "") + \
        ("\n  %s." % note if note else "") + "\n  들어 있는 것: " + ", ".join(show) + more


def _mail(path):
    """eml → (본문, [(이름, 내용)])"""
    import email
    import email.policy
    with open(path, "rb") as f:
        m = email.message_from_binary_file(f, policy=email.policy.default)
    body = m.get_body(("plain", "html"))
    t = body.get_content() if body else ""
    if body and body.get_content_subtype() == "html":
        import dropin
        t = dropin._xml_text(re.sub(r"(?is)<(script|style).*?</\1>", "", t), r"(?i)<br\s*/?>|</p>|</div>|</tr>")
    head = ["%s: %s" % (k, clean(m[h], 400)) for k, h in (("제목", "subject"), ("보낸 사람", "from"), ("받는 사람", "to"), ("때", "date")) if m[h]]
    return "\n".join(head + ["", t]), [(clean(a.get_filename()) or "붙은 파일", a.get_payload(decode=True) or b"") for a in m.iter_attachments()]


def _mail_out(path, text, files):
    more = ""
    if files:
        root = os.path.splitext(path)[0] + "-푼것"
        os.makedirs(root, exist_ok=True)
        for n, raw in files[:100]:
            with open(_join(root, n) or os.path.join(root, "파일"), "wb") as f:
                f.write(raw)
        _inner(_tame(root))
        more = "\n  메일에 붙은 파일: %s (%s)" % (root, ", ".join(n for n, _ in files[:SHOW]))
    return _side(path, ".txt", text), more


# ---- 바꾼 사본
def _picture(path, to=None):
    to = to or path + ".jpg"
    if os.path.exists("/usr/bin/sips"):
        _run(["/usr/bin/sips", "-s", "format", "jpeg", "-s", "formatOptions", "88", "-Z", "2600", path, "--out", to], 60)
    return to if os.path.isfile(to) and os.path.getsize(to) else None


def _sound(path):
    to = path + ".m4a"
    if os.path.exists("/usr/bin/afconvert"):
        _run(["/usr/bin/afconvert", "-f", "m4af", "-d", "aac", path, to], 120)
    return to if os.path.isfile(to) and os.path.getsize(to) else None


def _peek(path):
    """Quick Look 으로 그린 첫 화면(넘버스·키노트·3D·글꼴…). 못 그리면 None."""
    if os.path.splitext(path)[1].lower() not in DRAWN or not os.path.exists("/usr/bin/qlmanage"):   # 모르는 형식이면 20초를 멈춰 있다
        return None
    d = path + ".ql"
    os.makedirs(d, exist_ok=True)
    try:
        _run(["/usr/bin/qlmanage", "-t", "-s", "1600", "-o", d, path], 20)
        got = [x for x in os.listdir(d) if x.endswith(".png")]
        if got:
            os.replace(os.path.join(d, got[0]), path + ".미리보기.png")
            return path + ".미리보기.png"
    finally:
        shutil.rmtree(d, ignore_errors=True)
    return None


NO_TEXT = "없음 (이 형식에서는 글을 뽑지 못했다. 이 자리에서 더 볼 수 없으면 무엇인지까지만 말하고, 파고들어야 하면 일로 넘긴다)"


def settle(path, name="", typ=""):
    """받아 둔 파일 하나를 살핀다. → (종류, AI 가 볼 자리, 그 줄 아래에 붙일 말). 어떤 파일이 와도 오류를 내지 않는다."""
    e = os.path.splitext(path)[1].lower()
    n = os.path.getsize(path)
    try:
        mime, desc = _file(path)
        if e in PICS or mime.startswith("image/") and "svg" not in mime:
            jpg = os.path.splitext(path)[0] + ".jpg"   # 대화에 다시 보이는 사진 이름(store.talk_pics)과 같은 꼴
            jpg = _picture(path, path + ".jpg" if os.path.exists(jpg) else jpg)
            if jpg:
                return "사진", jpg, "\n  원본: %s (%s, %s. 볼 수 있게 바꾼 사본이 위의 사진이다. 원본을 다뤄야 하면 원본을 쓴다)" % (path, e.lstrip(".") or mime, size(n))
        if e in SOUNDS or mime.startswith("audio/"):
            m4a = _sound(path)
            if m4a:
                said = listen.text(m4a, wait=60)
                return "음성", m4a, "\n  받아쓴 글: %s (원본: %s)" % (said, path) if said else "\n  받아쓴 글: 없음 (들을 수 있으면 직접 듣는다. 원본: %s)" % path
        side, more = _look(path, name, e, mime, desc, n)
        if mime.startswith("video/"):
            more += "\n  (영상 파일인데 이 Mac 이 장면을 뽑지 못했다. 영상을 볼 수 있으면 직접 본다.)"   # route 가 이 말을 보고 영상을 보는 AI 를 고른다
    except Exception as err:   # 깨진 파일도 받는다: 무엇인지 모른다고 알리고 원본 자리를 준다
        oops.note(err)
        side, more, desc = "", "", "알 수 없는 파일"
    t = "\n  뽑은 글: " + ("%s (%s)" % (side, size(os.path.getsize(side))) if side else NO_TEXT)
    t += "\n  종류: %s, %s" % (desc or typ or "알 수 없음", size(n)) + more
    if e in RUNS or "executable" in desc:
        _run(["/usr/bin/xattr", "-w", "com.apple.quarantine", "0081;%x;plop;" % int(time.time()), path], 5)
        t += "\n  (실행할 수 있는 파일이다. 사용자가 실행해 달라고 하지 않았으면 실행하지 않는다.)"
    return "문서", path, t


def _look(path, name, e, mime, desc, n):
    """→ (뽑은 글의 자리 또는 "", 덧붙일 말)"""
    import dropin
    import olebox
    with open(path, "rb") as f:
        head = f.read(256 * 1024)
    if head[:16] == b"SQLite format 3\0":
        return _side(path, ".txt", _sqlite(path)), ""
    if head[:2] == b"MZ" or "Mach-O" in desc or head[:4] == b"\x7fELF":
        what, text = _program(path, desc)
        side, more = _side(path, ".txt", text), "\n  무엇: %s" % what
        if head[:2] == b"MZ" and (".rar" in desc or "self-extracting" in desc.lower() or "7z" in desc):
            got = _bundle(path, name, desc)
            if got:
                _side(path, ".txt", text + "\n\n[묶음 속 파일]\n" + open(got[0], encoding="utf-8").read())
                more += got[1]
        return side, more
    if head[:8] == olebox.MAGIC:
        text = olebox.text(path)
        if text:
            return _mail_out(path, text, olebox.attachments(path))
        if olebox.locked(path):
            return "", "\n  (비밀번호가 걸린 문서라 열지 못했다. 사용자에게 비밀번호를 물어보거나 풀어서 다시 보내 달라고 한다.)"
    if head[:4] == b"%PDF":
        place(path, path + ".pdf")
        return path + ".pdf", "\n  (PDF 라 위의 파일을 직접 열어 읽는다.)"
    if e in dropin.TEXTED:
        text = dropin.extract(path)
        if text:
            return _side(path, ".txt", text), ""
    if e in (".eml", ".mht", ".mhtml") or mime == "message/rfc822":
        return _mail_out(path, *_mail(path))
    if head[:6] == b"bplist":
        text = _run(["/usr/bin/plutil", "-convert", "xml1", "-o", "-", path], 15)[1]
        if text:
            return _side(path, ".txt", text), ""
    text = decode(head, cut=n > len(head))
    if text is not None:
        if head[:2] in (b"\xff\xfe", b"\xfe\xff") or not _is_utf8(head):   # AI 는 utf-8 만 바로 읽는다
            with open(path, "rb") as f:
                text = decode(f.read(64 << 20), cut=True) or text
            return _side(path, ".txt", text), ""
        return path, "\n  (글로 된 파일이라 그대로 Read 로 연다. 길면 나눠서 연다.)"
    got = _bundle(path, name, desc)
    shot = _peek(path)
    pic = "\n  미리보기 그림: %s (Read 로 본다)" % shot if shot else ""
    if got:
        return got[0], got[1] + pic
    with open(path, "rb") as f:
        words = _strings(f.read(6 << 20))
    return (_side(path, ".txt", "\n".join([desc, "", "[파일 안에 들어 있는 글]"] + words)) if len(words) > 5 else ""), pic


def _is_utf8(raw):
    for tail in range(4):
        try:
            raw[:len(raw) - tail].decode("utf-8")
            return True
        except UnicodeDecodeError:
            pass
    return False


def install(srv):
    _BASE["dir"] = os.path.join(srv.worker_mod.WORK_DIR, srv.config.workshop(), "첨부")

    def r_upload(h, qs):
        return put(h.body(PART), srv.Bad)
    srv.ROUTES.append((r"/upload", "POST", r_upload))
