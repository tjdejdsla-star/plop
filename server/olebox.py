# -*- coding: utf-8 -*-
"""옛 묶음 문서(OLE: hwp·xls·ppt·msg)에서 글만 뽑는다 (anyfile-1225). 표준 라이브러리만 쓴다.

text(path) → 뽑은 글(없으면 ""). attachments(path) → 메일(msg)에 붙은 [(이름, 내용)].
망가진 파일이 와도 멈추지 않게 사슬 길이를 파일 크기로 끊고, 오류는 부르는 쪽(dropin.extract)이 삼킨다.
"""
import datetime
import re
import struct
import zlib

MAGIC = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"
CAP = 200 * 1024 * 1024
END = 0xFFFFFFFA   # 이 값부터는 사슬의 끝·빈 자리


class Ole:
    def __init__(self, path):
        with open(path, "rb") as f:
            self.b = b = f.read(CAP)
        if b[:8] != MAGIC:
            raise ValueError("묶음 문서가 아님")
        self.sec, self.mini = 1 << struct.unpack_from("<H", b, 30)[0], 1 << struct.unpack_from("<H", b, 32)[0]
        if self.sec not in (512, 4096) or self.mini != 64:
            raise ValueError("모르는 묶음 크기")
        first_dir, self.cut, first_mini, _, more, n_more = struct.unpack_from("<I4xIIIII", b, 48)
        difat = list(struct.unpack_from("<109I", b, 76))
        per = self.sec // 4
        for _ in range(min(n_more, len(b) // self.sec)):
            if more >= END:
                break
            part = struct.unpack("<%dI" % per, self._sector(more))
            difat += part[:-1]
            more = part[-1]
        self.fat = []
        for s in difat:
            if s < END:
                self.fat += struct.unpack("<%dI" % per, self._sector(s))
        raw = self._chain(first_dir)
        self.dirs = []
        for i in range(0, len(raw) - 127, 128):
            n = struct.unpack_from("<H", raw, i + 64)[0]
            left, right, child = struct.unpack_from("<III", raw, i + 68)
            start, size = struct.unpack_from("<IQ", raw, i + 116)
            if self.sec == 512:
                size &= 0xFFFFFFFF
            self.dirs.append((raw[i:i + max(0, min(64, n) - 2)].decode("utf-16-le", "replace"), raw[i + 66], left, right, child, start, size))
        if not self.dirs:
            raise ValueError("빈 묶음 문서")
        m = self._chain(first_mini) if first_mini < END else b""
        self.minifat = struct.unpack("<%dI" % (len(m) // 4), m[:len(m) // 4 * 4])
        self.ministream = self._chain(self.dirs[0][5])[:self.dirs[0][6]]
        self.names = {}
        todo, seen = [(self.dirs[0][4], "")], set()
        while todo:
            i, at = todo.pop()
            if i >= len(self.dirs) or i in seen:
                continue
            seen.add(i)
            name, kind, left, right, child = self.dirs[i][:5]
            todo += [(left, at), (right, at)]
            if kind == 1:
                todo.append((child, at + name + "/"))
            elif kind == 2:
                self.names[at + name] = i

    def _sector(self, s):
        got = self.b[(s + 1) * self.sec:(s + 2) * self.sec]
        return got.ljust(self.sec, b"\0")

    def _chain(self, s):
        out, left = [], len(self.b) // self.sec + 1
        while s < END and left > 0:
            out.append(self._sector(s))
            s = self.fat[s] if s < len(self.fat) else END
            left -= 1
        return b"".join(out)

    def read(self, name):
        i = self.names.get(name)
        if i is None:
            return b""
        s, size = self.dirs[i][5:7]
        if size >= self.cut:
            return self._chain(s)[:size]
        out, left = [], len(self.minifat) + 1
        while s < END and left > 0:
            out.append(self.ministream[s * 64:(s + 1) * 64])
            s = self.minifat[s] if s < len(self.minifat) else END
            left -= 1
        return b"".join(out)[:size]


def text(path):
    o = Ole(path)
    if "FileHeader" in o.names:
        return _hwp(o)
    for name in ("Workbook", "Book"):
        if name in o.names:
            return _xls(o.read(name))
    if "PowerPoint Document" in o.names:
        return _ppt(o.read("PowerPoint Document"))
    if any(n.startswith("__substg1.0_") for n in o.names):
        return _msg(o)
    return ""


def locked(path):
    """비밀번호가 걸린 문서인가 (새 오피스 문서도 비밀번호를 걸면 이 묶음에 싸인다)."""
    o = Ole(path)
    if "EncryptedPackage" in o.names:
        return True
    if "FileHeader" in o.names:
        return bool(struct.unpack_from("<I", o.read("FileHeader").ljust(40, b"\0"), 36)[0] & 2)
    b = next((o.read(n) for n in ("Workbook", "Book") if n in o.names), b"")
    return any(t == 0x2F for t in _kinds(b, 20))


def _kinds(b, n):
    i = 0
    while i + 4 <= len(b) and n:
        t, size = struct.unpack_from("<HH", b, i)
        yield t
        i, n = i + 4 + size, n - 1


# ---- 한글 5.0
def _records(b):
    i = 0
    while i + 4 <= len(b):
        h = struct.unpack_from("<I", b, i)[0]
        i, n = i + 4, h >> 20
        if n == 0xFFF:
            if i + 4 > len(b):
                return
            n = struct.unpack_from("<I", b, i)[0]
            i += 4
        yield h & 0x3FF, b[i:i + n]
        i += n


def _hwp_para(b):
    out, i = [], 0
    codes = struct.unpack("<%dH" % (len(b) // 2), b[:len(b) // 2 * 2])
    buf = bytearray()
    while i < len(codes):
        c = codes[i]
        if c >= 32:
            buf += struct.pack("<H", c)
            i += 1
            continue
        if buf:
            out.append(buf.decode("utf-16-le", "replace"))
            buf = bytearray()
        if c in (0, 10, 13) or 24 <= c <= 31:   # 한 글자짜리 조판 부호
            out.append("\n" if c == 10 else "-" if c == 24 else " " if c in (30, 31) else "")
            i += 1
        else:                                    # 표·그림·칸 띄움처럼 여덟 글자를 차지하는 것
            out.append("\t" if c == 9 else "")
            i += 8
    if buf:
        out.append(buf.decode("utf-16-le", "replace"))
    return "".join(out)


def _hwp(o):
    flags = struct.unpack_from("<I", o.read("FileHeader").ljust(40, b"\0"), 36)[0]
    if flags & 2:
        return ""    # 암호가 걸린 문서
    out = []
    if not flags & 4:   # 배포용 문서는 본문이 잠겨 있다
        parts = sorted((n for n in o.names if re.match(r"BodyText/Section\d+$", n)), key=lambda n: int(re.search(r"\d+$", n).group()))
        for n in parts:
            b = o.read(n)
            if flags & 1:
                b = zlib.decompressobj(-15).decompress(b, CAP)
            out += [_hwp_para(r) for tag, r in _records(b) if tag == 67]
    t = "\n".join(p for p in out if p.strip())
    return t or o.read("PrvText").decode("utf-16-le", "replace")   # 못 읽으면 문서에 들어 있는 미리보기 글(앞부분)


# ---- 엑셀 97~2003
def _rk(v):
    n = struct.unpack("<d", struct.pack("<Q", (v & 0xFFFFFFFC) << 32))[0] if not v & 2 else (v - (1 << 32) if v & 0x80000000 else v) >> 2
    return n / 100 if v & 1 else n


def day(n, frac=True, base1904=False):
    """엑셀 날짜 수 → 글. 날짜로 볼 수 없는 수면 None."""
    if not 0 <= n < 2958466:
        return None
    d = datetime.datetime(1904, 1, 1) if base1904 else datetime.datetime(1899, 12, 30 if n >= 60 else 31)
    d += datetime.timedelta(seconds=round(n * 86400))
    if n < 1:
        return d.strftime("%H:%M")
    return d.strftime("%Y-%m-%d %H:%M" if frac and n % 1 else "%Y-%m-%d")


def dateish(code, i=0):
    """엑셀 표시 꼴이 날짜나 시각인가."""
    if code is None:
        return 14 <= i <= 22 or 27 <= i <= 36 or 45 <= i <= 47 or 50 <= i <= 58
    return bool(re.search(r"[ymdhs]", re.sub(r'"[^"]*"|\\.|\[[^\]]*\]', "", code), re.I)) and "General" not in code


def num(v):
    return str(int(v)) if v == int(v) and abs(v) < 1e15 else repr(round(v, 10))


def _sst(chunks):
    """모든 낱말 표. 한 낱말이 다음 덩어리(CONTINUE)로 넘어가면 그 앞에 글자 크기 표시가 다시 붙는다."""
    out, k, i = [], 0, 8
    total = struct.unpack_from("<I", chunks[0], 4)[0]

    def skip(n):
        nonlocal k, i
        while n > 0 and k < len(chunks):
            step = min(n, len(chunks[k]) - i)
            i, n = i + step, n - step
            if i >= len(chunks[k]) and n > 0:
                k, i = k + 1, 0
    while len(out) < total and k < len(chunks):
        if i >= len(chunks[k]):
            k, i = k + 1, 0
            continue
        n, f = struct.unpack_from("<HB", chunks[k], i)
        i += 3
        runs = ext = 0
        if f & 8:
            runs = struct.unpack_from("<H", chunks[k], i)[0]
            i += 2
        if f & 4:
            ext = struct.unpack_from("<I", chunks[k], i)[0]
            i += 4
        s = ""
        while n > 0:
            if i >= len(chunks[k]):
                k, i = k + 1, 0
                if k >= len(chunks):
                    break
                f = chunks[k][0]
                i = 1
            w = 2 if f & 1 else 1
            take = min(n, (len(chunks[k]) - i) // w)
            if take <= 0:
                i = len(chunks[k])
                continue
            s += chunks[k][i:i + take * w].decode("utf-16-le" if w == 2 else "latin-1", "replace")
            i, n = i + take * w, n - take
        skip(runs * 4 + ext)
        out.append(s)
    return out


def _xls(b, rows=5000):
    recs, i = [], 0
    while i + 4 <= len(b):
        t, n = struct.unpack_from("<HH", b, i)
        recs.append((i, t, b[i + 4:i + 4 + n]))
        i += 4 + n
    if any(t == 0x2F for _, t, _ in recs[:20]):
        return ""    # 암호가 걸린 문서
    names, sst, fmts, xfs, base = {}, [], {}, [], False
    for k, (_, t, d) in enumerate(recs):
        if t == 0x85 and len(d) > 8:
            names[struct.unpack_from("<I", d)[0]] = d[8:].decode("utf-16-le" if d[7] & 1 else "latin-1", "replace")
        elif t == 0xFC and len(d) >= 8:
            chunks = [d]
            for _, t2, d2 in recs[k + 1:]:
                if t2 != 0x3C:
                    break
                chunks.append(d2)
            sst = _sst(chunks)
        elif t == 0x41E and len(d) > 5:
            fmts[struct.unpack_from("<H", d)[0]] = d[5:].decode("utf-16-le" if d[4] & 1 else "latin-1", "replace")
        elif t == 0xE0 and len(d) >= 4:
            xfs.append(struct.unpack_from("<H", d, 2)[0])
        elif t == 0x22 and len(d) >= 2:
            base = d[0] == 1

    def show(xf, v):
        f = xfs[xf] if xf < len(xfs) else 0
        return (day(v, base1904=base) if dateish(fmts.get(f), f) else None) or num(v)
    out, sheet, cells, last = [], None, {}, None

    def close():
        if sheet is not None and cells:
            out.append("[시트 %s]\n%s" % (sheet, grid(cells, rows)))
    for at, t, d in recs:
        if t == 0x809 and at in names:
            close()
            sheet, cells = names[at], {}
        elif sheet is None or len(d) < 6:
            continue
        else:
            r, c, xf = struct.unpack_from("<HHH", d)
            if t == 0xFD and len(d) >= 10:
                n = struct.unpack_from("<I", d, 6)[0]
                cells[r, c] = sst[n] if n < len(sst) else ""
            elif t == 0x203 and len(d) >= 14:
                cells[r, c] = show(xf, struct.unpack_from("<d", d, 6)[0])
            elif t == 0x27E and len(d) >= 10:
                cells[r, c] = show(xf, _rk(struct.unpack_from("<I", d, 6)[0]))
            elif t == 0xBD:
                for j in range((len(d) - 6) // 6):
                    xf, v = struct.unpack_from("<HI", d, 4 + j * 6)
                    cells[r, c + j] = show(xf, _rk(v))
            elif t == 6 and len(d) >= 14:
                last = (r, c)
                if d[12:14] != b"\xff\xff":
                    cells[r, c] = show(xf, struct.unpack_from("<d", d, 6)[0])
                elif d[6] == 1:
                    cells[r, c] = "TRUE" if d[8] else "FALSE"
            elif t == 0x207 and last and len(d) > 3:
                n = struct.unpack_from("<H", d)[0]
                cells[last] = d[3:3 + n * (2 if d[2] & 1 else 1)].decode("utf-16-le" if d[2] & 1 else "latin-1", "replace")
            elif t == 0x204 and len(d) > 9:
                cells[r, c] = d[9:].decode("utf-16-le" if d[8] & 1 else "latin-1", "replace")
    close()
    return "\n\n".join(out)


def grid(cells, rows=5000):
    """{(줄, 칸): 글} → 탭으로 나눈 표. 빈 칸도 자리를 지켜 칸이 밀리지 않는다."""
    by = {}
    for (r, c), v in cells.items():
        v = " ".join(str(v).split())
        if v:
            by.setdefault(r, {})[c] = v
    if not by:
        return ""
    first = min(min(x) for x in by.values())
    lines = ["\t".join(by[r].get(c, "") for c in range(first, max(by[r]) + 1)) for r in sorted(by)[:rows]]
    if len(by) > rows:
        lines.append("(모두 %d줄 가운데 앞 %d줄만 뽑았다. 나머지는 원본에 있다)" % (len(by), rows))
    return "\n".join(lines)


# ---- 파워포인트 97~2003, 아웃룩 메일
def _ppt(b):
    out, todo = [], [(0, len(b))]
    while todo:
        i, end = todo.pop()
        while i + 8 <= end:
            ver, t, n = struct.unpack_from("<HHI", b, i)
            i, stop = i + 8, min(end, i + 8 + n)
            if t == 0x3F8 or (t == 0xFF0 and ver >> 4 == 1):   # 바탕 서식의 "제목을 입력하세요" 같은 글
                i = stop
                continue
            if ver & 0xF == 0xF:
                todo.append((stop, end))
                end = stop
                continue
            if t in (0xFA0, 0xFA8):
                out.append(b[i:stop].decode("utf-16-le" if t == 0xFA0 else "latin-1", "replace").replace("\r", "\n").replace("\x0b", "\n"))
            i = stop
    return "\n\n".join(t for t in out if t.strip() and t.strip() != "*")


def _prop(o, at, tag):
    b = o.read("%s__substg1.0_%s001F" % (at, tag))
    if b:
        return b.decode("utf-16-le", "replace").strip("\0")
    b = o.read("%s__substg1.0_%s001E" % (at, tag))
    try:
        return b.decode("utf-8").strip("\0")
    except UnicodeDecodeError:
        return b.decode("cp949", "replace").strip("\0")


def _msg(o):
    head = [(k, _prop(o, "", t)) for k, t in (("제목", "0037"), ("보낸 사람", "0C1A"), ("받는 사람", "0E04"))]
    names = [n for n, _ in _files(o, data=False)]
    return "\n".join(["%s: %s" % (k, v) for k, v in head if v] + (["붙은 파일: " + ", ".join(names)] if names else []) + ["", _prop(o, "", "1000")])


def _files(o, data=True):
    out = []
    for at in sorted({n.split("/")[0] + "/" for n in o.names if n.startswith("__attach_")}):
        name = _prop(o, at, "3707") or _prop(o, at, "3704")
        if name:
            out.append((name, o.read(at + "__substg1.0_37010102") if data else b""))
    return out


def attachments(path):
    o = Ole(path)
    return _files(o) if any(n.startswith("__substg1.0_") for n in o.names) else []
