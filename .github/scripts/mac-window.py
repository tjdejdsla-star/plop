# -*- coding: utf-8 -*-
"""GitHub 의 시험용 Mac 에서 plop 창을 사람처럼 본다: 손쉬운 사용으로 글과 단추를 찾고, 마우스로 누른다.

  mac-window.py see   <pid> <글> [초]     그 글이 창에 보일 때까지 기다린다
  mac-window.py click <pid> <단추> [초]   그 단추가 보이면 가운데를 마우스로 누른다
  mac-window.py double <앱 이름>          그 앱의 맨 앞 창 한가운데를 두 번 누른다(디스크 창의 plop)
  mac-window.py comma                     맨 앞 앱에 ⌘, 를 누른다(설정 열기)
  mac-window.py texts <pid>               창에 보이는 글 모두
  mac-window.py frame <pid>               창의 자리: x,y,폭,높이
  mac-window.py drawn <pid> [초]          창 안이 빈 종이가 아니라 정말 그려져 보일 때까지 기다린다. 단추가 눌려도 그림은 안 나온 적이 있다
  mac-window.py windows                   화면에 떠 있는 창 모두: 앱, pid, 층, 자리
  mac-window.py panes                     시스템 설정의 개인정보 칸: 바로 가는 주소와 이름. macOS 가 바꾸면 server/direct_mac.py 의 PANES 와 control 도 바꾼다
"""
import ctypes as c
import glob
import json
import plistlib
import re
import struct
import subprocess
import sys
import tempfile
import time
from collections import Counter

P, UTF8 = c.c_void_p, 0x08000100
AX = c.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices")
CF = c.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
CG = c.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")


class Pair(c.Structure):
    _fields_ = [("a", c.c_double), ("b", c.c_double)]


def bind(lib, name, result, *args):
    f = getattr(lib, name)
    f.restype, f.argtypes = result, list(args)
    return f


app_of = bind(AX, "AXUIElementCreateApplication", P, c.c_int32)
copy = bind(AX, "AXUIElementCopyAttributeValue", c.c_int32, P, P, c.POINTER(P))
unpack = bind(AX, "AXValueGetValue", c.c_ubyte, P, c.c_uint32, P)
make = bind(CF, "CFStringCreateWithCString", P, P, c.c_char_p, c.c_uint32)
read = bind(CF, "CFStringGetCString", c.c_ubyte, P, P, c.c_long, c.c_uint32)
kind = bind(CF, "CFGetTypeID", c.c_ulong, P)
count = bind(CF, "CFArrayGetCount", c.c_long, P)
item = bind(CF, "CFArrayGetValueAtIndex", P, P, c.c_long)
value = bind(CF, "CFDictionaryGetValue", P, P, P)
number = bind(CF, "CFNumberGetValue", c.c_ubyte, P, c.c_long, P)
windows_now = bind(CG, "CGWindowListCopyWindowInfo", P, c.c_uint32, c.c_uint32)
mouse = bind(CG, "CGEventCreateMouseEvent", P, P, c.c_uint32, Pair, c.c_uint32)
post = bind(CG, "CGEventPost", None, c.c_uint32, P)
key = bind(CG, "CGEventCreateKeyboardEvent", P, P, c.c_uint16, c.c_bool)
hold = bind(CG, "CGEventSetFlags", None, P, c.c_uint64)
mark = bind(CG, "CGEventSetIntegerValueField", None, P, c.c_uint32, c.c_int64)
STRING, ARRAY = bind(CF, "CFStringGetTypeID", c.c_ulong)(), bind(CF, "CFArrayGetTypeID", c.c_ulong)()


def cf(text):
    return make(None, text.encode(), UTF8)


NAMES = {n: cf(n) for n in ("AXWindows", "AXChildren", "AXRole", "AXTitle", "AXDescription", "AXValue", "AXPosition", "AXSize")}


def text_of(ref):
    if not ref or kind(ref) != STRING:
        return ""
    buf = c.create_string_buffer(8192)
    return buf.value.decode("utf-8", "replace") if read(ref, buf, len(buf), UTF8) else ""


def get(el, name):
    out = P()
    return out.value if copy(el, NAMES[name], c.byref(out)) == 0 else None   # 짧게 돌고 끝나는 시험이라 놓아주지 않는다


def kids(el, name="AXChildren"):
    ref = get(el, name)
    return [item(ref, i) for i in range(count(ref))] if ref and kind(ref) == ARRAY else []


def pair(el, name, form):
    v, ref = Pair(), get(el, name)
    return (v.a, v.b) if ref and unpack(ref, form, c.byref(v)) else (0, 0)


def frame(el):
    return pair(el, "AXPosition", 1) + pair(el, "AXSize", 2)


def walk(el, deep=0):
    role = text_of(get(el, "AXRole"))
    yield el, role, " ".join(x for x in (text_of(get(el, n)) for n in ("AXTitle", "AXDescription", "AXValue")) if x)
    if deep < 40:
        for k in kids(el):
            yield from walk(k, deep + 1)


def all_of(pid):
    for w in kids(app_of(pid), "AXWindows"):
        yield from walk(w)


def until(seconds, look):
    end = time.time() + seconds
    while True:
        got = look()
        if got or time.time() > end:
            return got
        time.sleep(0.25)


