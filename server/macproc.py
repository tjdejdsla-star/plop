# -*- coding: utf-8 -*-
"""이 Mac 의 사정(프로그램 계보, 열린 연결, 남은 램)을 운영체제에 바로 묻는다 (fast5-1223).

말 한마디를 받을 때마다, 화면 상태를 만들 때마다 lsof·ps·vm_stat 를 띄우고 있었다. 한가할 때는 0.1초지만 Mac 이 바쁘면 몇 초씩
걸려서 그동안 답도 화면도 함께 멈췄다. 같은 값을 libproc·sysctl 로 읽으면 1000분의 1초 안팎이고 프로그램을 띄우지 않는다.
macOS 가 아니거나 읽지 못하면 None 을 준다. 부르는 쪽은 그때만 예전처럼 명령을 부른다.
"""
from __future__ import annotations
import ctypes, socket, sys

import oops

_lib = None        # (libproc, libc). 못 쓰는 컴퓨터면 ()
_ALL, _CHILDREN = 1, 6                      # proc_listpids 의 종류
_FDS, _SHORT, _SOCKET = 1, 13, 3            # proc_pidinfo·proc_pidfdinfo 의 종류
_KIND = 64                                  # socket_fdinfo 를 int32 로 볼 때 soi_kind 자리. 그 뒤로 상대 포트(+2), 제 포트(+3), TCP 상태(+22)
LISTEN, ESTABLISHED = 1, 4


class _Fd(ctypes.Structure):
    _fields_ = [("fd", ctypes.c_int32), ("type", ctypes.c_uint32)]


class _Vm(ctypes.Structure):   # vm_statistics64
    _fields_ = ([(n, ctypes.c_uint32) for n in ("free", "active", "inactive", "wire")]
                + [(n, ctypes.c_uint64) for n in ("zero", "react", "pagein", "pageout", "fault", "cow", "lookup", "hit", "purge")]
                + [(n, ctypes.c_uint32) for n in ("purgeable", "speculative")]
                + [(n, ctypes.c_uint64) for n in ("decomp", "comp", "swapin", "swapout")]
                + [(n, ctypes.c_uint32) for n in ("compressor", "throttled", "external", "internal")] + [("total", ctypes.c_uint64)])


class _Swap(ctypes.Structure):
    _fields_ = [("total", ctypes.c_uint64), ("avail", ctypes.c_uint64), ("used", ctypes.c_uint64), ("page", ctypes.c_uint32), ("enc", ctypes.c_int)]


def _libs():
    global _lib
    if _lib is None:
        _lib = ()
        if sys.platform == "darwin":
            with oops.quiet(OSError, AttributeError):
                p, c = ctypes.CDLL("/usr/lib/libproc.dylib"), ctypes.CDLL(None)
                p.proc_pidinfo.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int]
                p.proc_pidfdinfo.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_int]
                p.proc_listpids.argtypes = [ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p, ctypes.c_int]
                p.proc_name.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32]
                c.mach_host_self.restype = ctypes.c_uint32
                _lib = (p, c)
    return _lib


def ok():
    return bool(_libs())


# ------------------------------------------------------------ 프로그램 계보
def _pids(kind, info):
    p = _libs()[0]
    n = p.proc_listpids(kind, info, None, 0)
    if n <= 0:
        return []
    buf = (ctypes.c_int32 * (n // 4 + 64))()
    n = p.proc_listpids(kind, info, buf, ctypes.sizeof(buf))
    return [x for x in buf[:max(0, n // 4)] if x > 0]


def everyone():
    return _pids(_ALL, 0) if ok() else None


def children(pid):
    """바로 아래 것만."""
    return _pids(_CHILDREN, int(pid)) if ok() else None


def parent(pid):
    """윗 프로세스. 이미 끝났거나 모르면 None."""
    if not ok():
        return None
    buf = (ctypes.c_uint32 * 16)()
    return int(buf[1]) if _libs()[0].proc_pidinfo(int(pid), _SHORT, 0, buf, ctypes.sizeof(buf)) >= 8 else None


def below(pid, skip=()):
    """pid 아래에서 돌고 있는 것 모두(pid 자신은 뺌). skip 과 그 아래는 들어가지 않는다."""
    if not ok():
        return None
    out, todo, no = [], [int(pid)], set(skip) | {int(pid)}
    while todo:
        for x in children(todo.pop()):
            if x not in no:
                no.add(x)
                out.append(x)
                todo.append(x)
    return out


def name(pid):
    buf = ctypes.create_string_buffer(256)
    n = _libs()[0].proc_name(int(pid), buf, 256) if ok() else 0
    return buf.raw[:n].decode("utf-8", "replace") if n > 0 else ""


# ------------------------------------------------------------ 열린 연결
def tcp(pid):
    """그 프로그램이 쥔 TCP 연결 [(제 포트, 상대 포트, 상태)]. 남의 프로그램이라 못 보면 빈 목록."""
    p = _libs()[0]
    n = p.proc_pidinfo(int(pid), _FDS, 0, None, 0)
    if n <= 0:
        return []
    fds = (_Fd * (n // 8 + 16))()
    n = p.proc_pidinfo(int(pid), _FDS, 0, fds, ctypes.sizeof(fds))
    out, buf = [], (ctypes.c_int32 * 256)()
    for f in fds[:max(0, n // 8)]:
        if f.type == 2 and p.proc_pidfdinfo(int(pid), f.fd, _SOCKET, buf, ctypes.sizeof(buf)) >= (_KIND + 23) * 4 and buf[_KIND] == 2:
            out.append((socket.ntohs(buf[_KIND + 3] & 0xffff), socket.ntohs(buf[_KIND + 2] & 0xffff), buf[_KIND + 22]))
    return out


def holder(port, to, among):
    """among 가운데 제 포트 port 로 이 컴퓨터의 to 포트에 붙어 있는 것. 없으면 None."""
    return next((x for x in among if any(a == port and b == to and s == ESTABLISHED for a, b, s in tcp(x))), None)


# ------------------------------------------------------------ 램
def _ctl(what, kind=ctypes.c_int):
    v = kind()
    n = ctypes.c_size_t(ctypes.sizeof(v))
    if _libs()[1].sysctlbyname(what, ctypes.byref(v), ctypes.byref(n), None, 0) != 0:
        return None
    return v if issubclass(kind, ctypes.Structure) else v.value


def memory():
    """{"level": 압박 단계, "avail_gb", "total_gb", "swap_gb", "free": 남은 비율(%)}"""
    if not ok():
        return None
    c, v = _libs()[1], _Vm()
    n = ctypes.c_uint32(ctypes.sizeof(v) // 4)
    total, page = _ctl(b"hw.memsize", ctypes.c_uint64), _ctl(b"hw.pagesize", ctypes.c_uint64)
    if not total or not page or c.host_statistics64(c.mach_host_self(), 4, ctypes.byref(v), ctypes.byref(n)) != 0:
        return None
    swap = _ctl(b"vm.swapusage", _Swap)
    return {"level": _ctl(b"kern.memorystatus_vm_pressure_level") or 1, "avail_gb": (v.free + v.inactive + v.purgeable) * page / 2.0 ** 30,
            "total_gb": total / 2.0 ** 30, "swap_gb": swap.used / 2.0 ** 30 if swap else 0.0, "free": _ctl(b"kern.memorystatus_level")}