def screen_windows():
    def num(box, key):
        v, ref = c.c_double(), value(box, cf(key))
        return v.value if ref and number(ref, 13, c.byref(v)) else 0   # kCFNumberDoubleType
    got = windows_now(1, 0)   # 화면에 보이는 것만
    for i in range(count(got)):
        w = item(got, i)
        b = value(w, cf("kCGWindowBounds"))
        yield dict(app=text_of(value(w, cf("kCGWindowOwnerName"))), pid=int(num(w, "kCGWindowOwnerPID")), layer=int(num(w, "kCGWindowLayer")),
                   box=[int(num(b, k)) for k in ("X", "Y", "Width", "Height")])


def drawn(pid):
    """창 안쪽을 찍어, 가장 많은 색(바탕)이 아닌 점이 몇 퍼센트인지 센다. 줄이 어긋나지 않게 폭은 4의 배수로"""
    x, y, w, h = (int(v) for v in frame(kids(app_of(pid), "AXWindows")[0]))
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(["/usr/sbin/screencapture", "-x", "-R%d,%d,%d,%d" % (x + 16, y + 48, (w - 32) // 4 * 4, h - 64), d + "/a.png"], check=True)
        subprocess.run(["/usr/bin/sips", "-s", "format", "bmp", d + "/a.png", "--out", d + "/a.bmp"], check=True, stdout=subprocess.DEVNULL)
        with open(d + "/a.bmp", "rb") as file:
            data = file.read()
    start, step = struct.unpack_from("<I", data, 10)[0], struct.unpack_from("<H", data, 28)[0] // 8
    dots = Counter(data[i:i + step] for i in range(start, len(data) - step + 1, step))
    return 100 * (1 - dots.most_common(1)[0][1] / sum(dots.values()))


def panes():
    pane = "/System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex/Contents"
    for f in glob.glob(pane + "/MacOS/*"):
        print(" ".join(sorted({m.decode() for m in re.findall(rb"Privacy_[A-Za-z]+", open(f, "rb").read())})))
    for f in glob.glob(pane + "/Resources/**/*.loctable", recursive=True):
        with open(f, "rb") as file:
            words = plistlib.load(file)
        for key, text in words.get("en", {}).items():
            if isinstance(text, str) and len(text) < 60 and re.search("Accessibility|Device Control|Override|Screen.*Record|Files & Folders|Full Disk", text):
                print(key, "|", text, "|", words.get("ko", {}).get(key))
    asker = "/System/Library/PrivateFrameworks/UniversalAccess.framework/Versions/A/Resources/universalAccessAuthWarn.app/Contents/Resources"
    for f in glob.glob(asker + "/**/*.loctable", recursive=True) + glob.glob(asker + "/**/*.strings", recursive=True):
        with open(f, "rb") as file:
            words = plistlib.load(file)
        for key, text in words.get("en", {}).items():
            print("묻는 창 |", text, "|", words.get("ko", {}).get(key))


def press(x, y, nth=1):
    """옮기고, 누르고, 뗀다. nth: 이어서 몇 번째 누름인지"""
    for what in (5, 1, 2):
        event = mouse(None, what, Pair(x, y), 0)
        mark(event, 1, nth)   # kCGMouseEventClickState
        post(0, event)
        time.sleep(0.08)


def main():
    do = sys.argv[1]
    if do == "panes":
        panes()
        return 0
    if do == "windows":
        for w in screen_windows():
            if w["box"][2] > 40 and w["box"][3] > 40:
                print(json.dumps(w, ensure_ascii=False))
        return 0
    if do == "double":
        w = until(10, lambda: next((w["box"] for w in screen_windows() if w["app"] == sys.argv[2] and w["layer"] == 0 and w["box"][3] > 100), None))
        for nth in (1, 2) if w else ():
            press(w[0] + w[2] / 2, w[1] + w[3] / 2, nth)
        return 0 if w else 1
    if do == "comma":
        for down in (True, False):
            event = key(None, 43, down)
            hold(event, 1 << 20)   # kCGEventFlagMaskCommand
            post(0, event)
            time.sleep(0.08)
        return 0
    pid = int(sys.argv[2])
    if do == "texts":
        for _, role, text in all_of(pid):
            if text:
                print(role, "|", text[:160])
        return 0
    if do == "frame":
        w = until(10, lambda: kids(app_of(pid), "AXWindows"))
        print("%d,%d,%d,%d" % frame(w[0]))
        return 0
    if do == "drawn":
        share = until(float(sys.argv[3]) if len(sys.argv) > 3 else 5, lambda: (lambda n: n if n > .5 else 0)(drawn(pid)))   # 빈 창은 0%, 물방울 없이 글 두 줄만 있는 장도 1% 가 넘는다
        print("그려진 점 %.2f%%" % share)
        return 0 if share else 1
    want, seconds = sys.argv[3], float(sys.argv[4]) if len(sys.argv) > 4 else 15
    if do == "see":
        return 0 if until(seconds, lambda: any(want in text for _, _, text in all_of(pid))) else 1

    def button():
        hits = [(el, text) for el, role, text in all_of(pid) if role in ("AXButton", "AXRadioButton", "AXCheckBox", "AXSwitch") and want in text]
        return min(hits, key=lambda h: len(h[1]))[0] if hits else None
    el = until(seconds, button)
    if not el:
        return 1
    time.sleep(0.4)   # 자리를 잡는 중일 수 있다
    x, y, w, h = frame(el)
    press(x + w / 2, y + h / 2)
    return 0


if __name__ == "__main__":
    sys.exit(main())
