#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭 서버. 127.0.0.1 에만 열린다. 표준 라이브러리만 쓴다.

켜기:  python3 server.py        (포트 8787, 쓰는 중이면 다음 번호)
약속:  API.md
"""
from __future__ import annotations
from contextlib import suppress
import oldnames  # names-1222 먼저 깔린 plop 의 옛 이름을 가장 먼저 옮겨 읽는다
import devkit  # runtime-1222 Apple 개발자 도구가 없는 Mac
import oops  # c1-1210
import base64, binascii, collections, contextlib, copy, gzip, hashlib, hmac, html, json, os, re, socket, subprocess, sys, threading, time, unicodedata
from datetime import datetime
from http.server import BaseHTTPRequestHandler
from urllib.parse import urlparse, parse_qs
with oops.quiet():   # watch-1210 멈춤 살피기: kill -USR1 <pid> 하면 모든 스레드의 지금 위치가 server.log 에 남는다 (디버거·비밀번호 창 없이)
    import faulthandler as _fh, signal as _sig
    _fh.register(_sig.SIGUSR1, all_threads=True)

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.modules.setdefault("server", sys.modules[__name__])   # 켠 서버의 이름은 __main__ 이다. 조각이 server 를 부를 때 기록 없는 서버가 하나 더 읽혀 권한 찾기를 가로채지 않게 한다
import workfolders
import request_scope
import super_check
import config, engines, controls, channels, route, notice  # noqa: E402
import aboutme, dropin  # noqa: E402  나를 기억하기, 링크·파일 던지면 알아서
import store as store_mod, usage, worker as worker_mod, autoallow, rules, remember, status, permissions  # noqa: E402
import connectors, cloud  # noqa: E402  v1.13 바깥 연결
import card as card_mod  # noqa: E402  알림 카드·오늘 자료 모양
import access_guard  # noqa: E402  보안 1130: 터널로 온 요청의 Cloudflare 로그인 증표를 직접 확인
import localweb  # noqa: E402  bind-1222 켤 때 DNS 를 기다리지 않는 웹 서버
import localpeer  # noqa: E402  12-18 맡긴 일 안에서 권한·허락·키·터미널 바꾸기 막기
import hooks, plugins  # noqa: E402  조각이 끼어드는 자리, 붙는 조각 목록
import feed  # noqa: E402  열린 화면마다 보낼 것의 줄(/events)
import sendgate  # noqa: E402  sendgate-1217 Super 도 메일·메신저로 보내기는 카드
import plopdelivery  # noqa: E402,F401  notif-1217 뒤처리 일 표시(notifkey.AFTERCARE)를 켤 때 알림
import permmode  # noqa: E402  perm-1210 권한 단계 하나 (Basic·Manual·Auto·Super, 입력창·줄·프로젝트·AI 마다)
import html as html_mod, shutil, shutil as _sh, signal, tempfile, traceback as _tb
import chromegate, listen, outgate, talkretry
import lastask  # noqa: E402  super-end-1225 Super 는 하는 동안 묻지 않고 끝에 한 번만


def _perm_lookup(jid):
    """perm-1210 일 → 부탁(entry)·줄·프로젝트·AI. permmode 가 줄·프로젝트마다 정한 단계를 찾을 때 쓴다."""
    out = {}
    with oops.quiet():
        r = STORE.q("SELECT j.entry_id, j.topic, j.engine, e.src, k.v AS request_level, c.v AS capped FROM jobs j LEFT JOIN entries e ON e.id=j.entry_id LEFT JOIN kv k ON k.k='reqperm:entry:'||j.entry_id LEFT JOIN kv c ON c.k='reqcap:entry:'||j.entry_id WHERE j.id=?", (int(jid),))
        if r:
            out = {"entry": r[0]["entry_id"], "project": r[0]["topic"], "engine": r[0]["engine"], "src": r[0]["src"], "capped": r[0]["capped"]}   # src: 바깥 통로면 Basic 까지(대조 317)
        if r and r[0]["request_level"]:
            out["request_level"] = json.loads(r[0]["request_level"])
        t = STORE.q("SELECT i.thread, t.project FROM thread_items i LEFT JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=?", (int(jid),))
        if t:
            out["thread"] = t[0]["thread"]
            if t[0]["project"]:
                out["project"] = t[0]["project"]
    return out


permmode.LOOKUP = _perm_lookup
try:
    import keylend  # noqa: E402  vault-1210 키 빌려주기(일 AI 에게 가짜 표, 문에서 진짜 키로 바꿔 끼움)
except Exception:
    keylend = None
try:
    import superpower  # noqa: E402  super-1210 슈퍼권한 모드 → perm-1210 울트라(무엇이든 허용, 사본·기록)
except Exception:
    superpower = None
try:
    import review  # noqa: E402  perm-1210 오토 단계의 검토 AI
except Exception:
    review = None
try:
    import find, sessions  # noqa: E402  찾기와 세션 현황 (v1.12). 파일이 없으면 그 기능만 빠진다
except ImportError:
    find = sessions = None

VERSION = "1.21.0"  # 무엇이 바뀌었는지는 CHANGELOG.md
AGENT_ID = re.compile(r"^[A-Za-z0-9_-]{1,40}$")
DATA = os.environ.get("PLOP_DATA") or os.path.join(HERE, "data")
FIX_TOOLS = ("Edit", "Write", "MultiEdit", "NotebookEdit")
FIX_NOTE = "이 일에서 허락한 플롭 고치기"
MAX_BODY = 64 * 1024


class _BodyReader:
    """polish4-1210: 요청 하나의 몸통(Content-Length)만큼만 내주는 읽개. 남은 양은 left."""
    def __init__(self, f, n):
        self.f, self.left = f, n

    def read(self, k=-1):
        if self.left <= 0:
            return b""
        k = self.left if k is None or k < 0 else min(k, self.left)
        b = self.f.read(k)
        self.left -= len(b)
        if not b:
            self.left = 0
        return b

    def readline(self, k=-1):
        if self.left <= 0:
            return b""
        k = self.left if k is None or k < 0 else min(k, self.left)
        b = self.f.readline(k)
        self.left -= len(b)
        if not b:
            self.left = 0
        return b

    def __getattr__(self, name):
        return getattr(self.f, name)
MAX_UPLOAD = 100 * 1024 * 1024  # /capture 에 사진·음성·영상을 실어 보낼 때 (base64 라 원래보다 1.33배). 바깥 연결(cloudflared)이 한 요청 100MB 까지
MAX_FILE = 70 * 1024 * 1024    # 한 번에 실어 보내는 파일 하나. 더 큰 것은 나눠 올린다(anyfile.py, POST /upload)
MAX_VIDEO = 70 * 1024 * 1024   # 대화에서 재생할 영상 한 개
VIDEO_TYPES = {"video/mp4": ("영상", ".mp4"), "video/quicktime": ("영상", ".mov"), "video/x-m4v": ("영상", ".m4v")}
VIDEOSHOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "videoshot.swift")
MAX_FILES = 10   # v1.12: 6 → 10 ("최근 스크린샷 10장"을 앱이 함께 보낼 수 있게)
ATT_TYPES = {"image/jpeg": ("사진", ".jpg"), "image/png": ("사진", ".png"), "image/webp": ("사진", ".webp"), "image/gif": ("사진", ".gif"),
             "audio/webm": ("음성", ".webm"), "audio/mp4": ("음성", ".m4a"), "audio/x-m4a": ("음성", ".m4a"), "audio/m4a": ("음성", ".m4a"),
             "audio/aac": ("음성", ".aac"), "audio/mpeg": ("음성", ".mp3"), "audio/wav": ("음성", ".wav"), "audio/x-wav": ("음성", ".wav"),
             "audio/ogg": ("음성", ".ogg")}
ATT_MARK = "\n\n[첨부]\n"  # worker.py 도 이 표시로 첨부 부분을 찾는다


RID = re.compile(r"^[A-Za-z0-9_-]{8,64}$")


def capture_digest(body):
    """입력 순서에 무관한 JSON 지문. 첨부 순서는 보존하고 큰 base64는 묶어 복사하지 않는다."""
    if isinstance(body.get("files"), list):
        files = []
        for file in body["files"]:
            if isinstance(file, dict) and isinstance(file.get("data"), str):
                raw = file["data"]
                sha = hashlib.sha256()
                for offset in range(0, len(raw), 65536):
                    sha.update(raw[offset:offset + 65536].encode("utf-8", "surrogatepass"))
                file = dict(file, data=sha.hexdigest())
            files.append(file)
        body = dict(body, files=files)
    return hashlib.sha256(json.dumps(body, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


class SentOnce:
    """번호별 진행 중 요청은 기다리고, 끝난 응답은 같은 자료 파일을 다시 열어도 돌려준다."""

    def __init__(self, keep=300, wait=60, store=None):
        self.keep, self.wait, self.lock = keep, wait, threading.Lock()
        self.pending, self.finished = {}, {}
        self.store = store
        if store is not None:
            store.x("CREATE TABLE IF NOT EXISTS capture_receipts(rid TEXT PRIMARY KEY, digest TEXT NOT NULL, reply TEXT)")
            # 서버 잠금 획득 뒤에만 연다. 실행 도중 종료된 건은 임의로 다시 실행하지 않는다.
            store.x("UPDATE capture_receipts SET reply='null' WHERE reply IS NULL")
            self._trim()
            for row in store.q("SELECT rid, digest, reply FROM capture_receipts ORDER BY rowid"):
                try:
                    reply = json.loads(row["reply"])
                except (TypeError, ValueError, RecursionError):
                    reply = None
                self.finished[row["rid"]] = (row["digest"], reply if isinstance(reply, dict) else None)

    def _trim(self):
        self.store.x("DELETE FROM capture_receipts WHERE rowid IN (SELECT rowid FROM capture_receipts "
                     "WHERE reply IS NOT NULL ORDER BY rowid DESC LIMIT -1 OFFSET ?)", (self.keep,))

    @staticmethod
    def _check(stored, digest):
        if stored != digest:
            raise Bad(409, "같은 보내기 번호로 다른 내용이 왔어요. 앞서 보낸 내용을 확인해 주세요.")

    def begin(self, rid, digest):
        with self.lock:
            if rid in self.finished:
                previous, result = self.finished[rid]
                self._check(previous, digest)
                if result is None:
                    raise Bad(409, "접수 도중 연결이 끊겼어요. 대화나 맡긴 일에서 먼저 확인해 주세요.")
                return copy.deepcopy(result)
            got = self.pending.get(rid)
            if got is None:
                if self.store is not None:
                    self.store.x("INSERT INTO capture_receipts(rid,digest) VALUES(?,?)", (rid, digest))
                self.pending[rid] = (digest, threading.Event(), [])
                return None
            self._check(got[0], digest)
        if not got[1].wait(self.wait) or not got[2]:
            raise Bad(409, "앞서 보낸 결과를 확인하고 있어요. 잠시 뒤 목록을 확인해 주세요.")
        return copy.deepcopy(got[2][0])

    def done(self, rid, out):
        with self.lock:
            digest, event, replies = self.pending[rid]
            result = None
            try:
                result = copy.deepcopy(out)
                if self.store is not None:
                    # 완료 순으로 보관한다. 아직 실행 중인 다른 요청은 비우지 않는다.
                    self.store.x("INSERT OR REPLACE INTO capture_receipts(rid,digest,reply) VALUES(?,?,?)",
                                 (rid, digest, json.dumps(result, ensure_ascii=False)))
                    self._trim()
            finally:
                # 디스크 쓰기에 실패해도 기다리는 요청을 깨우고 같은 프로세스에서 다시 실행하지 않는다.
                self.finished[rid] = (digest, result)
                while len(self.finished) > self.keep:
                    self.finished.pop(next(iter(self.finished)))
                self.pending.pop(rid)
                if result is not None:
                    replies.append(result)
                event.set()

    def run(self, rid, body, receive):
        if not isinstance(rid, str) or not RID.fullmatch(rid):
            return receive()
        seen = self.begin(rid, capture_digest(body))
        if seen is not None:
            return seen
        try:
            out = receive()
        except Bad:
            # 입력 거절은 고친 뒤 같은 번호로 다시 보낼 수 있다.
            with self.lock:
                _, event, _ = self.pending.pop(rid)
                event.set()
                if self.store is not None:
                    self.store.x("DELETE FROM capture_receipts WHERE rid=?", (rid,))
            raise
        except BaseException:
            self.done(rid, None)
            raise
        self.done(rid, out)
        return out


SENT = SentOnce()


def doc_of(f, name):
    """아는 문서면 ("문서", 확장자). 종류와 이름이 어긋나면(text/plain 으로 온 .py) 이름을 믿고 anyfile 에 맡긴다."""
    import anyfile
    kind = dropin.doc_kind(f)
    return kind if kind and anyfile.ext_of(name) in ("", kind[1]) else None


def save_files(files, work_dir):
    """첨부(무엇이든)를 _AI작업실/첨부/날짜/ 에 저장하고, AI 에게 줄 [첨부] 글 덩어리를 돌려준다.
    파일 이름은 받은 이름을 쓰지 않고 서버가 정한다. 내용은 로그에 남기지 않는다."""
    if not isinstance(files, list) or not files:
        return ""
    import anyfile
    if len(files) > MAX_FILES:
        raise Bad(400, "첨부는 한 번에 %d개까지예요." % MAX_FILES)
    got = []
    for f in files:  # 모두 확인한 뒤에 쓴다 (하나라도 틀리면 아무것도 남기지 않음)
        if not isinstance(f, dict):
            raise Bad(400, "첨부 형식이 맞지 않아요.")
        typ = str(f.get("type") or "").split(";")[0].strip().lower()
        up = None
        if f.get("up"):   # 나눠 올려 둔 큰 파일
            up, name, typ0 = anyfile.claim(f, Bad)
            f, typ = dict(f, name=name, type=typ0), typ0.split(";")[0].strip().lower()
        name = anyfile.clean(f.get("name"))
        # 사진·영상·음성·문서로 아는 것은 그대로, 나머지는 무엇이든 받아 anyfile 이 살핀다
        kind = ATT_TYPES.get(typ) or VIDEO_TYPES.get(typ) or doc_of(f, name) or ("파일", anyfile.ext_of(name, typ))
        raw = b""
        if not up:
            try:
                raw = base64.b64decode(str(f.get("data") or ""), validate=True)
            except (ValueError, binascii.Error):
                raise Bad(400, "첨부 파일을 읽지 못했어요.")
            if not raw:
                raise Bad(400, "첨부 파일이 비어 있어요.")
            if len(raw) > MAX_FILE:
                raise Bad(413, "이 화면에서는 파일 하나를 70MB까지 보낼 수 있어요. 더 큰 파일은 plop 을 새로 고친 뒤 다시 붙여 주세요.")
        tr = f.get("transcript")
        got.append((kind, up or raw, " ".join(tr.split()) if isinstance(tr, str) else "", name))
    folder = os.path.join(work_dir, config.workshop(), "첨부", time.strftime("%Y-%m-%d"))
    os.makedirs(folder, exist_ok=True)
    stamp, lines = time.strftime("%H%M%S"), []
    for n, (kind, raw, tr, name) in enumerate(got, 1):
        p = os.path.join(folder, "%s-%d%s" % (stamp, n, kind[1]))
        k = 2
        # 예전 영상은 원본이 없어도 같은 번호의 기록과 장면이 남아 있다.
        while os.path.exists(p) or (kind[0] == "영상" and any(
                os.path.exists(os.path.splitext(p)[0] + suffix)
                for suffix in ("-영상기록.md", "-장면-1.jpg", ".mp4", ".mov", ".m4v"))):
            p = os.path.join(folder, "%s-%d-%d%s" % (stamp, n, k, kind[1]))
            k += 1
        if isinstance(raw, str):
            anyfile.place(raw, p)
        else:
            with open(p, "wb") as fh:
                fh.write(raw)
        kind, more = kind[0], ""
        if kind == "영상":
            try:
                lines.append(video_record(p, os.path.getsize(p)))
                continue
            except Bad:   # 이 Mac 이 장면을 뽑지 못하는 영상도 파일로는 받는다
                kind = "파일"
        if kind == "파일":
            kind, p, more = anyfile.settle(p, name, "")
        elif kind == "음성":
            tr = tr or listen.text(p, wait=60)   # 화면이 못 받아쓴 녹음은 이 Mac 이 받아쓴다
            more = "\n  받아쓴 글: " + (tr or "없음 (화면에서 받아쓰지 못했다. 들을 수 있으면 그 파일을 직접 듣고, 들을 수 없으면 듣지 못했다고 솔직히 말한다)")
        elif kind == "문서":
            more = dropin.doc_line(p)   # 글만 뽑아 옆에 .txt 로 둔다
        lines.append("- %s: %s%s" % (kind, p, more) + ("\n  보낸 이름: " + name if name and kind != "사진" else ""))
    return ATT_MARK + "\n".join(lines) + "\n(사진은 Read 도구로 그 파일을 열어 내용을 직접 보고 처리한다.)"


def video_record(p, size):
    """읽을 수 있는 영상은 재생용으로 보관하고 장면과 기록을 같은 번호로 묶는다."""
    base = os.path.splitext(p)[0]
    info = {}
    try:
        cmd = devkit.swift("plop-videoshot", VIDEOSHOT)
        out = subprocess.run(cmd + [p, base + "-장면", "4"], capture_output=True, text=True, timeout=180).stdout if cmd else ""
        info = json.loads(out.strip().splitlines()[-1]) if out.strip() else {}
    except (OSError, subprocess.SubprocessError, ValueError):
        info = {}
    shots = [s for s in info.get("shots") or [] if os.path.isfile(s)]
    if not shots:
        raise Bad(415, "이 영상은 열지 못했어요. mp4·mov 영상인지 확인해 주세요.")
    rec = base + "-영상기록.md"
    said = listen.text(p, wait=60) if info.get("sound") else ""
    sec = float(info.get("seconds") or 0)
    with open(rec, "w", encoding="utf-8") as fh:
        fh.write("# 받은 영상 기록\n\n"
                 "- 받은 때: %s\n- 재생 파일: %s (%.1fMB)\n- 길이: %d분 %d초\n- 화면: %s×%s\n- 찍은 때: %s\n- 소리: %s\n- 장면:\n%s\n\n"
                 "## 내용\n(비어 있으면 위 장면 그림을 Read 로 보고 판단한다)\n"
                 % (time.strftime("%Y-%m-%d %H:%M"), os.path.basename(p), size / 1048576, sec // 60, sec % 60,
                    info.get("width"), info.get("height"), info.get("made") or "모름", ("있음" if said else "있음 (말은 받아쓰지 못함)") if info.get("sound") else "없음",
                    "\n".join("  - " + s for s in shots)) + ("\n## 말소리 (이 Mac 이 받아쓴 것. 낱말이 조금 틀릴 수 있다)\n" + said + "\n" if said else ""))
    return ("- 영상 기록 %s\n  장면 %d장: %s\n"
            "  장면을 Read 로 보고, 기록 파일에 받아쓴 말소리가 있으면 함께 읽어 무슨 영상인지 판단해 답한다. 파일을 고칠 수 있는 일이면 기록 파일의 '## 내용' 아래에 두세 줄 적는다(못 고치면 그 말은 하지 않는다)."
            ) % (rec, len(shots), ", ".join(shots))

STORE = None
WORKER = None
CLIENTS = set()
CLIENTS_LOCK = threading.Lock()
_dirty = threading.Event()


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


def allowed_hosts():
    hosts = {"127.0.0.1", "localhost", "[::1]"}
    with suppress(OSError):
        with open(os.path.join(DATA, "hosts.txt"), encoding="utf-8") as f:
            hosts |= {l.strip().lower() for l in f if l.strip() and not l.startswith("#")}
    return hosts


_TF = {"m": None, "v": ""}


def _testflight_build():
    """원본과 독립 배포 사본에서 전송에 성공한 판 중 최신 번호를 쓴다."""
    return max((_original_testflight_build(), plopdelivery.uploaded()), key=lambda v: int(v or 0))


def _original_testflight_build():
    """tf-1211: 앱 원본의 build/tf/testflight-결과.txt 에서 마지막으로 잘 올린 빌드 번호. 올리기가 실패했으면 빈 글."""
    try:
        p = os.path.join(config.app_src_path(), "build", "tf", "testflight-결과.txt")
        m = os.path.getmtime(p)
    except (OSError, AttributeError):
        return ""
    if _TF["m"] != m:
        try:
            with open(p, encoding="utf-8") as f:
                t = f.read(4000)
        except OSError:
            t = ""
        g = re.search(r"빌드\s+(\d{8,14})", t)
        _TF.update(m=m, v=g.group(1) if g and "올렸어요" in t else "")
    return _TF["v"]


def _from_job(self):
    """이 연결을 연 프로세스가 맡긴 일인가. 연결마다 한 번만 본다(같은 연결은 같은 프로세스)."""
    if not hasattr(self, "_fj"):
        self._fj = localpeer.from_job(self.client_address, self.server.server_address[1], _term_pids())
    return self._fj


def _term_pids():
    """사용자가 연 plop 터미널의 셸 번호. 그 아래에서 보낸 요청은 사람이 보낸 것으로 본다(localpeer)."""
    t = sys.modules.get("term")
    return [x.pid for x in list(getattr(t, "TERMS", {}).values()) if getattr(x, "alive", False) and x.pid] if t else []


def shortcut_key():
    with oops.quiet():   # vault-1210: 키 보관소로 옮겼으면 거기서(옛 파일은 지워도 됨)
        import keybox
        v = keybox.get("shortcut.key")
        if v:
            return v.strip()
    try:
        with open(os.path.join(DATA, "shortcut.key"), encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        return None


def broadcaster():
    """상태가 바뀌면 열려 있는 화면 모두에 보낸다. 보는 화면이 없으면 만들지 않고, 몰려오는 바뀜은 묶는다."""
    while True:
        _dirty.wait()
        time.sleep(0.03)
        _dirty.clear()
        if not CLIENTS:
            continue
        t = time.monotonic()
        try:
            now = feed.State(full_state(), at=t)
        except Exception as e:
            oops.note(e)
            continue
        push("state", now)
        took = time.monotonic() - t
        time.sleep(min(0.3, max(0.05, took * 1.5)))   # 일이 몰릴 때 상태 만들기가 다른 일의 자리를 다 쓰지 않게. 답의 첫 글자도 이만큼 늦어지니 길지 않게


ROUTED = collections.deque(maxlen=20)   # 방금 알린 말의 갈 곳 (때, 글). 저장하지 않는 소식이라 끊겨 있던 화면은 이것으로 받는다


def push(event, data):
    with CLIENTS_LOCK:
        if event == "route":
            ROUTED.append((time.monotonic(), data))
        for q in list(CLIENTS):
            q.put(event, data)


_LINK_OK = {"screen": re.compile(r"^https://[A-Za-z0-9.-]+(:\d+)?(/[^\s\"'<>]*)?$"),
            "vnc": re.compile(r"^vnc://[A-Za-z0-9.-]+(:\d+)?$")}


def plop_links():
    """설정 파일의 links 에서 화면에 내려 줄 주소만 고른다 (v1.7.1).
    screen 은 https:// 만, vnc 는 vnc://호스트[:포트] 만. 없으면 None."""
    try:
        raw = config.get().get("links")
    except Exception:
        raw = None
    out = {}
    if isinstance(raw, dict):
        for k, rx in _LINK_OK.items():
            v = raw.get(k)
            if isinstance(v, str) and len(v) <= 200 and rx.match(v):
                out[k] = v
    return out or None


def plop_services():
    """설정 services: 설정 화면 '내 서비스'에 바로 가기로 보일 내 주소 [{label, url, note?, mac?}]. mac 이면 그 Mac 화면에서만 열림."""
    out = []
    for s in config.get().get("services") or []:
        if isinstance(s, dict) and s.get("label") and re.match(r"^https?://\S{1,200}$", str(s.get("url") or "")):
            out.append({"label": str(s["label"])[:30], "url": s["url"], "note": str(s.get("note") or "")[:60], "mac": s.get("mac") is True})
    return out[:12]


def current_port():
    """지금 이 서버가 연 포트 (data/port)."""
    with open(os.path.join(DATA, "port")) as f:
        return int(f.read())


HOOKS = hooks.known("server", hooks.table(("full_state",)))   # hooks.post(server, "full_state", fn)


def full_state():
    """화면에 보내는 state. 조각이 붙인 다듬기(hooks)까지 거친 것."""
    with glance():
        out = _full_state_core()
        if HOOKS["full_state"]["post"]:
            out = hooks.run_post(HOOKS, "full_state", out)
    return out


def _file_card(jid, f):
    """결과 파일 한 칸. 한글 문서면 그 자리에서 보여 줄 쪽 그림의 주소(preview)도."""
    card = {"url": "/jobs/%s/file" % jid, "kind": f[1], "name": os.path.basename(f[0])}
    with oops.quiet():
        import docview
        docview.tag(card)
    return card


def _full_state_core():
    """화면에 보내는 state. GET /state 와 /events 흐름이 똑같이 씀 (v1.6.2).
    끝난 일에 보여 줄 수 있는 결과 파일이 있으면 file 과 thumb 을 붙인다."""
    out = STORE.state()
    try:
        shots = H._shots([d.get("id") for d in out.get("done") or []])
    except Exception:
        shots = {}
    for d in out.get("done") or []:
        try:
            f = (H._result_file(d.get("path")) or H._media_file(d.get("path"))) if d.get("id") else None
        except Exception:
            f = None
        if f:
            d["file"] = _file_card(d["id"], f)
            if f[1] == "audio" and os.path.splitext(f[0])[1].lower() in (".caf", ".aiff", ".aif"):
                d["file"]["play_url"] = "/jobs/%s/file?play=1" % d["id"]
            if f[1] != "audio":
                d["thumb"] = "/done/%s/thumb" % d["id"]
        with oops.quiet():
            if d.get("id") and H._explain_file(d.get("path")):
                d["explain"] = "/done/%s/explain" % d["id"]   # plopfix-86: 결과를 그림으로도 설명
        pairs = shots.get(d.get("id"))
        if pairs:   # plopfix-341: 고친 앱의 전후 실제 화면. 설명 그림 자리(explain)에는 전후를 한 장에 붙인 그림을 넣어 앱을 새로 넣지 않아도 보이게 한다
            d["shots"] = H._shots_public(d["id"], pairs)
            if d.get("explain"):
                d["diagram"] = d["explain"]
            d["explain"] = "/done/%s/shots" % d["id"]
            d["thumb"] = "/done/%s/thumb" % d["id"]
            if (d.get("file") or {}).get("kind") == "text":
                # shortcut: 지금 아이폰 앱은 글 결과(.md)가 있으면 그림 대신 글을 먼저 보인다. 이름에서 .md 를 떼면 그림이 보인다. 앱이 shots 를 읽게 되면 이 줄을 지운다
                d["file"]["name"] = os.path.splitext(d["file"]["name"])[0]
    links = plop_links()
    if links:
        out["links"] = links
    mine = plop_services()
    if mine:
        out["services"] = mine
    out["me"] = aboutme.brief(STORE)   # 기억해 둔 것의 수 (목록은 GET /me)
    with oops.quiet():
        import notifseen
        out["notif_seen"] = notifseen.get(STORE)   # 12-03 통합 알림 읽음(at·asks), 아이폰·맥이 같이 씀
    with oops.quiet():
        out["report_level"] = outgate.level()   # 1.15.1 보고 수준 easy·mid·pro (화면이 위치·AI 말을 보일지 정함)
    with oops.quiet():
        ss = sessions_state()
        if ss:
            out["sessions"] = ss   # 이 컴퓨터에 열려 있는 AI 세션 (v1.12)
    with oops.quiet():   # v1.13 바깥 연결: 클라우드 작업은 세션 현황 옆에 따로 (이 Mac 의 세션과 섞지 않는다)
        out["connectors"] = [{k: i[k] for k in ("kind", "label", "state")} for i in connectors.status()["items"]]
        c = cloud.summary()
        if c["at"]:
            out["cloud"] = dict({k: c[k] for k in ("total", "busy", "wait", "idle", "at", "age", "stale", "line")}, items=c["items"][:20])
    return out


# ---- 세션 현황과 메모리 알림 (v1.12). AI 를 쓰지 않는다. 아무것도 끄지 않고 알리기만 한다.
_LOW = {"n": 0, "on": False, "since": 0, "text": ""}


def _sess_conf():
    c = config.get().get("sessions")
    return c if isinstance(c, dict) else {}


def sessions_state(fresh=False):
    """state.sessions: {"total","busy","wait","idle","mem_free"?,"line","items":[…],"low"?:{"text","since"}}. 꺼 두었으면 None."""
    if sessions is None or _sess_conf().get("show", True) is False:
        return None
    s = sessions.summary(fresh=fresh)
    out = {k: s[k] for k in ("total", "busy", "wait", "idle")}
    if s.get("mem_free") is not None:
        out["mem_free"] = s["mem_free"]
    line = "세션 %d개" % s["total"] if s["total"] else "열려 있는 세션 없음"
    if s["busy"]:
        line += " · 일하는 중 %d개" % s["busy"]
    if s["wait"]:
        line += " · 내 차례 %d개" % s["wait"]
    out["line"] = line
    out["items"] = s["items"][:30]
    if _LOW["on"]:
        out["low"] = {"text": _LOW["text"], "since": time.strftime("%H:%M", time.localtime(_LOW["since"]))}
    return out


def _mem_watch(s):
    """메모리가 두 번 잇달아 모자라면 '지금' 화면의 세션 줄에 알리고(state.sessions.low), 세 시간에 한 번은 대화에도 적는다."""
    conf = _sess_conf()
    if conf.get("alert", True) is False:
        return
    ram = None
    with oops.quiet():
        ram = WORKER.ram_state() if WORKER else None   # 램 문지기(v1.11.4)가 모자란다고 보면 그것을 따른다
    pct = s.get("mem_free")
    try:
        thr = float(conf.get("low_mem", 8))
    except (TypeError, ValueError):
        thr = 8.0
    low = bool(ram) or (pct is not None and pct <= thr)
    if not low:
        _LOW["n"] = 0
        if _LOW["on"]:
            _LOW.update(on=False, text="")
            _dirty.set()
        return
    _LOW["n"] += 1
    if _LOW["n"] < 2 or _LOW["on"]:
        return
    idle = sorted([x for x in s["items"] if x["state"] == "idle"], key=lambda x: -(x["moved"] or 0))
    left = ("남은 램 %.1fGB" % ram["avail_gb"]) if ram and ram.get("avail_gb") is not None else (("남은 메모리 %d%%" % pct) if pct is not None else "")
    text = "Mac 메모리가 모자라요" + ((" (%s)" % left) if left else "") + "."
    _LOW.update(on=True, since=time.time(), text=text)
    _dirty.set()
    now = time.time()
    try:
        gap = float(conf.get("alert_gap_min", 180)) * 60
    except (TypeError, ValueError):
        gap = 10800
    if now - float(STORE.get("mem_alert_at") or 0) < gap:
        return
    STORE.set("mem_alert_at", now)
    msg = text
    if s["total"]:
        msg += " 열려 있는 AI 세션 %d개 가운데 %d개가 쉬고 있어요." % (s["total"], len(idle))
    if idle:
        msg += " 가장 오래 쉰 것: " + ", ".join("%s(%s)" % (x["name"][:24], sessions._ago(x["moved"])) for x in idle[:3]) + "."
        msg += " 안 쓰는 세션을 Mac 에서 닫으면 여유가 생겨요."
    msg += " plop 은 아무것도 끄지 않아요."
    STORE.add_talk("hub", msg, extra={"sessions": {"low": True, "idle": [{"id": x["id"], "name": x["name"], "where": x["where"], "moved": x["moved"]} for x in idle[:5]]}})
    STORE.changed()
    with oops.quiet():
        STORE.notify("alert", "Mac 메모리가 모자라요", msg, {"sessions": True, "level": 3, "open": "talk", "nid": "mem"})


def session_watcher(every=10):
    """세션이 생기거나 끝나거나 상태가 바뀌면 화면에 알린다."""
    last = None
    while True:
        time.sleep(every)
        try:
            if sessions is None or _sess_conf().get("show", True) is False:
                continue
            s = sessions.summary()
            sig = (s["total"], s["busy"], s["wait"], tuple((x["id"], x["state"]) for x in s["items"]))
            if sig != last:
                last = sig
                _dirty.set()
            _mem_watch(s)
        except Exception as e:
            sys.stderr.write("[plop] session watch error %s\n" % type(e).__name__)


_PATHS = (None, {}, [])      # 주소 찾기 표 (ROUTES 가 바뀌면 다시 만든다)
_PLAIN = re.compile(r"(?:[\w/\-]|\\\.)*")


def find_route(method, path):
    """ROUTES 의 앞에서부터 처음 맞는 것. 400개 가까운 정규식을 부탁마다 처음부터 맞춰 보던 것을,
    글자 그대로인 주소는 사전에서, 나머지는 앞머리가 같은 것만 맞춰 본다(고르는 차례는 그대로)."""
    global _PATHS
    sig = tuple(map(id, ROUTES))
    if sig != _PATHS[0]:
        plain, rest = {}, []
        for i, r in enumerate(ROUTES):
            head = _PLAIN.match(r[0]).group(0)
            if head == r[0]:
                plain.setdefault(head.replace("\\.", "."), []).append((i, r[1], r[2]))
            else:
                flat = r[0]
                while "(" in flat and re.search(r"\([^()]*\)", flat):
                    flat = re.sub(r"\([^()]*\)", "", flat)
                if "|" in flat or r[0][len(head):len(head) + 1] in ("?", "*", "{"):   # 갈래가 있거나 바로 앞 글자가 없어도 되는 꼴: 앞머리로 거르지 않는다
                    head = ""
                rest.append((i, head.replace("\\.", "."), re.compile("^" + r[0] + "$"), r[1], r[2]))
        _PATHS = (sig, plain, rest)
    _, plain, rest = _PATHS
    ok = (method, "GET") if method == "HEAD" else (method,)
    first = next((x for x in plain.get(path, ()) if x[1] in ok), None)
    for i, head, rx, m, f in rest:
        if first and i > first[0]:
            break
        if m in ok and path.startswith(head):
            mt = rx.match(path)
            if mt:
                return f, mt.groups()
    return (first[2], ()) if first else (None, ())


# 목록을 꾸미는 동안(full_state)에는 결과 파일이 있는지 몇 초에 한 번만 본다. 상태 하나에 파일을 300번 확인하던 것.
# 파일을 내줄 때는 늘 새로 확인한다(이 표를 보지 않는다).
_GLANCE = threading.local()
_LOOKED = {}
LOOK_KEEP, LOOK_AGAIN = 15, 2     # 있던 파일은 15초, 없던 파일은 2초 뒤 다시 본다


@contextlib.contextmanager
def glance():
    was = getattr(_GLANCE, "on", False)
    _GLANCE.on = True
    try:
        yield
    finally:
        _GLANCE.on = was


def _glanced(what, look):
    """목록을 꾸미는 중이면 조금 전에 본 것을 다시 쓴다."""
    if not getattr(_GLANCE, "on", False):
        return look()
    now = time.monotonic()
    hit = _LOOKED.get(what)
    if hit and now < hit[0]:
        return hit[1]
    got = look()
    if len(_LOOKED) > 4000:
        _LOOKED.clear()
    _LOOKED[what] = (now + (LOOK_KEEP if got else LOOK_AGAIN), got)
    return got


def _goes_out(aid):
    """turn-1223 이 Mac 밖으로 보내는 확인인가. 한꺼번에 허용하지 않고 하나씩 5초 동안 취소할 수 있게 한다."""
    with oops.quiet():
        import plainask
        a = STORE.ask(aid) or {}
        return bool((plainask.of_row(a, json.loads(a.get("more") or "{}")) or {}).get("out"))
    return False


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    # 쉬는 keep-alive 연결이 스레드·파일 번호를 영영 붙잡지 않게(12-17 점검 높음 9). SSE 는 25초마다 쓰니 안 끊긴다.
    timeout = 75
    server_version = "plop/" + VERSION

    def log_message(self, fmt, *args):  # 받은 글 내용은 로그에 남기지 않는다 (주소와 결과 번호만)
        if os.environ.get("PLOP_LOG"):
            sys.stderr.write("[plop] %s %s\n" % (self.command, self.path.split("?")[0]))

    # ---- 공통
    def end_headers(self):
        self.send_header("X-Frame-Options", "SAMEORIGIN")   # 다른 웹 페이지가 plop 화면을 제 안에 겹쳐 놓고 누르게 하지 못한다
        super().end_headers()

    def send_json(self, obj, code=200):
        body = json.dumps(obj, ensure_ascii=False).encode("utf-8")
        packed = len(body) > 4000 and self.via_tunnel() and "gzip" in (self.headers.get("Accept-Encoding") or "")
        if packed:   # 집 인터넷의 올리는 길이 좁다. 같은 Mac 안에서는 줄이지 않는다
            body = gzip.compress(body, 5)
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        if packed:
            self.send_header("Content-Encoding", "gzip")
            self.send_header("Vary", "Accept-Encoding")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        for name in oldnames.API:
            self.send_header(name, "1")
        if getattr(self, "_close_hdr", False):
            self.send_header("Connection", "close")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def fail(self, code, msg):
        self.close_connection = True
        self._close_hdr = True   # polish4-1210: 닫는다고 알려야 앱·웹이 같은 연결에 다음 요청을 보내다 끊기지 않는다
        try:
            self.send_json({"ok": False, "error": msg}, code)
        finally:
            self._close_hdr = False

    def via_tunnel(self):
        return bool(self.headers.get("Cf-Connecting-Ip") or self.headers.get("X-Forwarded-For") or self.headers.get("Cf-Ray"))

    def guard(self, write):
        host = (self.headers.get("Host") or "").lower()
        name = re.sub(r":\d+$", "", host)
        if name not in allowed_hosts():
            raise Bad(403, "허용되지 않은 주소로 들어왔어요.")
        if self.via_tunnel() and not access_guard.gate(self.headers, self.command, self.path):
            raise Bad(403, "로그인 확인이 안 됐어요. 다시 로그인해 주세요.")   # 보안 1130 (기본은 기록만, config access.mode)
        if write:
            origin = self.headers.get("Origin")
            if origin and urlparse(origin).netloc.lower() != host:
                raise Bad(403, "다른 사이트에서 보낸 요청은 받지 않아요.")
            ctype = (self.headers.get("Content-Type") or "").split(";")[0].strip().lower()
            if ctype != "application/json":
                raise Bad(415, "Content-Type 은 application/json 이어야 해요.")

    def guard_internal(self):
        if self.via_tunnel() or self.client_address[0] not in ("127.0.0.1", "::1"):
            raise Bad(403, "안쪽 통로는 Mac 안에서만 쓸 수 있어요.")

    def body(self, limit=MAX_BODY):
        if getattr(self, "_body_for", None) is self.headers:   # jobctl-1211: 같은 요청이면 읽어 둔 것
            return dict(self._body_got)
        n = int(self.headers.get("Content-Length") or 0)
        if n > limit:
            raise Bad(413, "글이 너무 길어요.")
        raw = self.rfile.read(n) if n else b"{}"
        try:
            d = json.loads(raw.decode("utf-8") or "{}")
        except ValueError:
            raise Bad(400, "JSON 형식이 아니에요.")
        if not isinstance(d, dict):
            raise Bad(400, "JSON 객체여야 해요.")
        self._body_for, self._body_got = self.headers, dict(d)
        return d

    def route(self, method):
        oldnames.headers(self.headers)   # names-1222
        u = urlparse(self.path)
        path, qs = u.path.rstrip("/") or "/", parse_qs(u.query)
        if keylend and u.path.startswith(keylend.PREFIX):   # vault-1210 키 빌려주기 문: 답을 스스로 흘려 쓴다
            try:
                name = re.sub(r":\d+$", "", (self.headers.get("Host") or "").lower())
                if name not in allowed_hosts():
                    raise Bad(403, "허용되지 않은 주소로 들어왔어요.")
                keylend.serve(self, method)
            except Bad as e:
                self.fail(e.code, e.msg)
            except (BrokenPipeError, ConnectionResetError):
                pass
            except Exception as e:
                sys.stderr.write("[plop] keylend %s: %s\n" % (method, type(e).__name__))
                with oops.quiet():
                    self.fail(500, "키 보관소 문에서 문제가 생겼어요.")
            return
        try:
            self.guard(method not in ("GET", "HEAD"))
            if path.startswith("/internal/"):
                self.guard_internal()
            # 터널 머리말은 누구나 붙일 수 있어 보지 않는다. cloudflared 는 plop 이 띄운 것이 아니라 걸리지 않는다
            if localpeer.sensitive(method, path) and _from_job(self):
                raise Bad(403, "plop 이 맡긴 일 안에서는 plop 설정·권한·키·터미널을 바꿀 수 없어요(쓸 수 있는 것: plop 도구, 새 부탁). plop 화면에서 해 주세요.")
            if localpeer.relay_denied(method, path):
                import account as _acct
                if _acct.is_relay(self.headers):
                    raise Bad(403, "계정 중계로는 터미널·키·AI 실행기·업데이트를 쓸 수 없어요. 같은 Wi-Fi 나 폰 연결로 열어 주세요.")
            fn, args = find_route(method, path)
            if not fn:
                raise Bad(404, "그런 주소는 없어요.")
            out = fn(self, qs, *args)
            if out is not None:
                self.send_json(out)
                if method == "GET" and path == "/state":
                    self._state_delivered()
        except Bad as e:
            self.fail(e.code, e.msg)
        except (BrokenPipeError, ConnectionResetError):
            pass
        except Exception as e:
            try:   # polish2-1210: 어디서 났는지 한 줄 더 (까닭을 바로 찾게, 글 내용은 남기지 않음)
                where = " <- ".join("%s:%d %s" % (os.path.basename(f.filename), f.lineno, f.name) for f in _tb.extract_tb(e.__traceback__)[-3:][::-1])
            except Exception:
                where = ""
            sys.stderr.write("[plop] error %s %s: %s %s\n" % (method, path, type(e).__name__, where))
            with oops.quiet():
                self.fail(500, "서버 안에서 문제가 생겼어요.")
        finally:
            # Plug-ins may override body() to replay the current request to an
            # inner handler. HTTP/1.1 reuses this instance for the next request.
            # Discard both the override and the (possibly large) decoded body.
            self.__dict__.pop("body", None)
            self.__dict__.pop("_body_got", None)
            self.__dict__.pop("_body_for", None)

    def _with_body(self, method):
        """polish4-1210: 이 요청의 몸통 길이만큼만 읽게 감싸고, 주소가 다 읽지 않았으면 끝난 뒤 남은 것을 버린다.
        (몸통을 안 읽는 주소에 {} 를 보내면 그 글이 같은 연결의 다음 요청 앞에 붙어 501 로 깨졌다)"""
        try:
            n = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            n = 0
        if n <= 0 or self.headers.get("Transfer-Encoding"):
            return self.route(method)
        raw = self.rfile
        w = _BodyReader(raw, n)
        self.rfile = w
        try:
            self.route(method)
        finally:
            self.rfile = raw
            if w.left > 0:
                if w.left > 1024 * 1024:
                    self.close_connection = True
                else:
                    try:
                        w.read()
                    except Exception:
                        self.close_connection = True

    def do_GET(self):
        self._with_body("GET")

    def do_HEAD(self):
        self.route("HEAD")

    def do_POST(self):
        self._with_body("POST")

    def do_PUT(self):   # vault-1210
        self._with_body("PUT")

    def do_PATCH(self):
        self._with_body("PATCH")

    def do_DELETE(self):
        self._with_body("DELETE")

    # ---- 화면
    _INDEX = {}

    def r_index(self, qs):
        """화면 파일. 받아 둔 것과 같으면 304, 다르면 줄여서 한 번만 보낸다."""
        p = os.path.join(HERE, "web", "index.html")
        with oops.quiet():   # 조각이 바뀌었으면 다시 짓고, 못 지으면 전에 지은 화면 그대로
            import page
            page.build(os.path.dirname(p))
        try:
            st = os.stat(p)
            key = (st.st_mtime_ns, st.st_size)
        except OSError:
            key = None
        kept = self._INDEX.get(p)
        if key is None or not kept or kept[0] != key:
            try:
                with open(p, "rb") as f:
                    html = f.read()
            except OSError:
                key, html = None, "<meta charset=utf-8><title>plop</title><p>화면 파일이 아직 없어요. plop/web/index.html 에 넣어 주세요.</p>".encode("utf-8")
            tag = b'<script>window.PLOP_API=""</script>'
            m = re.search(br"<head[^>]*>", html[:4096], re.I)  # 온전한 문서면 <head> 바로 뒤에, 아니면 맨 앞에
            body = (html[:m.end()] + tag + html[m.end():]) if m else (tag + b"\n" + html)
            kept = (key, '"%s"' % hashlib.sha256(body).hexdigest()[:16], body, gzip.compress(body, 6))
            if key:
                self._INDEX[p] = kept
        _, etag, body, small = kept
        same = etag in [x.strip().removeprefix("W/") for x in (self.headers.get("If-None-Match") or "").split(",")]
        packed = "gzip" in (self.headers.get("Accept-Encoding") or "")
        self.send_response(304 if same else 200)
        self.send_header("ETag", etag)
        self.send_header("Cache-Control", "no-cache")   # 둬도 되지만 쓰기 전에 늘 물어본다
        self.send_header("Vary", "Accept-Encoding")
        if same:
            self.end_headers()
            return
        body = small if packed else body
        self.send_header("Content-Type", "text/html; charset=utf-8")
        if packed:
            self.send_header("Content-Encoding", "gzip")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    FONT_TYPES = {
        ".woff2": "font/woff2",
        ".woff": "font/woff",
        ".ttf": "font/ttf",
        ".otf": "font/otf",
    }
    _ASSET_CACHE = {}

    def r_font(self, qs, name):
        self._web_asset("fonts", name, self.FONT_TYPES)

    def r_sound(self, qs, name):
        # 사본 병합은 빠진 파일을 지우지 않는다. 은퇴한 두 원음은 옛 주소로도 내보내지 않는다.
        if name in {"sc5.d1958728d7897b48.wav", "sc5.29cf8fe876141db1.wav"}:
            raise Bad(404, "그 파일을 찾지 못했어요.")
        self._web_asset("sounds", name, {".wav": "audio/wav"})

    def _web_asset(self, folder, name, types):
        """정적 글꼴과 효과음은 ETag 및 브라우저 캐시로 재사용한다."""
        if ".." in name or "/" in name or "\\" in name:
            raise Bad(404, "그 파일을 찾지 못했어요.")
        ext = os.path.splitext(name)[1].lower()
        ctype = types.get(ext)
        if not ctype:
            raise Bad(404, "지원하지 않는 파일 형식이에요.")
        asset_dir = os.path.realpath(os.path.join(HERE, "web", folder))
        p = os.path.realpath(os.path.join(asset_dir, name))
        if not p.startswith(asset_dir + os.sep) or not os.path.isfile(p):
            raise Bad(404, "그 파일을 찾지 못했어요.")
        try:
            st = os.stat(p)
            key = (p, st.st_mtime_ns, st.st_size)
            cached = self._ASSET_CACHE.get(p)
            if cached and cached[0] == key:
                etag, body = cached[1], cached[2]
            else:
                with open(p, "rb") as fh:
                    body = fh.read()
                etag = '"%s"' % hashlib.sha256(body).hexdigest()[:16]
                self._ASSET_CACHE[p] = (key, etag, body)
        except OSError:
            raise Bad(404, "그 파일을 찾지 못했어요.")
        inm = (self.headers.get("If-None-Match") or "").strip()
        if inm and (inm == etag or inm == "*" or etag in [x.strip() for x in inm.split(",")]):
            self.send_response(304)
            self.send_header("ETag", etag)
            self.send_header("Cache-Control", "public, max-age=31536000, immutable")
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("ETag", etag)
        self.send_header("Cache-Control", "public, max-age=31536000, immutable")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    def r_health(self, qs):
        dispatcher = getattr(WORKER, "dispatch_thread", None)
        out = {"ok": True, "version": VERSION, "api": 1, "worker": WORKER.status(),
               "dispatcher_alive": dispatcher.is_alive() if dispatcher is not None else None, "claude": "found" if WORKER.claude else "missing",
               "engines": {e["name"]: ("ok" if e["ok"] else "missing") for e in engines.overview()["engines"]}}
        with oops.quiet():   # b1-1210 앱-서버 약속: 붙은 기능과 판. 앱은 없는 기능의 단추를 숨긴다(덧붙이기만, 옛 앱은 무시)
            guard = getattr(getattr(WORKER, "store", None), "result_guard", None)
            if guard is not None:
                out["storage_waiting"] = guard.waiting_count
                out["builds_on_hold"] = guard.hold
            f = {n: 1 for n in plugins.LOADED}
            f.update({k: v for k, v in (("flow", 3), ("signals", 2)) if k in f})
            f.update(pace=1, safefile=1, memo_why=1)   # memowhy-1210 POST /capture {memo:{why}}
            if "link" in f:
                f["link_devices"] = 1   # linkdev-1211 GET /link/devices · POST /link/devices/<id>/forget
            if "room" in f:
                f["workfolders"] = 1
            out["features"] = f
            out["mine"] = [{"label": a, "path": p} for a, p in plugins.pages() if any(re.fullmatch(r[0], p) for r in ROUTES)]   # 내 조각의 화면(mine/)
            with suppress(OSError):   # term-1211 디스크 여유
                _du = _sh.disk_usage(os.path.expanduser("~"))
                out["disk"] = {"free_gb": round(_du.free / 1e9, 1), "total_gb": round(_du.total / 1e9, 1)}
            out["min_app"] = str((config.get().get("app") or {}).get("min_app") or "")   # 이보다 옛 앱이면 '업데이트해 주세요'
            if _testflight_build():   # tf-1211 TestFlight 에 마지막으로 올린 아이폰 빌드(없으면 칸 없음)
                out["app_testflight"] = _testflight_build()
        with oops.quiet():   # 다른 컴퓨터에서 이 화면을 열면 어느 plop 인지 보인다
            import peers
            out["computer"] = {"name": peers.my_name(), "os": "mac"}
        if config.error():
            out["config_error"] = config.error()
        with oops.quiet():
            ram = WORKER.ram_state()
            if ram:
                out["ram"] = ram   # 램이 모자라 새 일을 늦추는 중 (v1.11.4)
        links = plop_links()
        if links:
            out["links"] = links
        if "awake" in plugins.LOADED:   # 747-1211 잠자기 설정·마지막 잠든 때(앱이 'Mac 이 잠들어 있어요'를 가림)
            with oops.quiet():
                import awake
                out["power"] = awake.power()
        return out

    def _state_delivered(self):
        with oops.quiet():
            import fixrelease
            fixrelease.delivered(STORE, self.headers.get("User-Agent") or "")

    def r_state(self, qs):
        if (qs.get("refresh") or [""])[0] in ("1", "true", "yes"):
            with oops.quiet():
                import aiusage
                if aiusage.ON:
                    threading.Thread(target=aiusage.refresh, args=(STORE,), kwargs={"force_account": True}, daemon=True).start()
        return full_state()

    def send_plain(self, text):
        body = text.encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    # ---- 세션 현황, 찾기 (v1.12)
    def r_sessions(self, qs):
        ss = sessions_state(fresh=True) if sessions is not None else None
        if ss is None:
            return {"ok": True, "off": True, "total": 0, "items": []}
        return dict(ss, ok=True, text=sessions.text())

    def r_find(self, qs):
        """GET /find?q=찾을 말&where=file|photo|plop&limit=12 → AI 없이 바로 찾은 것."""
        if find is None:
            raise Bad(404, "이 plop 에는 찾기가 없어요.")
        q = (qs.get("q") or [""])[0].strip()[:200]
        where = (qs.get("where") or [""])[0]
        if where not in ("file", "photo", "plop"):
            f = rules.find(q) or rules.find(q + " 찾아줘") or {}
            where, q = (f.get("where") if f.get("where") in ("file", "photo", "plop") else "file"), (f.get("q") or q)
        try:
            limit = max(1, min(50, int((qs.get("limit") or ["12"])[0])))
        except ValueError:
            limit = 12
        if where == "plop":
            res = find.plop(q, STORE, limit=limit)
            for it in res["items"]:
                if find.viewable(it.get("path")):
                    it["url"] = "/jobs/%d/file" % it["id"]
        else:
            res = find.mac(q, where, limit=limit)
            res["places"] = [find.root_name(r) for r in res.pop("roots")]
        return dict(res, ok=True, where=where, q=q)

    def r_wanted(self, qs):
        """POST /wanted {"text"} → 이 글이 최근 스크린샷·사진을 가리키는가. 앱이 보내기 전에 물어 함께 붙인다."""
        text = self.body(MAX_UPLOAD).get("text")
        w = find.wanted(text) if find is not None and isinstance(text, str) else None
        if not w:
            return {"ok": True, "n": 0}
        return {"ok": True, "n": w["n"], "kind": w["kind"], "since": int(w["since"]) if w.get("since") else None}

    FOUND_INLINE = {".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".gif": "image/gif", ".webp": "image/webp",
                    ".heic": "image/heic", ".bmp": "image/bmp", ".tiff": "image/tiff", ".avif": "image/avif", ".pdf": "application/pdf",
                    ".mp4": "video/mp4", ".mov": "video/quicktime", ".m4v": "video/x-m4v", ".webm": "video/webm",
                    ".mp3": "audio/mpeg", ".m4a": "audio/mp4", ".wav": "audio/wav", ".aac": "audio/aac",
                    ".ogg": "audio/ogg", ".oga": "audio/ogg", ".opus": "audio/opus", ".flac": "audio/flac",
                    ".aiff": "audio/aiff", ".aif": "audio/aiff", ".caf": "audio/x-caf",
                    ".md": "text/plain; charset=utf-8", ".txt": "text/plain; charset=utf-8", ".csv": "text/plain; charset=utf-8",
                    ".json": "text/plain; charset=utf-8", ".html": "text/html; charset=utf-8", ".htm": "text/html; charset=utf-8", ".svg": "text/plain; charset=utf-8"}

    def _found(self, key):
        p = find.resolve(key) if find is not None else None
        if not p:
            raise Bad(404, "그 파일은 이제 열 수 없어요.")
        return p

    def r_found(self, qs, key):
        """찾기가 내준 표(/found/<표>)로 그 파일을 연다. 표는 서버가 서명한 것만 통하고, 찾는 폴더 밖이나 비밀 파일은 열리지 않는다.
        그림·소리·영상·PDF·글은 그대로 보이고(html 과 svg 는 글로), 그 밖은 내려받기로 준다."""
        p = self._found(key)
        ext = os.path.splitext(p)[1].lower()
        try:
            top = int(find.conf().get("max_send_mb") or (100 if ext in (".mp4", ".mov", ".m4v", ".webm") else 50)) * 1024 * 1024
        except (TypeError, ValueError):
            top = (100 if ext in (".mp4", ".mov", ".m4v", ".webm") else 50) * 1024 * 1024
        if os.path.getsize(p) > top:
            raise Bad(413, "파일이 커서 여기서는 열 수 없어요. Mac 에서 열어 주세요.")
        if self._send_preview(qs, p):
            return
        ctype = self.FOUND_INLINE.get(ext)
        want_play = str(((qs or {}).get("play") or ["0"])[0]) not in ("0", "", "false")
        if want_play and ctype and ctype.startswith("audio/"):
            with oops.quiet():
                import mediaout
                conv = mediaout.playable_audio(p, os.path.join(DATA, "media_cache"))
                if conv:
                    p, ctype = conv
        csp = self.HTML_CSP if ext in (".html", ".htm") else None
        self._send_file_range(p, ctype or "application/octet-stream", csp=csp, attachment_name=None if ctype else os.path.basename(p))

    def r_found_thumb(self, qs, key):
        p = self._found(key)
        ext = os.path.splitext(p)[1].lower()
        kind = "image" if ext in find.IMG else ("video" if ext in (".mp4", ".mov", ".m4v", ".webm") else ("text" if ext in (".md", ".txt", ".csv", ".json") else "file"))
        t = self._thumb("f" + hashlib.sha1(p.encode("utf-8")).hexdigest()[:16], p, kind)
        if not t:
            raise Bad(404, "미리 보기 그림을 만들 수 없어요.")
        with open(t, "rb") as fh:
            body = fh.read()
        self.send_response(200)
        self.send_header("Content-Type", "image/jpeg")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "private, max-age=3600")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    # ---- 플롭 밖에서 보는 현황 (v1.7): 사람이 읽는 글 그대로
    def r_status_txt(self, qs):
        self.send_plain(status.text(STORE))

    # ---- 플롭 자체에 대한 의견 (v1.7). 플롭의 AI 가 처리하지 않고 모아 둔다
    def r_feedback(self, qs):
        only = (qs.get("status") or [None])[0]
        return {"items": STORE.feedback_list(only=only if only in ("new", "taken", "done") else None, days=30, limit=200)}

    def r_feedback_txt(self, qs):
        self.send_plain(status.feedback_text(STORE))

    def r_feedback_new(self, qs):
        d = self.body(MAX_UPLOAD)
        text = d.get("text")
        if not isinstance(text, str) or not text.strip():
            raise Bad(400, "보낼 글(text)이 비어 있어요.")
        fid = STORE.add_feedback(text, "hub", quiet=True)
        if d.get("say"):  # 대화에도 받았다고 한 줄 남긴다
            one = " ".join(text.split())
            STORE.add_talk("hub", "「%s」\n%s" % (one if len(one) <= 40 else one[:39] + "…", WORKER.FEEDBACK_NOTE))
        STORE.changed()
        return {"ok": True, "id": fid}

    def r_feedback_set(self, qs, fid):
        d = self.body()
        if d.get("status") not in (None, "new", "taken", "done"):
            raise Bad(400, "status 는 new, taken, done 가운데 하나여야 해요.")
        if not STORE.set_feedback(int(fid), d.get("status"), d.get("note")):
            raise Bad(404, "그런 피드백은 없어요.")
        return {"ok": True}

    def r_events(self, qs):
        q = feed.Feed(part=qs.get("part") == ["1"])
        # EventSource cannot observe SSE comments. Opt in to a named idle signal
        # and advertise its interval with the first state, without extra polling.
        pulse = qs.get("pulse") == ["1"]
        interval = 25
        idle = b"event: pulse\ndata: %d\n\n" % interval if pulse else b":\n\n"
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream; charset=utf-8")
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Accel-Buffering", "no")
        self.send_header("Connection", "close")
        self.end_headers()
        self.close_connection = True
        with CLIENTS_LOCK:
            CLIENTS.add(q)
            for at, data in ROUTED:   # 폰은 다른 앱을 보는 동안 끊긴다. 돌아왔을 때 기다리던 말의 갈 곳을 다시 알린다(이미 받은 화면은 넘긴다)
                if time.monotonic() - at < 60:
                    q.put("route", data)
        try:
            t = time.monotonic()
            item = q.state(feed.State(full_state(), at=t))
            first_state = True
            while True:
                if item is None:
                    self.wfile.write(idle)
                else:
                    self.wfile.write(("event: %s\ndata: %s\n\n" % item).encode("utf-8"))
                if first_state and pulse:
                    self.wfile.write(idle)
                self.wfile.flush()
                if first_state:
                    first_state = False
                    self._state_delivered()
                item = q.get(interval)
        except (BrokenPipeError, ConnectionResetError, OSError):
            pass
        finally:
            with CLIENTS_LOCK:
                CLIENTS.discard(q)

    # ---- 글 받기
    def r_capture(self, qs):
        d = self.body(MAX_UPLOAD)
        d.pop("_preset", None)
        original = dict(d)
        pre = None
        if isinstance(d.get("preset"), str) and "presets" in plugins.LOADED:   # ai3-1211(263) 맡기기 묶음
            import presets as _presets
            pre = _presets.get(STORE, d["preset"])
            if not pre:
                raise Bad(404, "그런 맡기기 묶음이 없어요.")
            d = _presets.apply(d, pre)
            d["_preset"] = pre
        text = d.get("text")
        src = d.get("from") if d.get("from") in ("hub", "shortcut") else "hub"
        key = self.headers.get("X-Plop-Key")
        if key is not None or (src == "shortcut" and self.via_tunnel()):
            real = shortcut_key()
            if not key or not real or not hmac.compare_digest(key.encode("utf-8"), real.encode("utf-8")):
                raise Bad(401, "단축어 키가 맞지 않아요.")
        if getattr(self, "scoped_key", False) and (d.get("mac") or d.get("site")):   # 넘겨받은 Mac 은 주인이 보낸 것으로 보므로 넘기기 전에 막는다
            raise Bad(403, "다른 Mac 과 작업 자리는 plop 화면에서 직접 선택해 주세요.")
        if any(d.get(k) not in (None, "", False) for k in ("mac", "thread", "about", "room", "to")) and _from_job(self):
            # 맡긴 일은 새 부탁만 보낸다. 사람인 척 스레드에 말하면 제가 낸 물음의 답이나 올려도 된다는 말이 되고, 다른 Mac 에는 단계와 폴더까지 그대로 넘어간다
            raise Bad(403, "맡긴 일은 새 부탁만 보낼 수 있어요. 다른 스레드에 물을 것은 plop 도구(plop_ask_thread)로 해 주세요.")
        if d.get("mac") and "peers" in plugins.LOADED:   # 709-1211 다른 Mac 에서 돌리기(이 Mac 이면 그대로)
            import peers
            try:
                fwd = peers.forward_capture(d, WORKER)
            except KeyError:
                raise Bad(404, "그런 Mac 이 붙어 있지 않아요.")
            except Exception as e:
                raise Bad(502, "그 Mac 에 넘기지 못했어요(%s)." % type(e).__name__)
            if fwd is not None:
                return fwd
        def capture_once():
            choice = None
            requested = request_scope.permission(d, Bad)
            agent = getattr(self, "scoped_key", False) or d.get("capped") is True or _from_job(self)   # capped: plop 도구가 바깥 AI 나 맡긴 일을 대신해 보낸 것
            if agent and "folder" in d:
                raise Bad(403, "폴더는 plop 화면에서 직접 선택해 주세요.")
            if agent:
                requested = None
            elif "folder" in d or src == "hub" and "room" in plugins.LOADED:
                choice = workfolders.prepare(STORE, d, Bad)
            with request_scope.using(choice, requested, agent), request_scope.by_ai(agent or d.get("ai") is True):
                result = self._capture(d, text, src)
            if requested:
                result["perm"] = {"level": requested, "label": permmode.BY_ID[requested]["label"]}
            if choice and choice.get("path"):
                result["folder"] = choice
            return result
        return SENT.run(d.get("rid"), original, capture_once)

    def _capture(self, d, text, src):
        has_files =isinstance(d.get("files"), list) and len(d["files"]) > 0
        if has_files and not (isinstance(text, str) and text.strip()):
            text = "첨부한 것을 보고 알아서 처리해 줘."
        if not isinstance(text, str) or not text.strip():
            raise Bad(400, "보낼 글(text)이 비어 있어요.")
        mode = d.get("mode") if d.get("mode") in ("ask", "task") else "auto"
        text = text.strip()
        room = d.get("room").strip() if isinstance(d.get("room"), str) else ""
        if room and mode == "auto" and (d.get("thread") is None or isinstance(d.get("thread"), bool)) and not d.get("to"):
            mode = "talk"   # room-1217 프로젝트 대화방에서 한 말은 그 방에서 대화로 답한다(맡길 일은 답하는 AI 가 줄로 넘김)
            if not rules.strip_tag(text)[1]:
                text += "\n(프로젝트: %s)" % " ".join(room.split())[:40]
        if isinstance(d.get("memo"), dict):   # memowhy-1210 공유 창: 링크 + 왜 담는지 한 줄 → 일로 나누지 않고 메모로
            import memo as _memo
            sent = d.get("files") if has_files else None
            files = _memo.files_from_att(save_files(sent, worker_mod.WORK_DIR), sent) if sent else None
            why = str(d["memo"].get("why") or "").strip()
            if files or not _memo.asks(why):
                return _memo.take_shared(STORE, text, d["memo"], files=files)
            text, has_files = text + "\n" + why[:300], False   # 까닭 대신 물음을 적었으면 답한다. 링크는 답하면서 메모로 남는다(linkmemo)
        # 에이전트에게 하는 말: {"to": "이름"} 또는 글 맨 앞의 "@이름 "
        to = d.get("to") if isinstance(d.get("to"), str) else None
        m = None if request_scope.from_ai() else re.match(r"^@(\S{1,40})\s+(.+)$", text, re.S)
        if not to and m:
            hit = [a["id"] for a in STORE.agent_list() if m.group(1) in (a["id"], a["label"])]
            if hit:
                to, text = hit[0], m.group(2).strip()
        att = save_files(d.get("files"), worker_mod.WORK_DIR) if has_files else ""
        if to:
            mid = STORE.msg_reply(to, text + att)
            if mid is None:
                raise Bad(404, "그런 에이전트는 없어요.")
            return {"parts": [], "msg": {"id": mid, "agent": to}}
        cmp_active = []
        if "compose" in plugins.LOADED:   # compose2-1211(277·289) @ 로 가리킨 것·일하는 중 보내기 방식
            import compose as _compose
            if isinstance(d.get("refs"), list):
                text = (text or "") + _compose.refs_text(STORE, d["refs"])
            th0 = d.get("thread")
            if d.get("when") in ("after", "stop") and th0 is not None and not isinstance(th0, bool):
                if d["when"] == "stop":
                    _compose.before_capture(STORE, WORKER, d)
                else:
                    cmp_active = _compose._thread_active(STORE, th0)
        try:   # 고른 AI·모델·노력 (engine, model, effort). 없어진 AI 를 고른 옛 화면의 말은 알아서 맡긴다
            known = isinstance(d.get("engine"), str) and engines.get(d["engine"])
            want = WORKER.want_of(d if known else {"effort": d.get("effort")})
        except ValueError as e:
            raise Bad(400, "%s 다시 골라 주세요." % e)
        many = d.get("many") if (d.get("many") is True or d.get("many") in ("all", "again") or isinstance(d.get("many"), (list, dict))) else None   # auto3-1211(389) again·{group}
        # many 는 있을 때만 넘긴다 (capture 를 감싸는 다른 기능이 many 를 모르더라도 보통 글은 그대로 지나가게)
        out = WORKER.capture(text, src, mode, want, att=att, **({"many": many} if many else {}))
        if att:
            out["files"] = att.count("\n- ")
        th = d.get("thread")
        if (th is None or isinstance(th, bool)) and d.get("inline") and d.get("about") is not None and not isinstance(d.get("about"), bool):
            try:
                import dispatch as _disp
                th = _disp.thread_of(STORE, "job", int(d["about"]))
            except Exception:
                th = None
        pre = d.get("_preset") if isinstance(d.get("_preset"), dict) else None   # ai3-1211(263)

        def settle(out):
            """보낼 때 고른 것(앞 일 뒤에 하기, 묶음, 줄, 작업 자리)을 이 말에서 생긴 일에 단다."""
            if cmp_active:
                _compose.after_capture(STORE, d, out, cmp_active)
            if pre:
                import presets as _presets
                _presets.after(WORKER, out, pre, engine=d.get("engine"))
            if th is not None and not isinstance(th, bool):
                with oops.quiet():
                    import dispatch as _disp
                    bound = _disp.bind_capture(STORE, th, out)
                    if bound:
                        out["thread"] = bound
            try:   # site-1211(174) 작업 자리 옵션 site: new | direct | reuse:N
                import siteopts as _so
                _so.on_capture(STORE, d, out)
            except ValueError as e:
                out["site_error"] = str(e)
            except Exception as _oops_e:
                oops.note(_oops_e)

        settle(out)
        WORKER.after_hand(out, settle)   # 대화 AI 가 이 말을 읽고 나중에 일로 넘기면 그 일에도 똑같이 단다
        return out

    def r_talk_new(self, qs):
        self.body()
        STORE.set("talk_session", {})
        return {"ok": True}

    def r_talk_pick(self, qs, tid):
        """나란히 온 답 가운데 더 나은 것을 고른다 (여러 AI 에게 같이 묻기). 그 AI 의 기록에 남고, 대화는 그 AI 와 이어진다."""
        self.body()
        out = worker_mod.askmany.pick(WORKER, int(tid)) if worker_mod.askmany else None
        if not out:
            raise Bad(404, "나란히 온 답이 아니거나 아직 답하는 중이에요.")
        return out

    def r_estimate(self, qs):
        """시작 전 어림이 무엇을 바탕으로 하는지: 쌓인 기록 수, 한도를 잰 값, 지난 어림이 맞은 비율."""
        if not worker_mod.estimate:
            raise Bad(404, "어림 기능이 없어요.")
        return worker_mod.estimate.summary(STORE)

    def r_ask(self, qs, aid):
        d = self.body()
        if not isinstance(d.get("allow"), bool):
            raise Bad(400, "allow 는 true 또는 false 여야 해요.")
        note = d.get("note") if isinstance(d.get("note"), str) else None
        if not STORE.decide(int(aid), d["allow"], note=note[:500] if note else None):
            raise Bad(409, "이미 답했거나 없는 확인이에요.")
        a = STORE.ask(int(aid))
        fix = d.get("fix") if isinstance(d.get("fix"), str) and d.get("fix").strip() else None
        if fix and d["allow"] and a and a.get("job_id"):   # 대조 305 시작 전 카드 '이렇게 고쳐서': 고친 말을 지시에 붙이고 시작
            self._brief_fix(a, fix.strip()[:500])
        out = {"ok": True}
        scope = d.get("scope") if d.get("scope") in ("once", "job", "always") else None   # perm-1210 키 카드와 같은 거절·이번만·이 일 동안·늘
        if d["allow"] and scope == "job" and a and a.get("kind") != super_check.IMPORTANT and a.get("job_id"):   # 이름표가 없는 카드(늘 묻는 종류)는 그 종류를 이 일 동안
            self._job_grant(a["job_id"], a["sig"].split("\n") if a.get("sig") else ["cat:%s" % (a.get("cat") or "")])
        elif d["allow"] and scope != "once" and d.get("remember") is not False and a and a.get("sig"):
            out["remembered"] = remember.add(STORE, a["sig"], a["title"], a["what"], cat=a.get("cat"), ask=a["id"])
        WORKER.wake.set()
        return out

    def _brief_fix(self, a, fix):
        """대조 305: 시작 전 카드에 사람이 적은 고칠 점을 그 일(과 아직 시작 전인 갈래)의 지시 끝에 붙인다."""
        top = a["job_id"]
        line = "시작 전 계획을 사용자가 이렇게 고쳐 달라고 했어요: " + fix
        rows = STORE.q("SELECT id, raw, body, status FROM jobs WHERE (id=? OR parent=?) AND status IN ('planning','queued')", (top, top))
        for j in rows:
            STORE.update_job(j["id"], quiet=True, body=(j["body"] or j["raw"] or "") + WORKER.AMEND_HEAD + line)
        with oops.quiet():
            import brief as _brief
            rec = STORE.get(_brief.KEY % top)
            if isinstance(rec, dict):
                rec["fix"] = fix
                STORE.set(_brief.KEY % top, rec)
        STORE.note(top, "시작 전에 고친 점: " + fix[:120], quiet=True)

    PASS_TTL = 86400

    @staticmethod
    def _pass_key(name, raw):
        return hashlib.sha1(("%s\n%s" % (name or "", raw or "")).encode("utf-8", "replace")).hexdigest()[:20]

    def _pass_take(self, name, raw):
        """대조 304: 사람이 '이번만 해도 돼요'를 누른 동작이면 한 번 쓰고 지운다."""
        g = dict(STORE.get("perm_pass") or {})
        k = self._pass_key(name, raw)
        it = g.pop(k, None)
        if not it:
            return False
        STORE.set("perm_pass", g)
        return float(it.get("until") or 0) > time.time()

    def r_permissions_pass(self, qs):
        """대조 304 검토 AI 가 막은 동작 하나를 '이번만 해도 돼요'. {id: 권한 기록 줄 번호} → {ok, until}
        같은 동작(같은 도구·같은 입력)을 다음에 한 번만 묻지 않고 지나가게 한다. 하루 안에 쓰지 않으면 사라진다."""
        d = self.body()
        try:
            aid = int(d.get("id"))
        except (TypeError, ValueError):
            raise Bad(400, "id 는 권한 기록 줄 번호여야 해요.")
        r = STORE.q("SELECT id, job_id, status, note, tool_name, tool_input FROM asks WHERE id=?", (aid,))
        if not r or r[0]["status"] != "denied" or not str(r[0]["note"] or "").startswith("검토 AI"):
            raise Bad(409, "검토 AI 가 막은 줄만 이번만 허용할 수 있어요.")
        g = {k: v for k, v in (STORE.get("perm_pass") or {}).items() if float((v or {}).get("until") or 0) > time.time()}
        until = time.time() + self.PASS_TTL
        g[self._pass_key(r[0]["tool_name"], r[0]["tool_input"])] = {"until": until, "row": aid, "job": r[0]["job_id"]}
        STORE.set("perm_pass", dict(list(g.items())[-100:]))
        STORE.x("UPDATE asks SET note=? WHERE id=?", ((str(r[0]["note"] or "") + " · 이번만 허용함")[:300], aid))
        if r[0]["job_id"]:
            STORE.note(r[0]["job_id"], "검토 AI 가 막은 동작을 사람이 이번만 허용했어요. 같은 동작은 다음에 한 번 지나가요.", quiet=True)
        return {"ok": True, "until": until}

    def _job_granted(self, job_id, sigs):
        g = (STORE.get("job_grants") or {}).get(str(job_id)) or []
        return bool(sigs) and all(s in g for s in sigs)

    def _job_grant(self, job_id, sigs):
        g = dict(STORE.get("job_grants") or {})
        cur = [s for s in (g.get(str(job_id)) or []) if s]
        g[str(job_id)] = (cur + [s for s in sigs if s and s not in cur])[-200:]
        if len(g) > 100:   # 오래된 일 것은 버린다 (끝난 일에는 다시 쓰이지 않음)
            for k in sorted(g, key=lambda x: int(x) if str(x).isdigit() else 0)[:len(g) - 100]:
                g.pop(k, None)
        STORE.set("job_grants", g)

    def r_asks_selected(self, qs):
        """화면에 보인 일반 확인만 처리한다. 늦게 도착한 질문은 남겨 둔다."""
        d = self.body()
        ids, allow = d.get("ids"), d.get("allow")
        if (not isinstance(allow, bool) or not isinstance(ids, list)
                or any(type(i) is not int or i <= 0 for i in ids)):
            raise Bad(400, "화면에 표시된 확인 번호와 답을 보내 주세요.")
        wanted = set(ids)
        decided = []
        for a in STORE.q("SELECT id, mac, kind FROM asks WHERE status='pending' "
                         "AND (blocking OR NOT expires OR expires IS NULL OR expires>?) ORDER BY id", (time.time(),)):
            if a["id"] not in wanted or a["mac"] or a["kind"] in (super_check.IMPORTANT, "키", "올리기", "고르기", "시작 전", "플롭 직접 전송", "플롭 본문 변경", lastask.KIND):
                continue
            if allow and _goes_out(a["id"]):
                continue
            if STORE.decide(a["id"], allow, note="모두 이번만 허용" if allow else "모두 거절"):
                decided.append(a["id"])
        if decided:
            WORKER.wake.set()
        return {"decided": decided}

    def r_asks_allow(self, qs):
        """perm-1210 기다리는 확인을 한꺼번에 허용 (Paseo 식). {job?: 번호, remember?: false} → {allowed: [번호…]}
        Mac 앞에서 직접 해야 하는 것(Apple 보안 창)은 빼고, 이번만 허용한다."""
        d = self.body()
        job = d.get("job") if isinstance(d.get("job"), int) else None
        done = []
        for a in STORE.q("SELECT id, job_id, mac, kind FROM asks WHERE status='pending' ORDER BY id"):
            if a["mac"] or (job is not None and a["job_id"] != job) or a["kind"] in (super_check.IMPORTANT, "키", "올리기", "플롭 직접 전송", "플롭 본문 변경") or _goes_out(a["id"]):
                continue
            try:
                if STORE.decide(int(a["id"]), True, note="모두 허용"):
                    done.append(int(a["id"]))
            except Exception:
                continue
        WORKER.wake.set()
        return {"allowed": done}

    def r_permissions_log(self, qs):
        """perm-1210 권한 기록: 최근 며칠 동안 묻지 않고 지나간 것·막은 것·물은 것. ?days=7"""
        try:
            days = max(1, min(30, int((qs.get("days") or ["7"])[0])))
        except (TypeError, ValueError):
            days = 7
        since = time.time() - days * 86400
        try:   # perm-1210 ?job=N 이면 그 일이 쓴 권한만 (전문가 모드 과정 펼치기에서 씀)
            job = int((qs.get("job") or [""])[0])
        except (TypeError, ValueError):
            job = None
        if job is not None:
            rows = STORE.q("SELECT id, job_id, status, note, cat, title, what, frm, created FROM asks WHERE job_id=? ORDER BY id DESC LIMIT 2000", (job,))
        else:
            rows = STORE.q("SELECT id, job_id, status, note, cat, title, what, frm, created FROM asks WHERE created>? ORDER BY id DESC LIMIT 2000", (since,))
        def kind(r):
            note = str(r["note"] or "")
            if note.startswith(("Super", "슈퍼모드", "울트라", "슈퍼권한")):
                return "super"
            if r["status"] == "denied":
                return "denied"
            if note.startswith(("자동 허용", "기억한 허락", "모두 맡기기", "검토 AI", "이 일 동안", "plop 고치기")) and r["status"] == "allowed":
                return "auto"
            return "asked"
        counts = {"auto": 0, "asked": 0, "denied": 0, "super": 0}
        out = []
        for r in rows:
            k = kind(r)
            counts[k] += 1
            if len(out) < 200:
                nt = str(r["note"] or "")
                out.append({"id": r["id"], "job": r["job_id"], "kind": k, "status": r["status"], "note": (r["note"] or "")[:80],
                            "pass": r["status"] == "denied" and nt.startswith("검토 AI") and "이번만 허용함" not in nt,   # 대조 304 '이번만 해도 돼요' 단추
                            "cat": r["cat"], "label": permissions.label(r["cat"]) if r["cat"] else "", "what": (r["what"] or "")[:160],
                            "from": r["frm"] or "", "at": r["created"]})
        return {"days": days, "job": job, "counts": counts, "rows": out}

    def r_asks_deny(self, qs):
        """perm-1210 기다리는 확인을 한꺼번에 거절 (Paseo permit deny). {job?: 번호, note?: 까닭} → {denied: [번호…]}
        까닭은 일 AI 에게 그대로 전해진다(approve.py 의 사용자의 말)."""
        d = self.body()
        job = d.get("job") if isinstance(d.get("job"), int) else None
        note = d.get("note") if isinstance(d.get("note"), str) and d.get("note").strip() else "모두 거절"
        done = []
        for a in STORE.q("SELECT id, job_id, mac, kind FROM asks WHERE status='pending' ORDER BY id"):
            if a["mac"] or (job is not None and a["job_id"] != job):
                continue
            try:
                if STORE.decide(int(a["id"]), False, note=note[:500]):
                    done.append(int(a["id"]))
            except Exception:
                continue
        WORKER.wake.set()
        return {"denied": done}

    def r_permissions_of(self, qs):
        """perm-1210 일·줄의 지금 단계와 어디서 정했는지. ?job=N 또는 ?thread=N → {level, label, from, own}
        from: job·entry(입력창)·thread·project·engine·base·outside(바깥 통로라 줄임), own: 이 일·줄에 직접 정한 것(없으면 null)."""
        c = config.get()
        @oops.give(None, TypeError, ValueError)
        def num(k):
            return int((qs.get(k) or [""])[0])
        job, th = num("job"), num("thread")
        if job is not None:
            lv, frm = permmode.of_job(job, STORE.job(job))
            own = permmode.norm((c.get("perm_jobs") or {}).get(str(job))) if isinstance(c.get("perm_jobs"), dict) else None
        elif th is not None:
            own = permmode.norm((c.get("perm_threads") or {}).get(str(th))) if isinstance(c.get("perm_threads"), dict) else None
            lv, frm = (own, "thread") if own else (None, None)
            if not lv:
                try:
                    r = STORE.q("SELECT project FROM threads WHERE id=?", (th,))
                    pj = r[0]["project"] if r else None
                except Exception:
                    pj = None
                projs = c.get("perm_projects") if isinstance(c.get("perm_projects"), dict) else {}
                if pj and permmode.norm(projs.get(pj)):
                    lv, frm = permmode.norm(projs.get(pj)), "project"
                else:
                    lv, frm = permmode.stored(c), "base"
        else:
            raise Bad(400, "job 이나 thread 를 주세요.")
        return {"level": lv, "label": permmode.BY_ID[lv]["label"], "from": frm, "own": own}

    def r_order(self, qs):
        ids = self.body().get("ids")
        if not isinstance(ids, list) or not all(isinstance(i, int) for i in ids):
            raise Bad(400, "ids 는 번호 목록이어야 해요.")
        STORE.reorder(ids)
        WORKER.wake.set()
        return {"ok": True}

    # ---- 일 하나 (화면 약속 밖의 추가 기능)
    def _job(self, jid):
        j = STORE.job(int(jid))
        if not j:
            raise Bad(404, "그 일을 찾지 못했어요.")
        return j

    def r_job(self, qs, jid):
        j = self._job(jid)
        d = STORE.job_public(j)
        context = workfolders.receipt(STORE, j)
        if context:
            d["requestContext"] = context
        if qs.get("desktop") == ["1"] and "dispatch" in plugins.LOADED:
            import dispatch as _dispatch
            d["thread"] = _dispatch.thread_of(STORE, "job", j["id"])
        if qs.get("desktop") == ["1"] and j["status"] == "done" and j.get("path"):
            # The recent list is capped. Older threads still need the same preview affordance.
            f = self._result_file(j["path"]) or self._media_file(j["path"])
            if f:
                d["file"] = _file_card(j["id"], f)
        step_details, merged_notes = STORE.job_step_details(j, d.get("plan"))
        d.update(status=j["status"], body=j["body"], result_text=j["result_text"], error=j["error"], notes=merged_notes)
        if keylend:   # vault-1210 일 결과 맨 아래 "빌린 키 1개 · 4번"
            ks = keylend.job_summary(j["id"])
            if ks:
                d["keys_used"] = ks
        if step_details:
            d["step_details"] = step_details
        pairs = self._shots([j["id"]]).get(j["id"]) if j["status"] == "done" else None
        if pairs:
            d["shots"] = self._shots_public(j["id"], pairs)   # plopfix-341
        if j["status"] == "queued" and STORE.wait_fn:
            with oops.quiet():
                why = (STORE.wait_fn() or {}).get(j["id"])
                if why:
                    d["wait_why"] = why
        ids = [j["id"]] + ([k["id"] for k in STORE.children(j["id"])] if j.get("kind") == "project" else [])   # 프로젝트는 딸린 미션이 쓴 것까지
        d["runs"] = [dict(r) for r in STORE.q("SELECT job_id,kind,engine,model,started,finished,input_tokens,output_tokens,cache_read,cache_write,cost,duration_ms,turns,gemini,ok FROM runs WHERE job_id IN (%s) ORDER BY id" % ",".join("?" * len(ids)), tuple(ids))]
        with oops.quiet():   # meter-1203 이 일에 쓴 양 (요청·토큰·모델·도구·허락)
            import otel
            m = otel.job_meter(ids)
            if m:
                d["meter"] = m
        if superpower:   # super-1210 슈퍼권한을 쓴 일: 몇 번, 어디에 (안 썼으면 없음)
            with oops.quiet():
                su = superpower.summary(ids, data_dir=DATA)
                if su:
                    d["super"] = su
        return {"job": d}

    # ---- 끝난 일의 결과 파일 보여 주기 (v1.5, 플롭-233 영상, 플롭-475 소리·영상·그림 출력).
    FILE_KINDS = {".png": ("image", "image/png"), ".jpg": ("image", "image/jpeg"), ".jpeg": ("image", "image/jpeg"),
                  ".gif": ("image", "image/gif"), ".webp": ("image", "image/webp"), ".svg": ("image", "image/svg+xml"),
                  ".bmp": ("image", "image/bmp"), ".avif": ("image", "image/avif"),
                  ".md": ("text", "text/plain; charset=utf-8"), ".txt": ("text", "text/plain; charset=utf-8"),
                  ".csv": ("text", "text/plain; charset=utf-8"), ".json": ("text", "text/plain; charset=utf-8"),
                  ".html": ("html", "text/plain; charset=utf-8"), ".htm": ("html", "text/plain; charset=utf-8"), ".pdf": ("pdf", "application/pdf"),
                  ".mp4": ("video", "video/mp4"), ".mov": ("video", "video/quicktime"),
                  ".m4v": ("video", "video/x-m4v"), ".webm": ("video", "video/webm"),
                  ".mp3": ("audio", "audio/mpeg"), ".m4a": ("audio", "audio/mp4"), ".wav": ("audio", "audio/wav"),
                  ".aac": ("audio", "audio/aac"), ".ogg": ("audio", "audio/ogg"), ".oga": ("audio", "audio/ogg"),
                  ".opus": ("audio", "audio/opus"), ".flac": ("audio", "audio/flac"),
                  ".aiff": ("audio", "audio/aiff"), ".aif": ("audio", "audio/aiff"), ".caf": ("audio", "audio/x-caf")}
    FILE_KINDS.update({
        ".hwp": ("file", "application/x-hwp"), ".hwpx": ("file", "application/vnd.hancom.hwpx"),
        ".xlsx": ("file", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        ".docx": ("file", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        ".pptx": ("file", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
        ".xls": ("file", "application/vnd.ms-excel"), ".doc": ("file", "application/msword"),
        ".ppt": ("file", "application/vnd.ms-powerpoint"), ".zip": ("file", "application/zip"),
    })
    FILE_NO = re.compile(r"(^|/)(\.env|secrets?|credentials?)(/|$)|\.key$|token|oauth", re.I)

    # html 결과는 눌러 보는 페이지가 많아 페이지 안의 스크립트만 돌게 한다 (v1.8.2).
    # sandbox 에 allow-same-origin 이 없어 플롭의 쿠키·저장소·주소에는 닿지 못하고, connect-src 가 없어 바깥으로 보내지 못한다.
    # 바깥에서 받는 것은 글꼴과 글꼴 스타일뿐이다. 양식 보내기, 새 창, 바깥 스크립트는 막는다.
    HTML_CSP = ("sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; "
                "style-src 'unsafe-inline' https://cdn.jsdelivr.net https://fonts.googleapis.com; "
                "font-src data: https://cdn.jsdelivr.net https://fonts.gstatic.com; "
                "img-src data: blob:; media-src data: blob:; base-uri 'none'; form-action 'none'")
    MEDIA_CSP = "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:"

    @classmethod
    def _valid_image(cls, p):
        """실제 그림 파일이 비어 있거나 깨져 있지 않은지 가볍게 확인(plopfix-468)."""
        ext = os.path.splitext(p)[1].lower()
        try:
            sz = os.path.getsize(p)
            if sz <= 0:
                return False
            with open(p, "rb") as fh:
                head = fh.read(4096)
        except OSError:
            return False
        if not head:
            return False
        if ext == ".png":
            return head.startswith(b"\x89PNG")
        if ext in (".jpg", ".jpeg"):
            return head.startswith(b"\xff\xd8")
        if ext == ".gif":
            return head[:6] in (b"GIF87a", b"GIF89a")
        if ext == ".webp":
            return head[:4] == b"RIFF" and head[8:12] == b"WEBP"
        if ext == ".svg":
            txt = head.decode("utf-8", "replace").lstrip("\ufeff \t\r\n")
            if "<svg" not in txt.lower():
                return False
            if sz <= 2 * 1024 * 1024:
                import xml.etree.ElementTree as ET
                try:
                    with open(p, "rb") as fh:
                        root = ET.fromstring(fh.read())
                    return root.tag.lower().endswith("svg")
                except Exception:
                    return False
            return True
        return True

    @classmethod
    def _svg_dims(cls, src):
        """SVG 의 viewBox(없으면 width·height)에서 (가로, 세로) 를 뽑는다."""
        try:
            with open(src, "r", encoding="utf-8", errors="replace") as fh:
                head = fh.read(4096)
        except OSError:
            return 0.0, 0.0
        m = re.search(r"viewBox\s*=\s*['\"]\s*[-\d.]+[\s,]+[-\d.]+[\s,]+([\d.]+)[\s,]+([\d.]+)", head)
        if m:
            with suppress(ValueError):
                return float(m.group(1)), float(m.group(2))
        mw = re.search(r"<svg[^>]*?\bwidth\s*=\s*['\"]([\d.]+)", head, re.I)
        mh = re.search(r"<svg[^>]*?\bheight\s*=\s*['\"]([\d.]+)", head, re.I)
        if mw and mh:
            with suppress(ValueError):
                return float(mw.group(1)), float(mh.group(1))
        return 0.0, 0.0

    @classmethod
    def _svg_png(cls, src):
        """plopfix-468: SVG 그림을 iOS·Mac 앱(UIImage)에서도 바로 보이는 고해상도 PNG 로 바꾼다(캐시)."""
        try:
            mtime = int(os.path.getmtime(src))
        except OSError:
            return None
        d = os.path.join(DATA, "thumbs")
        os.makedirs(d, exist_ok=True)
        key = hashlib.sha1(os.path.realpath(src).encode("utf-8", "replace")).hexdigest()[:16]
        out = os.path.join(d, "svg-%s-%d.png" % (key, mtime))
        if os.path.isfile(out) and os.path.getsize(out) > 8:
            return out
        sw, sh = cls._svg_dims(src)
        tmp = tempfile.mkdtemp(prefix="plopsvg")
        try:
            target = src
            if sw > 0 and sh > sw:
                # qlmanage 는 정사각형 뷰포트 너비에 맞추므로 세로형 SVG 는 정사각형 안에 축소해 아래 잘림을 막는다
                with open(src, "r", encoding="utf-8", errors="replace") as fh:
                    raw = fh.read()
                inner = re.sub(r"^\s*(?:<\?xml[^>]*\?>\s*)?(?:<!DOCTYPE[^>]*>\s*)?", "", raw, flags=re.I)
                scale = 1600.0 / sh
                wrapped = ('<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="1600" viewBox="0 0 1600 1600">'
                           '<g transform="scale(%.6f)">%s</g></svg>' % (scale, inner))
                target = os.path.join(tmp, "tall.svg")
                with open(target, "w", encoding="utf-8") as fh:
                    fh.write(wrapped)
            subprocess.run(["/usr/bin/qlmanage", "-t", "-s", "1600", "-o", tmp, target],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
            pngs = [f for f in os.listdir(tmp) if f.lower().endswith(".png")]
            if not pngs:
                return None
            p = os.path.join(tmp, pngs[0])
            info = subprocess.run(["/usr/bin/sips", "-g", "pixelWidth", "-g", "pixelHeight", p],
                                  capture_output=True, text=True, timeout=10).stdout
            got = dict(re.findall(r"pixel(Width|Height): (\d+)", info))
            pw, ph = int(got.get("Width") or 0), int(got.get("Height") or 0)
            final = p
            if pw > 0 and ph > 0 and sw > 0 and sh > 0:
                if sw > sh:
                    ch = min(ph, max(1, round(pw * sh / sw)))
                    if ch < ph:
                        cropped = os.path.join(tmp, "crop.png")
                        subprocess.run(["/usr/bin/sips", "--cropToHeightWidth", str(ch), str(pw), "--cropOffset", "1", "0", p, "--out", cropped],
                                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=15)
                        if os.path.isfile(cropped) and os.path.getsize(cropped) > 8:
                            final = cropped
                elif sh > sw:
                    cw = min(pw, max(1, round(ph * sw / sh)))
                    if cw < pw:
                        cropped = os.path.join(tmp, "crop.png")
                        subprocess.run(["/usr/bin/sips", "--cropToHeightWidth", str(ph), str(cw), "--cropOffset", "0", "1", p, "--out", cropped],
                                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=15)
                        if os.path.isfile(cropped) and os.path.getsize(cropped) > 8:
                            final = cropped
            with open(final, "rb") as fh:
                sig = fh.read(4)
            if sig != b"\x89PNG":
                return None
            shutil.move(final, out)
            return out
        except Exception:
            return None
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    @classmethod
    def _image_body(cls, src, ctype, raw=False):
        """그림 파일을 응답용 (bytes, content_type) 로 읽는다. SVG 는 앱에서도 바로 보이게 PNG 로 바꾼다(?raw=1 은 원본)."""
        if ctype == "image/svg+xml" and not raw:
            png = cls._svg_png(src)
            if png:
                with suppress(OSError):
                    with open(png, "rb") as fh:
                        return fh.read(), "image/png"
        with open(src, "rb") as fh:
            return fh.read(), ctype

    @classmethod
    def _result_file(cls, rel):
        """결과 경로가 보여 줄 수 있는 파일이면 (진짜 경로, 종류, 형식), 아니면 None."""
        if not rel:
            return None
        return _glanced(("result", worker_mod.WORK_DIR, rel), lambda: cls._look_result(rel))

    @classmethod
    def _look_result(cls, rel):
        if cls.FILE_NO.search(rel):
            return None
        root = os.path.realpath(os.path.join(worker_mod.WORK_DIR, config.workshop()))
        p = os.path.realpath(os.path.join(worker_mod.WORK_DIR, rel))
        if not p.startswith(root + os.sep) or cls.FILE_NO.search(p[len(root):]) or not os.path.isfile(p):
            return None
        if p.startswith(os.path.realpath(DATA) + os.sep):
            return None   # 보안 1130: 플롭 자신의 자료(설정·기기 번호·기록)는 결과로 내주지 않음
        k = cls.FILE_KINDS.get(os.path.splitext(p)[1].lower())
        limit = 100 * 1024 * 1024 if (k and k[0] == "video") else (50 * 1024 * 1024 if (k and k[0] == "audio") else 20 * 1024 * 1024)
        sz = os.path.getsize(p)
        if not k or sz <= 0 or sz > limit:
            return None
        if k[0] == "image" and not cls._valid_image(p):
            return None
        return p, k[0], k[1]

    @classmethod
    def _media_file(cls, cand):
        """소리·영상·그림 전용 파일 검증(플롭-475). 작업실 안이면 우선 허용하고,
        그 밖의 프로젝트 폴더(Documents·Work 등 find.allowed 범위)라도 비밀 파일·data 밖의 미디어 파일이면 허용한다."""
        if not cand:
            return None
        return _glanced(("media", worker_mod.WORK_DIR, str(cand)), lambda: cls._look_media(cand))

    @classmethod
    def _look_media(cls, cand):
        if cls.FILE_NO.search(str(cand)):
            return None
        got = cls._result_file(cand)
        if got:
            return got if got[1] in ("image", "audio", "video", "pdf", "file") else None
        s = os.path.expanduser(str(cand))
        p = os.path.realpath(s if os.path.isabs(s) else os.path.join(worker_mod.WORK_DIR, s))
        if not os.path.isfile(p) or cls.FILE_NO.search(p):
            return None
        if p.startswith(os.path.realpath(DATA) + os.sep):
            return None
        if find is None or not find.allowed(p):
            return None
        k = cls.FILE_KINDS.get(os.path.splitext(p)[1].lower())
        if not k or k[0] not in ("image", "audio", "video", "pdf", "file"):
            return None
        sz = os.path.getsize(p)
        limit = 100 * 1024 * 1024 if k[0] == "video" else (50 * 1024 * 1024 if k[0] == "audio" else 20 * 1024 * 1024)
        if sz <= 0 or sz > limit:
            return None
        if k[0] == "image" and not cls._valid_image(p):
            return None
        return p, k[0], k[1]

    def _send_file_range(self, path, ctype, csp=None, cache="no-store", attachment_name=None):
        """HTTP Range(206 Partial Content)·HEAD·조각 전송으로 소리·영상·그림·문서를 안전하게 보낸다."""
        if ctype.startswith("video/") and not attachment_name:
            with oops.quiet():
                import mediaout
                light = mediaout.phone_video(self, path, os.path.join(DATA, "media_cache"))
                if light:
                    path, ctype = light, "video/mp4"
        try:
            total = os.path.getsize(path)
        except OSError:
            raise Bad(404, "파일을 열지 못했어요.")
        rng = (self.headers.get("Range") or "").strip() if getattr(self, "headers", None) else ""
        start, end, partial = 0, total - 1, False
        if rng.startswith("bytes=") and total > 0:
            spec = rng[6:].split(",", 1)[0].strip()
            m = re.match(r"^(\d*)-(\d*)$", spec)
            if not m or (not m.group(1) and not m.group(2)):
                self.send_response(416)
                self.send_header("Content-Range", "bytes */%d" % total)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            if not m.group(1):
                suf = int(m.group(2))
                if suf <= 0:
                    self.send_response(416)
                    self.send_header("Content-Range", "bytes */%d" % total)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                start = max(0, total - suf)
                end = total - 1
            else:
                start = int(m.group(1))
                end = int(m.group(2)) if m.group(2) else (total - 1)
                if start >= total or start > end:
                    self.send_response(416)
                    self.send_header("Content-Range", "bytes */%d" % total)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                end = min(end, total - 1)
            partial = True
        length = (end - start + 1) if total > 0 else 0
        self.send_response(206 if partial else 200)
        self.send_header("Content-Type", ctype)
        self.send_header("Accept-Ranges", "bytes")
        if partial:
            self.send_header("Content-Range", "bytes %d-%d/%d" % (start, end, total))
        if attachment_name:
            from urllib.parse import quote
            self.send_header("Content-Disposition", "attachment; filename*=UTF-8''" + quote(attachment_name))
        self.send_header("Content-Length", str(length))
        self.send_header("Cache-Control", cache)
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Security-Policy", csp or self.MEDIA_CSP)
        self.end_headers()
        if getattr(self, "command", "GET") == "HEAD" or length <= 0:
            return
        with open(path, "rb") as fh:
            if start:
                fh.seek(start)
            left = length
            while left > 0:
                chunk = fh.read(min(65536, left))
                if not chunk:
                    break
                self.wfile.write(chunk)
                left -= len(chunk)

    @classmethod
    def _explain_file(cls, rel):
        """plopfix-86: 결과 옆의 설명 그림(결과이름-설명.svg/.png)이 있으면 _result_file 과 같은 꼴, 없으면 None."""
        if not rel:
            return None
        stem = os.path.splitext(rel)[0]
        if stem.endswith("-설명"):
            return None   # 결과가 설명 그림 자체
        for ext in (".svg", ".png"):
            f = cls._result_file(stem + "-설명" + ext)
            if f and f[1] == "image":
                return f
        return None

    def r_explain(self, qs, jid):
        j = self._job(jid)
        f = self._explain_file(j["path"])
        if not f:
            raise Bad(404, "설명 그림이 없어요.")
        raw = str(((qs or {}).get("raw") or ["0"])[0]) not in ("0", "", "false")
        body, ctype = self._image_body(f[0], f[2], raw=raw)
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:")
        self.end_headers()
        self.wfile.write(body)

    # ---- 고친 앱의 전후 실제 화면 (plopfix-341). 일하는 AI 가 tools/appshot.mjs 로 찍어 drafts 에 "플롭-번호-전-화면이름.jpg", "…-후-…" 로 둔다.
    SHOT_RX = re.compile(r"^플롭-(\d+)-(전|후)(?:-(.+))?\.(?:jpe?g|png|webp)$", re.I)
    SHOT_MAX = 4
    _SHOTS_AT = (None, {})

    @classmethod
    def _shots(cls, ids):
        """{일 번호: [{"name": 화면 이름, "전": 경로 또는 없음, "후": 경로}, …]}. 프로젝트에는 딸린 미션이 찍은 것도 든다."""
        ids = [int(i) for i in ids if i]
        if not ids:
            return {}
        owner = {r["id"]: r["parent"] for r in STORE.q("SELECT id,parent FROM jobs WHERE parent IN (%s)" % ",".join("?" * len(ids)), tuple(ids))}
        owner.update({i: i for i in ids})
        return cls._shot_pairs(owner, cls._shot_index())

    @classmethod
    def _shot_index(cls):
        """한 요청 안에서만 파일 이름을 모은다. 각 결과의 경로·형식 검사는 그대로 거친다."""
        rel = config.drafts()
        top = os.path.join(worker_mod.WORK_DIR, rel)
        try:   # 폴더에 파일이 생기거나 없어지면 폴더의 고친 때가 바뀐다. 그대로면 앞에 모은 것을 쓴다
            at = (top, os.stat(top).st_mtime_ns)
        except OSError:
            at = None
        if at and cls._SHOTS_AT[0] == at and time.time() * 1e9 - at[1] > 2e9:
            return cls._SHOTS_AT[1]
        try:
            names = os.listdir(top)
        except OSError:
            return {}
        index = {}
        for fn in names:
            m = cls.SHOT_RX.match(unicodedata.normalize("NFC", fn))
            if m:
                index.setdefault(int(m[1]), []).append((m[3] or "", m[2], os.path.join(rel, fn)))
        cls._SHOTS_AT = (at, index)
        return index

    @classmethod
    def _shot_pairs(cls, owner, index):
        found = {}
        for source, target in owner.items():
            for name, side, path in index.get(source, ()):
                f = cls._result_file(path)
                if f:
                    found.setdefault(target, {}).setdefault((source, name), {})[side] = f[0]
        out = {}
        for jid, sets in found.items():
            got = sorted((os.path.getmtime(v.get("전") or v["후"]), k[1], v) for k, v in sets.items() if v.get("후"))   # 찍은 차례대로
            pairs = [dict(v, name=name) for _, name, v in got][:cls.SHOT_MAX]
            if pairs:
                out[jid] = pairs
        return out

    @classmethod
    def _shots_public(cls, jid, pairs):
        def url(n, p, side):
            return "/done/%s/shot/%d%s?v=%d" % (jid, n, side, int(os.path.getmtime(p))) if p else None
        return [{"name": p["name"], "before": url(n, p.get("전"), "b"), "after": url(n, p["후"], "a")} for n, p in enumerate(pairs)]

    def _send_pic(self, body, ctype):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "private, max-age=3600" if ctype != "image/svg+xml" else "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:")
        self.end_headers()
        self.wfile.write(body)

    def r_shot(self, qs, jid, n, side):
        pairs = self._shots([jid]).get(int(jid)) or []
        p = pairs[int(n)].get("전" if side == "b" else "후") if int(n) < len(pairs) else None
        if not p:
            raise Bad(404, "그 화면 사진이 없어요.")
        with open(p, "rb") as fh:
            self._send_pic(fh.read(), self.FILE_KINDS[os.path.splitext(p)[1].lower()][1])

    @classmethod
    def _shots_svg(cls, pairs):
        """전후 화면을 한 장에 붙인 그림(SVG). 세로 화면은 나란히, 가로 화면은 위아래로."""
        parts, y, esc = [], 28, html.escape

        def size(p):
            r = subprocess.run(["/usr/bin/sips", "-g", "pixelWidth", "-g", "pixelHeight", p], capture_output=True, text=True, timeout=10).stdout
            got = dict(re.findall(r"pixel(Width|Height): (\d+)", r))
            return int(got["Width"]), int(got["Height"])

        def put(p, label, x, y, w, size_):
            h = round(w * size_[1] / size_[0])
            with open(p, "rb") as fh:
                data = base64.b64encode(fh.read()).decode()
            parts.append('<text x="%d" y="%d" font-size="22" font-weight="600" fill="#6b6f76">%s</text>' % (x, y + 20, label))
            parts.append('<image x="%d" y="%d" width="%d" height="%d" href="data:%s;base64,%s"/>'
                         % (x, y + 34, w, h, cls.FILE_KINDS[os.path.splitext(p)[1].lower()][1], data))
            parts.append('<rect x="%d" y="%d" width="%d" height="%d" fill="none" stroke="#d9dbdf"/>' % (x, y + 34, w, h))
            return 34 + h
        for p in pairs:
            if p["name"]:
                parts.append('<text x="30" y="%d" font-size="26" font-weight="700" fill="#16181c">%s</text>' % (y + 22, esc(p["name"])))
                y += 44
            sides = [(p[k], lab, size(p[k])) for k, lab in (("전", "전"), ("후", "후")) if p.get(k)]
            if len(sides) == 1:
                sides = [(sides[0][0], "새로 생긴 화면", sides[0][2])]
            if all(s[1] > s[0] for _, _, s in sides):   # 세로 화면
                y += max(put(f, lab, 30 + n * 380, y, 360, s) for n, (f, lab, s) in enumerate(sides)) + 36
            else:
                for f, lab, s in sides:
                    y += put(f, lab, 30, y, 740, s) + 24
                y += 12
        return ('<svg xmlns="http://www.w3.org/2000/svg" width="800" height="%d" viewBox="0 0 800 %d" font-family="Apple SD Gothic Neo, sans-serif">'
                '<rect width="800" height="%d" fill="#ffffff"/>%s</svg>' % (y, y, y, "".join(parts))).encode("utf-8")

    def r_shots(self, qs, jid):
        pairs = self._shots([jid]).get(int(jid))
        if not pairs:
            raise Bad(404, "전후 화면 사진이 없어요.")
        try:
            body = self._shots_svg(pairs)
        except (OSError, KeyError, subprocess.SubprocessError):
            raise Bad(404, "전후 화면 사진을 열지 못했어요.")
        self._send_pic(body, "image/svg+xml")

    def _send_preview(self, qs, path):
        """?preview= 가 붙은 한글 파일(hwp·hwpx)은 그 자리에서 그린 미리 보기로 보낸다(docview). =html 은 쪽 그림 한 장, 그 밖은 PDF. 보냈으면 True."""
        import docview
        how = docview.wanted(qs, path)
        if not how:
            return False
        sorry = "미리 보기를 만들지 못했어요. 내려받아서 한글로 열어 주세요."
        if how == "pdf":
            pdf = docview.preview_pdf(path, DATA)
            if not pdf:
                raise Bad(404, sorry)
            self._send_file_range(pdf, "application/pdf", csp=self.MEDIA_CSP)
            return True
        body = docview.preview_html(path, DATA, os.path.basename(path))
        if not body:
            raise Bad(404, sorry)
        self.send_response(200)
        for k, v in (("Content-Type", "text/html; charset=utf-8"), ("Content-Length", str(len(body))), ("Cache-Control", "no-store"),
                     ("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer"), ("Content-Security-Policy", self.HTML_CSP)):
            self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)
        return True

    def r_job_file(self, qs, jid):
        j = self._job(jid)
        f = self._result_file(j["path"]) or self._media_file(j["path"])
        if not f:
            raise Bad(404, "보여 줄 수 있는 결과 파일이 없어요.")
        path, kind, ctype = f[0], f[1], ("text/html; charset=utf-8" if f[1] == "html" else f[2])
        if self._send_preview(qs, path):
            return
        if kind == "file" or qs.get("download") == ["1"]:
            return self._send_file_range(path, ctype, attachment_name=os.path.basename(path))
        if kind == "image":
            raw = str(((qs or {}).get("raw") or ["0"])[0]) not in ("0", "", "false")
            body, ctype = self._image_body(path, ctype, raw=raw)
            self.send_response(200)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Referrer-Policy", "no-referrer")
            self.send_header("Content-Security-Policy", "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:")
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(body)
            return
        want_play = str(((qs or {}).get("play") or ["0"])[0]) not in ("0", "", "false")
        if kind == "audio" and want_play:
            with oops.quiet():
                import mediaout
                conv = mediaout.playable_audio(path, os.path.join(DATA, "media_cache"))
                if conv:
                    path, ctype = conv
        self._send_file_range(path, ctype, csp=self.HTML_CSP if kind == "html" else self.MEDIA_CSP)

    # ---- 결과 파일의 작은 미리 보기 그림 (v1.6). 맥에 원래 있는 sips, qlmanage 만 씀. 긴 변 600, JPEG, 100KB 아래.
    # html 은 글로 찍지 않고 qlmanage 가 페이지 모양 그대로 그린다 (전에는 코드가 글자로 찍혔음. 이름 v3 = 옛 그림 다시 만들기)
    def _thumb(self, jid, src, kind):
        d = os.path.join(DATA, "thumbs")
        os.makedirs(d, exist_ok=True)
        out = os.path.join(d, "%s-%d-v3.jpg" % (jid, int(os.path.getmtime(src))))
        if os.path.isfile(out) and os.path.getsize(out) > 0:
            return out
        tmp = tempfile.mkdtemp(prefix="plopthumb")
        try:
            base = src
            if kind == "text":
                # 글은 맥의 밝기 설정과 상관없이 흰 바탕에 짙은 큰 글씨로 직접 짠 한 장을 그림으로 만든다 (한 화면에 20줄쯤)
                with open(src, "r", encoding="utf-8", errors="replace") as fh:
                    lines = fh.read(6000).splitlines()[:40]
                rows = []
                for ln in lines:
                    t = html_mod.escape(ln.rstrip()) or "&nbsp;"
                    rows.append('<div class="%s">%s</div>' % ("h" if ln.lstrip().startswith("#") else "l", t))
                page = ('<!doctype html><html><head><meta charset="utf-8"><meta name="color-scheme" content="light only">'
                        '<style>:root{color-scheme:light only}html,body{margin:0;background:#ffffff !important;color:#16181c !important}'
                        'body{padding:5vw 5vw 0;font:400 3.5vw/1.3 -apple-system,"Apple SD Gothic Neo",sans-serif;'
                        'word-break:break-all;overflow:hidden}.h{font-weight:700}.l,.h{white-space:pre-wrap}</style></head><body>'
                        + "".join(rows) + "</body></html>")
                src = os.path.join(tmp, "page.html")
                with open(src, "w", encoding="utf-8") as fh:
                    fh.write(page)
            if kind == "audio":
                return None
            if kind != "image" or src.lower().endswith(".svg"):
                r = subprocess.run(["/usr/bin/qlmanage", "-t", "-s", "600", "-o", tmp, src], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
                pngs = [f for f in os.listdir(tmp) if f.lower().endswith(".png")]
                if pngs:
                    base = os.path.join(tmp, pngs[0])
                elif kind == "video" and devkit.swift("plop-videoshot", VIDEOSHOT):
                    # qlmanage 가 실패한 영상은 내장 videoshot.swift 로 첫 장면을 뽑는다
                    shot_base = os.path.join(tmp, "vshot")
                    vr = subprocess.run(devkit.swift("plop-videoshot", VIDEOSHOT) + [src, shot_base, "1"], capture_output=True, text=True, timeout=30).stdout
                    vinfo = json.loads(vr.strip().splitlines()[-1]) if vr.strip() else {}
                    shots = [s for s in (vinfo.get("shots") or []) if os.path.isfile(s)]
                    if not shots:
                        return None
                    base = shots[0]
                else:
                    return None
            t = os.path.join(tmp, "t.jpg")
            for q in ("70", "50", "35", "20"):
                subprocess.run(["/usr/bin/sips", "-Z", "600", "-s", "format", "jpeg", "-s", "formatOptions", q, base, "--out", t], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
                if os.path.isfile(t) and 0 < os.path.getsize(t) <= 100 * 1024:
                    break
            if not os.path.isfile(t) or os.path.getsize(t) == 0:
                return None
            shutil.move(t, out)
            return out
        except Exception:
            return None
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def r_thumb(self, qs, jid):
        j = self._job(jid)
        pairs = self._shots([j["id"]]).get(j["id"])
        f = (pairs[0]["후"], "image") if pairs else self._result_file(j["path"])   # plopfix-341: 앱을 고친 일은 고친 뒤 화면이 작은 그림
        t = self._thumb(j["id"], f[0], f[1]) if f else None
        if not t:
            raise Bad(404, "미리 보기 그림을 만들 수 없어요.")
        with open(t, "rb") as fh:
            body = fh.read()
        self.send_response(200)
        self.send_header("Content-Type", "image/jpeg")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "private, max-age=3600")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    def r_att(self, qs, day, name):
        """허용한 첨부만 내려준다. 영상의 앞뒤 이동도 결과 파일과 같은 방식으로 처리한다."""
        folder = os.path.join(worker_mod.WORK_DIR, config.workshop(), "첨부", day)
        p = os.path.join(folder, name.replace("-frame-", "-장면-"))
        if os.path.islink(folder) or os.path.islink(p) or not os.path.isfile(p):
            raise Bad(404, "첨부를 찾지 못했어요.")
        ext = name.rsplit(".", 1)[1]
        if ext in ("mp4", "mov", "m4v"):
            return self._send_file_range(p, "video/quicktime" if ext == "mov" else "video/mp4")
        return self._send_file_range(p, "image/" + ("jpeg" if ext == "jpg" else ext),
                                     cache="private, max-age=86400")

    def r_job_act(self, qs, jid, act):
        j = self._job(jid)
        d = self.body(MAX_UPLOAD if act == "followup" else MAX_BODY)
        if act == "cancel":
            if not WORKER.cancel(j["id"]):
                raise Bad(409, "지금은 취소할 수 없어요.")
        elif act == "feedback":  # 이 일은 플롭 자체에 대한 의견: 일에서 빼고 피드백으로 옮긴다 (v1.7)
            if j["status"] not in ("planning", "queued", "running", "failed"):
                raise Bad(409, "아직 끝나지 않은 일만 피드백으로 옮길 수 있어요.")
            fid = STORE.add_feedback(j["raw"] or j["title"], "hub", quiet=True)
            WORKER.cancel(j["id"])
            STORE.note(j["id"], "plop 피드백으로 옮겼어요.", quiet=True)
            STORE.add_talk("hub", "「%s」\n%s" % (j["title"], WORKER.FEEDBACK_NOTE))
            STORE.changed()
            return {"ok": True, "feedback": fid}
        elif act == "retry":
            import execution
            if execution.guarded(execution.current(STORE, j)):
                if not execution.retry(WORKER, j["id"]):
                    raise Bad(409, "지금은 다시 실행할 수 없어요. 필요한 조치를 확인해 주세요.")
                return {"ok": True}
            if j["status"] not in ("failed", "canceled"):
                raise Bad(409, "멈춘 일만 다시 할 수 있어요.")
            if j.get("kind") == "project" and not j.get("followup") and WORKER.retry_project(j["id"]):
                pass   # 미션으로 나눈 일은 끝나지 않은 미션만 다시 한다 (v1.11)
            else:
                # 하던 대화가 남아 있으면 처음부터가 아니라 하던 데서 잇는다
                STORE.update_job(j["id"], status="queued", step=1, error=None,
                                 followup="멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘." if j["session_id"] else None)
        elif act == "rate":  # 끝난 일에 좋아요(1)·별로(-1)·지우기(0). 그 일을 한 AI 의 기록에 남아 다음에 고를 때 쓰인다 (v1.10)
            rate = d.get("rate")
            if isinstance(rate, bool) or rate not in (1, -1, 0):
                raise Bad(400, "rate 는 1(좋아요), -1(별로), 0(지우기) 가운데 하나예요.")
            if j["status"] != "done":
                raise Bad(409, "끝난 일에만 남길 수 있어요.")
            STORE.rate_job(j["id"], rate, kind=WORKER.job_kind(j))
            WORKER.forget_learned()
            return {"ok": True, "rate": rate}
        elif act == "seen":  # plopfix-196: 끝난 일을 열어 봤다. 목록의 '확인 전' 표시가 꺼진다
            return {"ok": True, "changed": STORE.done_seen(j["id"])}
        elif act == "config":  # plopfix-317: 미션·검토 단계 또는 일 단위의 AI·모델·노력 바꾸기
            ok, code, res = WORKER.configure_job(
                j["id"],
                engine=d.get("engine"),
                model=d.get("model"),
                effort=d.get("effort"),
                rerun=bool(d.get("rerun")),
            )
            if not ok:
                raise Bad(code, res)
            return {"ok": True, "job": res}
        elif act == "followup":
            text = d.get("text")
            if not isinstance(text, str) or not text.strip():
                raise Bad(400, "이어서 시킬 말(text)이 비어 있어요.")
            if j["status"] != "done":
                raise Bad(409, "끝난 일에만 이어서 시킬 수 있어요.")
            import execution
            if text.strip() == execution.RETRY:
                if not execution.retry(WORKER, j["id"]):
                    raise Bad(409, "지금은 다시 실행할 수 없어요. 최신 결과를 확인해 주세요.")
                return {"ok": True}
            import roundlog, shipgate
            if text.strip() == roundlog.SHIP_SAY and (shipgate.last_outcome(STORE, j["id"], j) or shipgate.service_transfer(j)):
                raise Bad(409, "이 결과에는 올리기 승인이 필요 없어요. 최신 결과에서 진행 상태를 확인해 주세요.")
            from engines import codex
            if text.strip() == codex.DESKTOP_ACTION:
                if d.get("files"):
                    raise Bad(400, "대화 열기에는 파일을 첨부할 수 없어요.")
                if not codex.open_desktop_thread(j):
                    raise Bad(409, "이 일의 맥 대화를 열지 못했어요. 화면 조작 허용과 대화가 그대로인지 확인해 주세요.")
                STORE.note(j["id"], "맥의 ChatGPT 앱에 같은 대화 열기를 요청했어요. 작업을 다시 보내지 않았어요.")
                return {"ok": True, "opened": True}
            import fixrelease
            if text.strip().startswith(fixrelease.BUTTON):
                if not fixrelease.button(WORKER, j["id"], text.strip()):
                    raise Bad(409, "이미 처리했거나 결과가 바뀌었어요. 최신 결과를 확인해 주세요.")
                return {"ok": True}
            try:   # site-1211(174)
                import siteopts as _so
                _so.set_job(j["id"], d.get("site"))
            except ValueError as e:
                raise Bad(400, str(e))
            except ImportError:
                pass
            if not STORE.requeue_followup(j, text.strip()):
                raise Bad(409, "그사이 이 일의 상태가 바뀌었어요. 다시 해 주세요.")
            with oops.quiet():
                import talkreply
                talkreply.by_me(STORE, j["id"])
            with oops.quiet():
                import dispatch as _disp
                _disp.touch_job_thread(STORE, j["id"])
            STORE.changed()
        WORKER.wake.set()
        return {"ok": True}

    # ---- 내가 확인할 것 (일이 끝나며 남긴 확인 부탁·시안 고르기)
    def _mine(self, mid):
        m = STORE.mine(int(str(mid).lstrip("m")))
        if not m or m["status"] == "handed":
            raise Bad(404, "확인할 것을 찾지 못했어요.")
        return m

    def r_mine(self, qs, mid):
        """확인했음 표시 {"done": bool}."""
        m = self._mine(mid)
        d = self.body()
        if not isinstance(d.get("done"), bool):
            raise Bad(400, "done 은 true 또는 false 여야 해요.")
        STORE.set_mine(m["id"], d["done"])
        return {"ok": True}

    def r_mine_drop(self, qs, mid):
        """확인하지 않고 거둔다(목록에서 빠진다)."""
        m = self._mine(mid)
        self.body()
        STORE.x("UPDATE mine SET status='dropped', done_at=? WHERE id=?", (time.time(), m["id"]))
        STORE.changed()
        return {"ok": True}

    # ---- 방금 한 동작들 (v1.11.3): Mac 화면에 허용 창이 떴을 때 "어느 일에서 뜬 것 같은지"를 화면이 알려 줄 수 있게
    def r_acts(self, qs):
        try:
            sec = max(10, min(3600, int((qs.get("sec") or ["300"])[0])))
        except ValueError:
            sec = 300
        now, acts = time.time(), []
        rows = STORE.q("SELECT * FROM asks WHERE tool_name IS NOT NULL AND COALESCE(decided, created)>? ORDER BY COALESCE(decided, created) DESC LIMIT 12", (now - sec,))
        for a in rows:
            try:
                ti = json.loads(a["tool_input"]) if a["tool_input"] else {}
            except ValueError:
                ti = {}
            ex = permissions.explain(a["cat"] or "command", a["tool_name"], ti, worker_mod.WORK_DIR, mac=bool(a["mac"]))
            at = a["decided"] or a["created"]
            d = {"id": a["id"], "at": datetime.fromtimestamp(at).strftime("%H:%M:%S"), "ago_sec": int(now - at), "status": a["status"],
                 "auto": a["note"] in ("자동 허용", "기억한 허락"), "does": ex.get("does") or []}
            if ex.get("say"):
                d["say"] = ex["say"]
            if a["mac"] or worker_mod.MAC_PAT.search(str(ti.get("command") or "")):
                d["mac"] = True   # Apple 허용 창이 뜰 만한 동작
            job = STORE.ask_job(a["job_id"])
            if job:
                d["job"] = job
            acts.append(d)
        running = [j for j in (STORE.ask_job(r["id"]) for r in STORE.q("SELECT id FROM jobs WHERE status='running' AND (kind IS NULL OR kind!='project') ORDER BY id")) if j]
        return {"acts": acts, "running": running}

    # ---- 나를 기억하기 (aboutme.py)
    def r_me(self, qs):
        return aboutme.listing(STORE)

    def _me_out(self, res):
        if not res.get("ok"):
            raise Bad(404 if "없어요" in str(res.get("why")) else 400, res.get("why") or "기억하지 못했어요.")
        return res

    def r_me_add(self, qs):
        d = self.body()
        if not isinstance(d.get("text"), str):
            raise Bad(400, "기억할 말(text)이 필요해요.")
        return self._me_out(aboutme.add(STORE, d["text"], src="screen", kind=d.get("kind") if isinstance(d.get("kind"), str) else None))

    def r_me_edit(self, qs, iid):
        d = self.body()
        return self._me_out(aboutme.edit(STORE, int(iid), text=d.get("text") if isinstance(d.get("text"), str) else None,
                                         kind=d.get("kind") if isinstance(d.get("kind"), str) else None, pin=d.get("pin") if isinstance(d.get("pin"), bool) else None))

    def r_me_forget(self, qs, iid=None):
        d = self.body()
        if iid is None and d.get("all") is not True:
            raise Bad(400, "all:true 가 필요해요. 하나만 지우려면 /me/번호/forget 으로 보내요.")
        gone = aboutme.forget(STORE, iid=int(iid)) if iid is not None else aboutme.forget(STORE, all=True)
        if iid is not None and not gone:
            raise Bad(404, "그런 기억은 없어요.")
        return {"ok": True, "gone": gone}

    def r_me_undo(self, qs):
        self.body()
        return {"ok": True, "back": aboutme.undo(STORE)}

    def r_me_maybe(self, qs, mid):
        d = self.body()
        if not isinstance(d.get("keep"), bool):
            raise Bad(400, "keep 은 true 또는 false 여야 해요.")
        res = aboutme.decide_maybe(STORE, int(mid), keep=d["keep"])
        if res is None:
            raise Bad(404, "그런 물음은 없어요.")
        return self._me_out(res)

    def r_me_settings(self, qs):
        d = self.body()
        cur = dict(config.get().get("me") or {}) if isinstance(config.get().get("me"), dict) else {}
        if "on" in d:
            if not isinstance(d["on"], bool):
                raise Bad(400, "on 은 true 또는 false 여야 해요.")
            cur["on"] = d["on"]
        if "learn" in d:
            if d["learn"] not in ("auto", "ask", "off"):
                raise Bad(400, "learn 은 auto, ask, off 가운데 하나여야 해요.")
            cur["learn"] = d["learn"]
        config.save({"me": cur})
        STORE.changed()
        return aboutme.listing(STORE)

    # ---- 기억한 허락
    def r_remembered(self, qs):
        return {"items": remember.listing(STORE)}

    def r_remembered_forget(self, qs):
        d = self.body()
        if d.get("all") is True:
            remember.forget(STORE)
        elif isinstance(d.get("sig"), str):
            remember.forget(STORE, d["sig"])
        else:
            raise Bad(400, "sig 또는 all:true 가 필요해요.")
        return {"ok": True}

    # ---- 허락 설정 (v1.8)
    def r_permissions(self, qs):
        out = permissions.overview()
        recent = STORE.q("SELECT k, v FROM kv WHERE k GLOB 'reqperm:entry:*' ORDER BY rowid DESC LIMIT 300")
        for row in recent:
            out.setdefault("level_entries", {}).setdefault(row["k"].split(":")[-1], json.loads(row["v"]))
        out["remembered"] = len(STORE.get("remembered") or {})
        return out

    def r_permissions_set(self, qs):
        d = self.body()
        try:
            patch = permissions.patch(d)
            if patch:
                config.save(patch)
        except ValueError as e:
            raise Bad(400, str(e))
        except (TypeError, AttributeError):   # {"modes": 3} 처럼 꼴이 다른 값
            raise Bad(400, "권한 설정 값의 꼴이 맞지 않아요.")
        if isinstance(d.get("entry_level"), dict):
            # A later explicit per-entry change replaces the original choice.
            STORE.x("DELETE FROM kv WHERE k=?", ("reqperm:entry:%s" % d["entry_level"].get("entry"),))
        if d.get("forget") is True:  # 기억한 허락을 모두 지우고 처음부터
            remember.forget(STORE)
        STORE.changed()
        return self.r_permissions(qs)

    def r_worker(self, qs):
        act = self.body().get("action")
        if act == "restart":   # plopfix-334: 바깥(다른 세션·스크립트)이 다시 켜 달라고 할 때. 바로 끄지 않고 하던 일이 끝나면 다시 켠다
            WORKER.request_restart()
            return {"worker": WORKER.status(), "restart": "pending"}
        if act == "stop_all":   # jobctl-1211 361: 도는 일·기다리는 일 모두 그만두고 일꾼 멈춤
            import jobctl
            return jobctl.stop_all(STORE, WORKER)
        if act not in ("pause", "resume"):
            raise Bad(400, "action 은 pause, resume, restart, stop_all 가운데 하나여야 해요.")
        STORE.set("paused", act == "pause")
        if act == "resume":
            WORKER.paused_until = 0
            WORKER.resting.clear()
            with oops.quiet():
                talkretry.wake(reset_gap=True)
        WORKER.wake.set()
        return {"worker": WORKER.status()}

    def r_usage_detail(self, qs):
        return usage.detail(STORE, (qs.get("days") or ["7"])[0])

    def r_usage_refresh(self, qs):
        d = self.body()
        with oops.quiet():
            import aiusage
            if d.get("sync"):
                aiusage.refresh(STORE, force_account=True)
                return {"ok": True, "refreshing": False}
            threading.Thread(target=aiusage.refresh, args=(STORE,), kwargs={"force_account": True}, daemon=True).start()
        return {"ok": True, "refreshing": True}


    # ---- 엔진 (어느 AI 가 무엇을 맡는지)
    def r_engines(self, qs):
        out = WORKER.engines_state()
        if (qs.get("models") or [""])[0]:
            for e in out["engines"]:
                eng = engines.get(e["name"])
                if eng and e["ok"]:
                    try:
                        e["models"] = eng.conf.get("models") or eng.models()
                    except Exception as exc:
                        oops.note(exc)
                        e["models"] = []
        if (qs.get("models") or [""])[0]:   # cfgnow-1203 고르는 창에 보일 쉬운 말(choices·rest·off_why)
            with oops.quiet():
                import modelchoice
                modelchoice.decorate(out["engines"], WORKER, engines.get)
        if config.error():
            out["config_error"] = config.error()
        return out

    def r_engines_set(self, qs):
        d = self.body()
        roles, rt, cards = d.get("roles"), d.get("route"), d.get("cards")
        patch = {}
        if rt is not None:  # 고르는 방식 (v1.9): {"mode": "best"|"order", "save": "quality"|"balance"|"save", "learn": true|false (v1.10)}
            if (not isinstance(rt, dict) or not rt or rt.get("mode", "best") not in ("best", "order")
                    or rt.get("save", "balance") not in ("quality", "balance", "save") or not isinstance(rt.get("learn", True), bool)
                    or rt.get("missions", "big") not in ("off", "big", "always") or rt.get("council", "big") not in ("off", "big", "always")
                    or rt.get("council_style", "review") not in ("review", "both")):
                raise Bad(400, "route 는 {\"mode\": \"best\" 또는 \"order\", \"save\": \"quality\"·\"balance\"·\"save\", \"learn\": true·false, "
                               "\"missions\"·\"council\": \"off\"·\"big\"·\"always\", \"council_style\": \"review\"·\"both\"} 로 적어요.")
            cur_rt = dict(route.settings())
            cur_rt.update({k: rt[k] for k in ("mode", "save", "learn", "missions", "council", "council_style") if k in rt})
            patch["route"] = cur_rt
        if cards is not None:  # AI 능력 카드 고치기 (v1.10): {"cards": {"엔진 이름": {"level": 3, "web": false, "good": ["write"], ...} 또는 null}}
            if not isinstance(cards, dict) or not cards:
                raise Bad(400, "cards 는 {\"엔진 이름\": {\"level\": 1~5, \"web\"·\"tools\"·\"see\"·\"hear\": true·false, \"context\": 천 토큰, \"note\": \"...\", \"good\": [...]}} 로 적어요.")
            engs = copy.deepcopy(config.get().get("engines") or {})
            for name, c in cards.items():
                if not engines.get(name):
                    raise Bad(400, "모르는 엔진이에요: %s" % name)
                conf = engs.setdefault(name, {})
                if c is None:   # 고친 것을 모두 지우고 스스로 알아낸 값으로 돌아간다
                    conf.pop("card", None)
                    conf.pop("good", None)
                    continue
                if not isinstance(c, dict):
                    raise Bad(400, "카드는 {\"level\": 3, ...} 꼴이거나 null 이어야 해요.")
                card = dict(conf.get("card") or {}) if isinstance(conf.get("card"), dict) else {}
                for k, v in c.items():
                    if k == "good":
                        if v is None:
                            conf.pop("good", None)
                        elif isinstance(v, list) and all(x in route.TRAITS for x in v):
                            conf["good"] = list(v)
                        else:
                            raise Bad(400, "good 은 다음 가운데 고른 목록이에요: %s" % " ".join(route.TRAITS))
                    elif k not in route.CARD_KEYS:
                        raise Bad(400, "카드에 적을 수 있는 것은 %s, good 이에요." % ", ".join(route.CARD_KEYS))
                    elif v is None:
                        card.pop(k, None)
                    elif k in ("web", "tools", "see", "hear") and isinstance(v, bool):
                        card[k] = v
                    elif k == "level" and isinstance(v, int) and not isinstance(v, bool) and 1 <= v <= 5:
                        card[k] = v
                    elif k == "context" and isinstance(v, (int, float)) and not isinstance(v, bool) and 0 < v <= 100000:
                        card[k] = int(v)
                    elif k == "note" and isinstance(v, str):
                        card[k] = v.strip()[:200]
                    else:
                        raise Bad(400, "%s 값이 맞지 않아요. level 은 1~5, web·tools·see·hear 는 true·false, context 는 천 토큰 수예요." % k)
                if card:
                    conf["card"] = card
                else:
                    conf.pop("card", None)
                if not conf and name in engines.BUILTIN:
                    engs.pop(name)
            patch["engines"] = engs
        if roles is None and patch:
            roles = {}
        elif not isinstance(roles, dict) or not roles:
            raise Bad(400, "roles 가 필요해요. 예: {\"roles\": {\"work\": [\"claude\", \"local\"]}}")
        cur = {k: list(v) for k, v in config.get()["roles"].items()}
        for role, refs in roles.items():
            if not re.match(r"^(plan|talk|work)(:[a-z]+)?$", str(role)) or not isinstance(refs, list) or not refs:
                raise Bad(400, "역할 이름은 plan, talk, work 이고 값은 엔진 이름 목록이어야 해요.")
            for r in refs:
                try:
                    name = config._ref(r)["engine"]
                except ValueError:
                    raise Bad(400, "엔진은 \"이름\" 또는 \"이름:모델\" 로 적어요.")
                if not engines.get(name):
                    raise Bad(400, "모르는 엔진이에요: %s" % name)
            cur[role] = refs
        if roles:
            patch["roles"] = cur
        try:
            config.save(patch)
        except (ValueError, OSError) as e:
            raise Bad(400, "설정을 저장하지 못했어요: %s" % str(e)[:120])
        STORE.changed()
        return WORKER.engines_state()

    # ---- v1.13 바깥 연결: 캘린더·메일·드라이브 연결 상태, 클라우드 작업 현황
    def r_connectors(self, qs):
        return connectors.status()

    def r_connectors_set(self, qs):
        d = self.body()
        if d.get("refresh"):
            connectors.refresh_if_old(force=True)
        if isinstance(d.get("off"), list):
            cur = config.get().get("connectors") if isinstance(config.get().get("connectors"), dict) else {}
            try:
                config.save({"connectors": dict(cur, off=[k for k in d["off"] if k in connectors.KINDS])})
            except (ValueError, OSError) as e:
                raise Bad(400, "설정을 저장하지 못했어요: %s" % str(e)[:120])
        STORE.changed()
        return dict(connectors.status(), refreshing=bool(d.get("refresh")))

    # ---- 키 보관소 (플롭-511 → vault-1210): 목록 보기, 키 맡기기·빼기·쓰는 법 바꾸기, 옛 키 파일 옮기기, 평문 사본 치우기.
    # 값은 어떤 주소로도 돌려주지 않는다. 쓰기는 Mac 안에서만(바깥은 로그인 확인을 막는 쪽으로 켠 때만), 치우기는 Mac 안에서만.
    def r_keybox(self, qs):
        import keybox
        out = dict(keybox.status(), can_write=self.keybox_can_write())
        if keylend:
            st = keylend.key_stats()
            for r in out["keys"]:
                r.update(st.get(r["name"]) or {})
        return out

    def keybox_can_write(self):
        """Mac 안에서는 늘. 바깥(터널)에서는 로그인 확인을 막는 쪽(enforce)으로 켜 둔 때만."""
        if not self.via_tunnel() and self.client_address[0] in ("127.0.0.1", "::1"):
            return True
        try:
            return self.via_tunnel() and access_guard.conf()["mode"] == "enforce"
        except Exception:
            return False

    def r_keybox_set(self, qs):
        import keybox
        d = self.body()
        if str(d.get("action") or "") == "test":   # 958-1211 키 시험: 값이 나가지 않는 읽기 한 번이라 폰에서도
            import keylend
            try:
                t = keylend.test_key(d.get("name"))
            except keybox.KeyboxError as e:
                raise Bad(400, str(e))
            STORE.changed()
            out = {"ok": True, "test": t}
            out.update(self.r_keybox(qs))
            return out
        if not self.keybox_can_write():
            raise Bad(403, "키 맡기기와 빼기는 Mac 에서 해 주세요(바깥 로그인 확인을 켜면 폰에서도 돼요).")
        act = str(d.get("action") or "")
        lst = lambda k: d.get(k) if isinstance(d.get(k), list) else None
        try:
            if act == "put":
                row = keybox.put(d.get("name"), d.get("value"), hosts=lst("hosts"))
                if any(k in d for k in ("auth", "ask", "limit")):
                    row = keybox.set_policy(row["name"], auth=d.get("auth"), ask=d.get("ask"), limit=d.get("limit"))
                out = {"ok": True, "key": row}
            elif act == "remove":
                keybox.remove(d.get("name"))
                out = {"ok": True}
            elif act in ("hosts", "policy"):
                out = {"ok": True, "key": keybox.set_policy(d.get("name"), hosts=lst("hosts"), auth=d.get("auth"),
                                                            ask=d.get("ask"), limit=d.get("limit"))}
            elif act == "migrate":
                out = dict(keybox.migrate(), ok=True)
            elif act == "clean":   # 평문 사본 지우기: 되돌릴 수 없으니 Mac 안에서, 확인 글과 함께만
                if self.via_tunnel() or d.get("confirm") != "평문 사본 지우기":
                    raise Bad(403, "평문 사본 지우기는 Mac 에서 confirm 글과 함께만 할 수 있어요.")
                paths = [c["path"] for c in keybox.plain_copies() if c["safe"] and (not lst("names") or c["name"] in d["names"])]
                out = dict(keybox.clean(paths), ok=True)
            else:
                raise Bad(400, "action 은 put, remove, policy, test, migrate, clean 가운데 하나여야 해요.")
        except keybox.KeyboxError as e:
            raise Bad(400, str(e))
        STORE.changed()
        out.update(self.r_keybox(qs))
        return out

    def r_cloud(self, qs):
        return cloud.summary()

    def a_sessions(self, qs):
        """바깥 알리미가 클라우드 작업 목록을 보낸다. 에이전트 열쇠가 있어야 한다(Mac 안에서는 열쇠 없이)."""
        d = self.body()
        self.guard_agent(d.get("agent"))
        try:
            n = cloud.put(d["agent"], d.get("items"), every=d.get("every"))
        except ValueError as e:
            raise Bad(400, str(e))
        STORE.changed()
        return {"ok": True, "count": n}

    # ---- 메신저: 에이전트 쪽
    def guard_agent(self, agent):
        if not isinstance(agent, str) or not AGENT_ID.match(agent):
            raise Bad(400, "agent 이름은 영문·숫자·-_ 로 40자까지예요.")
        local = not self.via_tunnel() and self.client_address[0] in ("127.0.0.1", "::1")
        if local and config.get().get("agents_local_open", True):
            return
        key = self.headers.get("X-Agent-Key") or ""
        try:
            with open(os.path.join(DATA, "agents", agent + ".key"), encoding="utf-8") as f:
                real = f.read().strip()
        except OSError:
            real = ""
        if not key or not real or not hmac.compare_digest(key.encode("utf-8"), real.encode("utf-8")):
            raise Bad(401, "에이전트 키가 맞지 않아요.")

    def a_send(self, qs):
        d = self.body()
        self.guard_agent(d.get("agent"))
        text = d.get("text")
        if not isinstance(text, str) or not text.strip():
            raise Bad(400, "보낼 글(text)이 비어 있어요.")
        kind = d.get("kind") if d.get("kind") in ("info", "report", "alert", "ask") else "info"
        opts = [str(o)[:60] for o in d["options"][:8]] if isinstance(d.get("options"), list) else None
        ttl = d.get("ttl") if isinstance(d.get("ttl"), (int, float)) and d["ttl"] > 0 else None
        label = str(d["label"])[:40] if isinstance(d.get("label"), str) and d["label"].strip() else (config.get().get("agents") or {}).get(d["agent"], {}).get("label")
        mid = STORE.msg_send(d["agent"], text.strip()[:16000], kind=kind, options=opts, wait=bool(d.get("wait")) or bool(opts), ttl=ttl,
                             label=label, reply_to=d.get("reply_to") if isinstance(d.get("reply_to"), int) else None,
                             card=card_mod.clean_card(d.get("card")), quiet=bool(d.get("quiet")) and kind in ("info", "report"),
                             nid=self._nid(d))
        return {"id": mid}

    @staticmethod
    def _nid(d):
        """notif-1217: 보낸 쪽이 붙인 알림 이름(같은 이름 새 알림이 앞의 것을 갈아 끼움, /agent/settle 로 거둠)."""
        n = d.get("nid")
        return n if isinstance(n, str) and re.fullmatch(r"[A-Za-z0-9._:-]{1,80}", n) and not n.startswith(("msg-", "ask-", "done-", "mine-", "brief-")) else None

    def a_settle(self, qs):
        """notif-1217: 기다림이 끝났어요 {agent, nid} → 그 기다림 알림을 거둔다(읽음, 칸 log). 거둔 수."""
        d = self.body()
        self.guard_agent(d.get("agent"))
        nid = self._nid(d)
        if not nid:
            raise Bad(400, "nid 가 필요해요.")
        return {"settled": STORE.msg_settle(d["agent"], nid)}

    def a_today(self, qs):
        """에이전트가 오늘 자료를 보낸다 (card.py 맨 위 설명). 같은 날 다시 보내면 그 에이전트 몫만 바뀐다."""
        d = self.body()
        self.guard_agent(d.get("agent"))
        day = d.get("day") if isinstance(d.get("day"), str) and card_mod.DAY.match(d["day"]) else datetime.now().strftime("%Y-%m-%d")
        data = card_mod.clean_today(d)
        label = str(d["label"])[:40] if isinstance(d.get("label"), str) and d["label"].strip() else (config.get().get("agents") or {}).get(d["agent"], {}).get("label")
        STORE.today_put(d["agent"], day, data, label=label)
        return {"ok": True, "day": day, "kept": sorted(data)}

    def r_today(self, qs):
        day = (qs.get("day") or [""])[0]
        return STORE.today_get(day if card_mod.DAY.match(day or "") else None)

    def _own_msg(self, mid):
        r = STORE.q("SELECT agent FROM msgs WHERE id=? AND dir='in'", (int(mid),))
        if not r:
            raise Bad(404, "그 말을 찾지 못했어요.")
        self.guard_agent(r[0]["agent"])

    def a_reply(self, qs, mid):
        self._own_msg(mid)
        wait = min(60, float((qs.get("wait") or ["0"])[0] or 0))
        return STORE.msg_answer(int(mid), wait)

    def a_inbox(self, qs):
        agent = (qs.get("agent") or [""])[0]
        self.guard_agent(agent)
        after = int((qs.get("after") or ["0"])[0] or 0)
        wait = min(60, float((qs.get("wait") or ["0"])[0] or 0))
        msgs = STORE.msg_inbox(agent, after, wait)
        return {"msgs": msgs, "next": msgs[-1]["id"] if msgs else after}

    def a_typing(self, qs):
        d = self.body()
        self.guard_agent(d.get("agent"))
        STORE.agent_set(d["agent"], typing=(time.time() + 8) if d.get("on", True) else 0)
        return {"ok": True}

    def a_commands(self, qs):
        d = self.body()
        self.guard_agent(d.get("agent"))
        cmds = [{"cmd": str(c.get("cmd"))[:40], "desc": str(c.get("desc") or "")[:80]} for c in d.get("commands") or [] if isinstance(c, dict) and c.get("cmd")][:40]
        f = {"commands": cmds}
        if isinstance(d.get("label"), str) and d["label"].strip():
            f["label"] = d["label"].strip()[:40]
        STORE.agent_set(d["agent"], **f)
        return {"ok": True}

    # ---- 메신저: 사용자 쪽 (화면, 앱)
    def r_msg(self, qs):
        d = self.body(MAX_UPLOAD)
        agent, text = d.get("agent"), d.get("text")
        if not isinstance(agent, str) or not AGENT_ID.match(agent):
            raise Bad(400, "agent 가 필요해요.")
        if not isinstance(text, str) or not text.strip():
            raise Bad(400, "보낼 글(text)이 비어 있어요.")
        mid = STORE.msg_reply(agent, text.strip(), reply_to=d.get("reply_to") if isinstance(d.get("reply_to"), int) else None, option=d.get("option"))
        if mid is None:
            raise Bad(404, "그런 에이전트나 말이 없어요.")
        return {"id": mid}

    def r_msg_reply(self, qs, mid):
        d = self.body(MAX_UPLOAD)
        r = STORE.q("SELECT * FROM msgs WHERE id=? AND dir='in'", (int(mid),))
        if not r:
            raise Bad(404, "그 말을 찾지 못했어요.")
        opts = json.loads(r[0]["options"]) if r[0]["options"] else []
        option = d.get("option")
        text = d.get("text")
        if isinstance(option, int) and 0 <= option < len(opts):
            text = text if isinstance(text, str) and text.strip() else opts[option]
        elif option is not None:
            raise Bad(400, "option 은 보기의 번호(0부터)여야 해요.")
        if not isinstance(text, str) or not text.strip():
            raise Bad(400, "답(text 또는 option)이 필요해요.")
        reply = STORE.msg_reply(r[0]["agent"], text.strip(), reply_to=int(mid), option=option)
        if reply is None:
            raise Bad(409, "이미 답했거나 끝난 물음이에요.")
        return {"id": reply}

    def r_msg_read_one(self, qs, mid):
        self.body()
        STORE.msg_read(mid=int(mid))
        return {"ok": True}

    def r_msg_read(self, qs):
        d = self.body()
        STORE.msg_read(d.get("agent") if isinstance(d.get("agent"), str) else None)
        return {"ok": True}

    def r_msgs(self, qs):
        agent = (qs.get("agent") or [""])[0] or None
        n = max(1, min(300, int((qs.get("n") or ["100"])[0] or 100)))
        return {"msgs": STORE.msg_list(n, agent), "agents": STORE.agent_list()}

    # ---- 조작판 (로컬 모델 서버, 원격 제어 등을 켜고 끄기)
    def r_controls(self, qs):
        out = {"controls": controls.listing(fresh=bool((qs.get("fresh") or [""])[0])), "llm_now": controls.llm_now()}
        with oops.quiet():
            import storage  # 12-03 설정 > 저장 공간: Mac 저장 공간·메모리·정리 상태(읽기만)
            out["storage"] = storage.snapshot()
        return out

    def r_control_run(self, qs, cid, action):
        d = self.body()
        if action == "watch":   # plopfix-151: 꺼지면 알림 켜기/끄기 {on: bool}
            ids = controls.watch_set(cid, bool(d.get("on")))
            if ids is None:
                raise Bad(404, "그런 항목은 없어요.")
            STORE.set("watch_controls", ids)
            return {"ok": True, "watch": cid in ids}
        ok, why = controls.run(cid, action, done=lambda *a: (push("controls", json.dumps({"controls": controls.listing(fresh=True)}, ensure_ascii=False)), _dirty.set()))
        if not ok:
            raise Bad(409, why)
        return {"ok": True, "started": True}

    # ---- 안쪽 통로 (Mac 안의 다른 조각용)
    def i_ask_new(self, qs):
        d = self.body()
        job_id = d.get("job_id") if isinstance(d.get("job_id"), int) else None
        j = STORE.job(job_id) if job_id else None
        if d.get("tool_name"):  # AI 의 허락 요청 (approve.py, engines/base.ask_plop)
            if isinstance(d.get("outside"), dict):  # 플롭 밖에서 도는 AI 세션의 허락 요청 (tools/ai_hook.py, v1.11.6)
                app = d["outside"].get("app")
                if not isinstance(app, str) or app not in permissions.OUTSIDE_APPS:
                    return {"status": "pass"}
                # The same per-engine preference is used by a terminal and by a job inside plop.
                with permmode.bound(None, {"engine": "gemini" if app == "agy" else app}):
                    return self._outside_ask(d)
            with permmode.bound(job_id, j):   # perm-1210 이 일(또는 프로젝트)에 따로 정한 단계
                return self._tool_ask(d, job_id, j)
        with permmode.bound(job_id, j):
            for k in ("kind", "title", "what"):
                if not isinstance(d.get(k), str) or not d[k].strip():
                    raise Bad(400, "%s 가 필요해요." % k)
            if d["kind"] not in ("파일", "명령", "설치", "보내기", "Mac에서 직접"):
                raise Bad(400, "kind 는 파일, 명령, 설치, 보내기, Mac에서 직접 중 하나여야 해요.")
            if permmode.effective() == "read":
                return {"status": "denied", "message": "읽기 전용으로 요청한 일이에요."}
            important = permmode.effective() == "super" and super_check.important_text(
                d["kind"], d["title"] + "\n" + d["what"])
            if not important and not d.get("mac") and (
                    (permissions.allow_every() and d["kind"] != "Mac에서 직접")
                    or (permissions.free_level() == "most" and d["kind"] in ("파일", "명령"))):
                stop = permissions.every_stop_text(d["title"] + "\n" + d["what"])
                now = time.time()
                aid = STORE.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,note,blocking,created,decided) VALUES(?,?,?,?,?,0,?,?,0,?,?)",
                              (job_id, d["kind"], d["title"][:120], d["what"][:400], str(d.get("from") or (j["title"] if j else "플롭"))[:80],
                               "denied" if stop else "allowed", stop or "모두 맡기기: 자동 허용", now, now))
                return {"id": aid, "status": "denied", "message": stop} if stop else {"id": aid, "status": "allowed"}
            if lastask.on(STORE, job_id, j):   # super-end-1225 글로만 온 확인도 마지막 카드로
                ti = {k: d[k] for k in ("kind", "title", "what")}
                ok = lastask.take(STORE, job_id, "확인", ti, "/")
                say = None if ok else lastask.defer(STORE, job_id, "확인", ti, "/", d["title"], "", d["what"], out=d["kind"] == "보내기", checking=WORKER.checking(job_id),
                                                              redo="같은 제목과 내용으로 다시 확인을 구하고, 허락되면 한다")
                now = time.time()
                aid = STORE.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,note,blocking,created,decided) VALUES(?,?,?,?,?,0,?,?,0,?,?)",
                              (job_id, d["kind"], d["title"][:120], d["what"][:400], j["title"][:80], "allowed" if ok else "denied",
                               "마지막 확인에서 이번만 허락" if ok else lastask.NOTE, now, now))
                return {"id": aid, "status": "allowed"} if ok else {"id": aid, "status": "denied", "message": say}
            timeout = d.get("timeout", self._ask_wait(job_id) * 60)
            aid = STORE.add_ask(super_check.IMPORTANT if important else d["kind"], d["title"][:120], d["what"][:400], str(d.get("from") or (j["title"] if j else "플롭"))[:80],
                                mac=bool(d.get("mac")) or d["kind"] == "Mac에서 직접", job_id=job_id,
                                timeout=timeout if isinstance(timeout, (int, float)) and timeout > 0 else None,
                                more={k: str(d[k])[:300] for k in ("say", "if_yes", "if_no") if isinstance(d.get(k), str) and d[k].strip()} or None)
        return {"id": aid}

    def _outside_ask(self, d):
        """플롭 밖에서 도는 AI 세션(Claude Code, Codex)의 허락 요청에 허락 설정대로 대신 답한다. (v1.11.6, 12-23 카드 없앰)
        모두 맡기기로 통과시키거나 안전선으로 거절할 수 있는 것만 정하고, 나머지는 status "pass" 로 그 AI 의 원래 물음 창에 맡긴다."""
        name = str(d["tool_name"])[:200]
        ti = d.get("tool_input") if isinstance(d.get("tool_input"), dict) else {}
        o = d["outside"]
        app = str(o.get("app") or "")
        app = app if app in permissions.OUTSIDE_APPS else "ai"
        label = permissions.OUTSIDE_APPS.get(app, "AI")
        cwd = str(o.get("cwd") or "")[:400]
        wd = worker_mod.WORK_DIR
        kind, title, what, mac = worker_mod.describe_ask(name, ti)
        try:
            cat, _ = permissions.classify(name, ti, cwd if os.path.isdir(cwd) else wd)
        except Exception:
            cat = "unclear"
        raw = json.dumps(ti, ensure_ascii=False)
        if len(raw) > 60000:
            ti, raw = {"command": str(ti.get("command") or "")[:4000]} if ti.get("command") else {}, "{}"
        pub = permissions.public(cat)
        where = os.path.basename(cwd.rstrip("/")) or "?"
        frm = ("%s 세션 · %s" % (label, where))[:80]
        if name == "Bash" and not mac:
            kind = permissions.KINDS.get(cat, "명령")
            title = permissions.TITLES.get(cat, title if kind == "명령" and cat in ("command", "unclear") else "이 명령을 실행해도 될까요")
        skip = None
        if app == "agy" and (o.get("preflight") is not True or name != "Bash"
                             or ti.get("command") not in ("pwd", "ls", "ls -a", "ls -l", "ls -la", "ls -al")
                             or not os.path.isabs(cwd) or not os.path.isdir(cwd)
                             or permissions._blocked(os.path.realpath(cwd))):
            return {"status": "pass"}
        if not config.get().get("outside_asks", True):
            skip = "설정에서 꺼 둠"
        elif name in permissions.OUTSIDE_LOCAL:
            skip = "고르거나 답해야 하는 물음"
        elif cat == "lifeline":
            skip = "Claude·plop·바깥 연결 끄기"
        elif permissions.about_plop(name, ti):
            skip = "plop 자신을 건드림"
        if skip:   # 플롭에서는 허용할 수 없다: 그 AI 가 Mac 화면에서 직접 묻는다
            now = time.time()
            aid = STORE.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,tool_name,tool_input,note,blocking,created,decided,cat) VALUES(NULL,?,?,?,?,0,'passed',?,?,?,0,?,?,?)",
                          (kind, title, what, frm, name, raw, "Mac 에서 직접 묻기: " + skip, now, now, pub))
            return {"id": aid, "status": "pass", "why": skip}
        stop = permissions.every_stop(cat, name, ti) if permissions.stop_on() and permissions.mode(cat) == "allow" else None
        if stop:   # 모두 맡기기의 안전선: 묻지 않고 거절 (2026-11-30)
            now = time.time()
            aid = STORE.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,tool_name,tool_input,note,blocking,created,decided,cat) VALUES(NULL,?,?,?,?,0,'denied',?,?,?,0,?,?,?)",
                          (kind, title, what, frm, name, raw, "모두 맡기기: 안전선", now, now, pub))
            return {"id": aid, "status": "denied", "message": stop}
        # A PreToolUse probe runs before the CLI decides if a question is needed.
        # Never create a second approval prompt or upgrade an unknown command.
        if app == "agy" and not autoallow.readonly(ti.get("command", "")):
            return {"status": "pass"}
        important = permmode.effective() == "super" and super_check.check(cat, name, ti, cwd or wd)[0] != "allow"
        if not important and cat != "unclear" and permmode.at_least("auto") and permissions.mode(cat) == "allow" and (
                permmode.effective() == "super" or not (review and review.wants(cat, name, ti))):   # perm-1210 밖 세션: Auto 는 조심할 일만 그 자리 사람에게 묻는다
            now = time.time()
            aid = STORE.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,tool_name,tool_input,note,blocking,created,decided,cat) VALUES(NULL,?,?,?,?,0,'allowed',?,?,?,0,?,?,?)",
                          (kind, title, what, frm, name, raw, "모두 맡기기: 자동 허용", now, now, pub))
            return {"id": aid, "status": "allowed"}
        return {"status": "pass"}   # 사람이 정할 물음은 카드로 올리지 않고 그 AI 의 창에 맡긴다 (12-23 사용자)

    def _ask_wait(self, job_id):
        """이 일의 카드를 몇 분 기다릴까. 바깥 신호로 시작한 일은 앞에 사람이 없을 때가 많아 짧게 기다리고 다른 길로 이어 간다."""
        if job_id and WORKER and WORKER.checking(job_id):
            return permissions.ask_wait_min(check=True)
        if not job_id or permmode.LOOKUP(job_id).get("src") not in permmode.OUTSIDE_SRC:
            return permissions.ask_wait_min()
        missed = STORE.q("SELECT 1 FROM asks WHERE job_id=? AND status='expired' LIMIT 1", (job_id,))
        return permissions.ask_wait_min(outside=True, missed=len(missed))

    def _tool_ask(self, d, job_id, j):
        """허락 설정(permissions)에 따라 통과시키거나, 카드로 묻거나, 거절한다. (v1.8)"""
        name = str(d["tool_name"])
        ti = d.get("tool_input") if isinstance(d.get("tool_input"), dict) else {}
        wd = worker_mod.WORK_DIR
        kind, title, what, mac = worker_mod.describe_ask(name, ti)
        frm = j["title"] if j else "플롭"
        lvl = autoallow.level(DATA)
        auto_ok = name == "Bash" and not mac and autoallow.check(ti.get("command"), wd, lvl)
        try:
            here = d.get("cwd") if isinstance(d.get("cwd"), str) and os.path.isabs(d["cwd"]) else None
            cat, sigs = permissions.classify(name, ti, wd, auto_ok=auto_ok, cwd=here, job=job_id)
            if cat == "read_out" and j:   # 그 일이 맡은 폴더를 읽는 것은 일의 한 부분이다
                own = workfolders.own_dirs(STORE, j)
                if own:
                    cat, sigs = permissions.classify(name, ti, wd, auto_ok=auto_ok, own=own, cwd=here, job=job_id)
        except Exception:  # 종류를 정하다 문제가 생기면 묻는 쪽으로
            cat, sigs = "unclear", None
        how = permissions.mode(cat)
        if lvl == "off" and how in ("allow", "remember"):
            how, sigs = "ask", None  # 설정 파일이 깨졌거나 auto-allow.txt 가 off: 모두 묻는다
        if mac and how != "block" and not permissions.allow_every():
            how, sigs = "ask", None  # Apple 보안 창이 뜨는 동작은 Mac 앞에 있을 때만 되므로 늘 알린다
        if name == "Bash" and not mac:  # 종류를 알면 제목을 그 종류에 맞춘다
            kind = permissions.KINDS.get(cat, "명령")
            title = permissions.TITLES.get(cat, title if kind == "명령" and cat in ("command", "unclear") else "이 명령을 실행해도 될까요")
        with oops.quiet():   # v1.13 바깥 연결: 연결된 서비스의 도구는 무엇을 하는지 풀어서 보여 준다
            what = connectors.describe(name, ti) or what
            if cat == "outbox":
                kind, title = "보내기", permissions.TITLES["outbox"]
        raw = json.dumps(d.get("tool_input"), ensure_ascii=False)
        pub = permissions.public(cat)

        told = name == "Bash" and sendgate.sends(ti.get("command"), d.get("cwd") or wd, job_id)   # 앱을 시켜 남에게 보내기: 받는 사람을 카드로 보여 준다(Super 도)
        dark_why, posted = None, False
        if told and how != "block":
            how, sigs = "ask", None
            if told == "send" or sendgate.APPS.search(str(ti.get("command"))):   # 속을 못 읽은 것뿐이면 '보내기'라고 하지 않는다
                kind, title, cat, pub = "보내기", permissions.TITLES["outbox"], "outbox", permissions.public("outbox")
            elif cat != "unclear":   # 보내는 것은 안 보였다: 그 명령의 종류 그대로 두고, 묻는 까닭만 바로 말한다
                dark_why = "plop 이 이 명령 속을 다 읽지 못해서, 실행해도 되는지 물어요."
        elif how != "block" and sendgate.posts(name, ti, DATA, d.get("cwd") or wd, job_id):
            told, posted, how, sigs, kind, title, cat, pub = True, True, "ask", None, "보내기", "누구나 여는 주소로 올려도 될까요", "send", permissions.public("send")

        def record(status, note, sig=None):
            now = time.time()
            aid = STORE.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,tool_name,tool_input,note,blocking,created,decided,sig,cat) VALUES(?,?,?,?,?,0,?,?,?,?,1,?,?,?,?)",
                          (job_id, kind, title, what, frm, status, name, raw, note, now, now, sig, pub))
            if job_id:
                STORE.note(job_id, note + ": " + what[:120], quiet=True)
            return aid

        stop = permissions.every_stop(cat, name, ti) if how == "allow" and permissions.stop_on() else None
        strong = permmode.effective() == "super"
        decision, why = super_check.check(cat, name, ti, d.get("cwd") or wd) if strong else (None, None)
        tell = super_check.TELL.get(why)
        shut = chromegate.stop(job_id, name, ti, str(d.get("call") or "")) if strong and how != "block" else None
        if shut:   # super-end-1225 사용자의 Chrome 에서 결제·제출·올리기·보내기·지우기는 누르지 않고 사용자 몫으로 남긴다
            if shut[2] and job_id and lastask.on(STORE, job_id, j):
                lastask.by_hand(STORE, job_id, shut[2])
            return {"id": record("denied", shut[0]), "status": "denied", "message": shut[1]}
        if (strong and how != "block" and not stop and why not in super_check.NEVER and decision != "block" and not d.get("sbx_escape")
                and lastask.on(STORE, job_id, j) and lastask.take(STORE, job_id, name, ti, d.get("cwd") or wd)):   # super-end-1225 마지막 카드에서 허락한 바로 그 동작
            return {"id": record("allowed", "마지막 확인에서 이번만 허락"), "status": "allowed"}
        if job_id and tell and how != "block" and not told and (why in super_check.NEVER or not STORE.q(
                "SELECT 1 FROM asks WHERE job_id=? AND note=? LIMIT 1", (job_id, tell[0]))):   # 처음엔 묻지 않고 될 길을 알려 준다
            return {"id": record("denied", tell[0]), "status": "denied", "message": tell[1]}
        # Keep the explicit emergency stop even for a routine Super action.
        important = strong and (decision == "ask" or bool(told) or mac or lvl == "off")
        sup = bool(superpower and job_id and not important and superpower.on(job=job_id) and decision == "allow")
        if important and how != "block":
            how, sigs = "ask", None
            dark_why = dark_why or why or "이 동작은 직접 확인해 주세요."
        elif sup and how == "ask" and cat in ("servers", "delete"):
            how = "allow"
        esc = d.get("sbx_escape")   # approve.py: 고치기 일의 샌드박스 밖에서 다시 돌리기 (슈퍼권한이 켜져 있을 때만 거절하지 않고 여기로 온다)
        if esc and not sup:   # 슈퍼권한이 그사이 꺼졌거나 이 종류는 풀어 주지 않는다: 예전처럼 거절
            return {"id": record("denied", "샌드박스: 밖에서 다시 돌리기 거절"), "status": "denied",
                    "message": str(d.get("sbx_refuse") or "샌드박스 밖에서 다시 돌리는 것은 거절했어요. 사본 안에서만 고치세요.")[:600]}

        def super_ok(reason):
            superpower.note(job_id, name, ti, cat, "sandbox" if esc else reason, data_dir=DATA,
                            label=permissions.label(cat), cwd=d.get("cwd") or wd)
            return {"id": record("allowed", superpower.NOTE + ": " + superpower.WHY["sandbox" if esc else reason]), "status": "allowed", "super": True}

        if stop:   # 모두 맡기기의 안전선(비밀 파일, 운영 서버 고치기): 묻지 않고 거절해 다른 길로 가게 한다 (2026-11-30)
            if sup:
                return super_ok("line")
            return {"id": record("denied", "모두 맡기기: 안전선"), "status": "denied", "message": stop}
        if how == "block":
            if sup:
                return super_ok("block")
            msg = permissions.blocked_message(cat)
            return {"id": record("denied", "설정에서 금지"), "status": "denied", "message": msg}
        if how == "allow":
            if esc:
                return super_ok("sandbox")
            rubs = sup and superpower.rubs(name, ti, d.get("cwd") or wd)
            if sup and (permissions.beyond_super(cat, name, ti) or rubs):   # perm-1210 Auto 였으면 막혔을 것: 사본·기록을 남기고 지나감
                cat = "delete" if rubs else cat
                return super_ok("ultra")
            if review and permmode.effective() == "auto" and review.wants(cat, name, ti) and self._pass_take(name, raw):   # 대조 304 사람이 '이번만 해도 돼요'
                return {"id": record("allowed", "사람이 이번만 허용(검토 AI 가 막았던 동작)"), "status": "allowed"}
            if review and permmode.effective() == "auto" and review.wants(cat, name, ti):   # perm-1210 Auto: 조심할 일은 검토 AI
                said = review.judge(cat, name, ti, j, wd, label=permissions.label(cat),
                                    ask=lambda p: WORKER._gate_rewrite(job_id, review.gate_conf())(p))
                if said.get("ok") is True:
                    return {"id": record("allowed", "검토 AI: " + said.get("why", "괜찮음")[:80]), "status": "allowed"}
                if said.get("ok") is False:
                    return {"id": record("denied", "검토 AI: " + said.get("why", "위험")[:80]), "status": "denied",
                            "message": "검토 AI 가 위험하다고 봐서 하지 않았어요: %s. 다른 길로 이어 가고, 꼭 필요하면 결과 글에 한 줄 적어 두세요." % said.get("why", "")[:200]}
                how = "ask"   # 판단이 안 서면 사람에게
            else:
                return {"id": record("allowed", "자동 허용"), "status": "allowed"}
        if how == "remember" and sigs:
            old = remember.signature(name, ti, kind, mac, wd)  # 1.7 까지의 이름표로 기억해 둔 허락도 그대로 통한다
            if job_id and self._job_granted(job_id, sigs):   # perm-1210 "이 일 동안 허용"
                return {"id": record("allowed", "이 일 동안 허용", "\n".join(sigs)), "status": "allowed"}
            if remember.known_all(STORE, sigs) or (remember.old_ok(old) and remember.known(STORE, old)):
                remember.touch(STORE, sigs if remember.known_all(STORE, sigs) else old)
                if esc:
                    return super_ok("sandbox")
                return {"id": record("allowed", "기억한 허락", "\n".join(sigs)), "status": "allowed"}
            new = remember.missing(STORE, sigs)
            what = what[:330] + permissions.hint(cat, new)
        else:
            sigs = None
        if not important and job_id and not sigs and self._job_granted(job_id, ["cat:%s" % ("send" if told else pub)]):   # 속을 못 본 명령은 '명령' 허락으로 지나가지 않는다   # perm-1210 늘 묻는 종류를 "이 일 동안" 허용한 일
            return {"id": record("allowed", "이 일 동안 허용"), "status": "allowed"}
        if not important and self._fix_granted(cat, name, ti, j):
            return {"id": record("allowed", FIX_NOTE), "status": "allowed"}
        if sup:   # super-1210 카드로 물었을 것
            return super_ok("ask")
        with oops.quiet():   # turn-1223 답이 없어 건너뛴 바로 그 동작을 사람이 '다시 하기'로 허락했다
            import turncard
            if turncard.take_again(STORE, job_id, name, ti):
                return {"id": record("allowed", "사람이 '다시 하기'로 이번만 허용"), "status": "allowed"}
        if important and lvl != "off" and job_id and WORKER.checking(job_id):   # 카드 한 장이 확인을 붙잡고, 답이 없으면 아무것도 못 본 채 끝난다
            return {"id": record("denied", super_check.CHECK_TOLD), "status": "denied", "message": super_check.CHECK_SAY % dark_why}
        detail = permissions.explain(cat, name, ti, wd, mac=mac)
        with oops.quiet():   # turn-1223 명령을 읽어 "무엇을 해도 될까요?"와 "생기는 일" 한 줄로. 카드·알림·기록이 모두 이 말을 쓴다
            import plainask
            plain = plainask.open_page() if posted else plainask.make(name, ti, cat, d.get("cwd") or wd, detail.get("say") or "", mac, plainask.visibility)
            if plain:
                title, detail["plain"] = plain["text"], plain
        if important:
            kind = super_check.IMPORTANT
            detail = dict(detail or {}, yes_label="이번만 허용", no_label="거절", once=True)
        if strong and lastask.on(STORE, job_id, j):   # super-end-1225 하는 동안 묻지 않는다: 하지 않고 적어 두었다가 마지막 카드 한 장으로
            pl = (detail or {}).get("plain") or {}
            say = lastask.defer(STORE, job_id, name, ti, d.get("cwd") or wd, title, pl.get("line") or dark_why or "", (detail or {}).get("detail") or what,
                                out=bool(told or pl.get("out")), checking=WORKER.checking(job_id), blind=(j.get("engine") or "claude") == "claude", grave=cat == "delete",
                                dim=bool(told == "dark" and dark_why and decision == "allow" and cat not in ("delete", "secret", "servers", "hub", "system") and not mac and lvl != "off"))
            return {"id": record("denied", lastask.NOTE if say.startswith(lastask.SAID) else "지금은 하지 않음"), "status": "denied", "message": say}
        wait = self._ask_wait(job_id)
        aid = STORE.add_ask(kind, title, what, frm, mac=mac, job_id=job_id, tool_name=name, tool_input=d.get("tool_input"),
                            sig="\n".join(sigs) if sigs else None, timeout=wait * 60, cat=pub,
                            why=dark_why or permissions.why(cat, how, sigs), more=detail)
        WORKER.wake.set()  # 확인을 기다리는 동안 다른 일이 빈 자리를 쓸 수 있게
        return {"id": aid, "status": "pending", "wait_min": wait}

    def _fix_granted(self, cat, name, ti, j):
        """플롭 고치기 일(1.11.5)에서 사용자가 플롭 코드 고치기를 한 번 허락했으면, 같은 일의 플롭 코드(화면·서버·지시문) 고치기는 다시 묻지 않는다.
        data/(설정·기록·열쇠), 점 파일, 다른 자리는 그대로 묻는다."""
        if cat not in ("system", "hub") or not j or not WORKER.is_fix(j) or name not in FIX_TOOLS:
            return False
        path = str(ti.get("file_path") or ti.get("notebook_path") or "")
        if not path:
            return False
        full = os.path.realpath(os.path.expanduser(path))
        here = os.path.realpath(HERE)
        if not full.startswith(here + os.sep) or full.startswith(os.path.join(here, "data") + os.sep):
            return False
        if any(part.startswith(".") for part in os.path.relpath(full, here).split(os.sep)):
            return False
        pub = permissions.public(cat)
        rows = STORE.q("SELECT note FROM asks WHERE job_id=? AND cat=? AND status='allowed' AND tool_name IN (%s)" % ",".join("?" * len(FIX_TOOLS)),
                       (j["id"], pub) + tuple(FIX_TOOLS))
        return any((r["note"] or "") not in ("자동 허용", "기억한 허락", FIX_NOTE) for r in rows)

    def i_super(self, qs):
        """super-1210 슈퍼권한 모드가 켜져 있나 (approve.py). 이 길이 없는 옛 plop 이면 404 라 approve.py 는 예전처럼 거절한다."""
        try:
            jid = int((qs.get("job") or [0])[0]) or None
        except (TypeError, ValueError):
            return {"on": False}
        return {"on": bool(superpower and (not jid or STORE.job(jid)) and superpower.on(job=jid))}

    def i_hooks(self, qs):
        """붙은 조각과 끼울 자리 (hooks.py, plugins.py). 이 Mac 안에서만."""
        return {"plugins": plugins.listing(), "hooks": hooks.listing()}

    def i_ask_get(self, qs, aid):
        wait = min(60, float((qs.get("wait") or ["0"])[0] or 0))
        STORE.keep_outside(int(aid), wait + permissions.OUTSIDE_STALE)   # 밖 세션의 카드: 묻는 쪽이 살아 있는 동안만 남긴다 (v1.11.6)
        a = STORE.wait_ask(int(aid), wait) if wait > 0 else STORE.ask(int(aid))
        if not a:
            raise Bad(404, "그 확인을 찾지 못했어요.")
        out = {"id": a["id"], "status": a["status"], "note": a["note"]}
        if a["status"] == "denied" and a["note"] == "설정에서 금지":
            out["message"] = permissions.blocked_message(a.get("cat") or "")
        return out

    def i_ask_gone(self, qs, aid):
        """ask-gone-1217: 밖 세션이 자기 쪽 창에서 먼저 답해 더는 기다리지 않는 카드를 거둔다(지우지 않음)."""
        a = STORE.ask(int(aid))
        if not a or '"src"' not in (a.get("more") or ""):   # 밖 세션의 카드만
            raise Bad(404, "그 확인을 찾지 못했어요.")
        return {"ok": STORE.decide(int(aid), False, note="그 세션 쪽에서 먼저 답함", status="expired")}

    def i_job_new(self, qs):
        d = self.body()
        raw = d.get("raw") or d.get("title")
        if not isinstance(raw, str) or not raw.strip():
            raise Bad(400, "raw 또는 title 이 필요해요.")
        plan = [{"t": str(p.get("t", ""))[:30], "who": p.get("who") or "Claude", "s": "w"} for p in d.get("plan") or [] if isinstance(p, dict)]
        jid = STORE.add_job(None, raw, str(d.get("title") or rules.tidy(raw))[:40], d.get("cat") or rules.cat(raw),
                            plan if len(plan) >= 2 else rules.default_plan(), status="queued", body=str(d.get("body") or raw))
        STORE.changed()
        WORKER.wake.set()
        return {"id": jid}

    def i_job_patch(self, qs, jid):
        j = self._job(jid)
        d = self.body()
        f = {}
        for k in ("title", "cat"):
            if isinstance(d.get(k), str):
                f[k] = d[k][:40]
        if isinstance(d.get("step"), int) and 0 <= d["step"] <= 4:
            f["step"] = d["step"]
        if isinstance(d.get("plan"), list):
            f["plan"] = [{"t": str(p.get("t", ""))[:30], "who": p.get("who") or "Claude", "s": p.get("s") if p.get("s") in ("d", "c", "w") else "w"} for p in d["plan"] if isinstance(p, dict)][:4]
        STORE.update_job(j["id"], **f)
        return {"ok": True}

    def i_job_finish(self, qs, jid):
        j = self._job(jid)
        d = self.body()
        if d.get("ok") is False:
            STORE.update_job(j["id"], status="failed", error=str(d.get("error") or "문제가 생겨 멈췄어요.")[:300], finished=time.time())
        else:
            STORE.finish_job(j["id"], str(d.get("summary") or "")[:300], d.get("path"))
        return {"ok": True}

    def i_done(self, qs):
        d = self.body()
        if not isinstance(d.get("title"), str) or not d["title"].strip():
            raise Bad(400, "title 이 필요해요.")
        STORE.add_done(d["title"][:80], str(d.get("cat") or "작업실")[:20], d.get("path"), d.get("summary"))
        return {"ok": True}

    def i_usage(self, qs):
        usage.set_manual(STORE, self.body())
        STORE.changed()
        return {"ok": True}


ROUTES = [
    (r"/", "GET", H.r_index), (r"/index\.html", "GET", H.r_index),
    (r"/sounds/((?:sc5|sround)\.[a-f0-9]{16}\.wav)", "GET", H.r_sound),
    (r"/fonts/([A-Za-z0-9._-]+\.(?:woff2|woff|ttf|otf))", "GET", H.r_font),
    (r"/health", "GET", H.r_health),
    (r"/state", "GET", H.r_state),
    (r"/events", "GET", H.r_events),
    (r"/status\.txt", "GET", H.r_status_txt),
    (r"/sessions", "GET", H.r_sessions),
    (r"/find", "GET", H.r_find),
    (r"/wanted", "POST", H.r_wanted),
    (r"/found/([A-Za-z0-9_\-]+\.[0-9a-f]{20})", "GET", H.r_found),
    (r"/found/([A-Za-z0-9_\-]+\.[0-9a-f]{20})/thumb", "GET", H.r_found_thumb),
    (r"/feedback", "GET", H.r_feedback), (r"/feedback", "POST", H.r_feedback_new),
    (r"/feedback\.txt", "GET", H.r_feedback_txt),
    (r"/feedback/(\d+)", "POST", H.r_feedback_set),
    (r"/capture", "POST", H.r_capture),
    (r"/talk/new", "POST", H.r_talk_new),
    (r"/talk/(\d+)/pick", "POST", H.r_talk_pick),
    (r"/estimate", "GET", H.r_estimate),
    (r"/ask/(\d+)", "POST", H.r_ask),
    (r"/order", "POST", H.r_order),
    (r"/jobs/(\d+)/file", "GET", H.r_job_file),
    (r"/done/(\d+)/explain", "GET", H.r_explain),
    (r"/done/(\d+)/shots", "GET", H.r_shots),
    (r"/done/(\d+)/shot/(\d)([ab])", "GET", H.r_shot),
    (r"/done/(\d+)/thumb", "GET", H.r_thumb),
    (r"/jobs/(\d+)/thumb", "GET", H.r_thumb),
    (r"/att/(\d{4}-\d{2}-\d{2})/(\d{6}-\d+(?:-\d+)?(?:-frame-[1-4]\.jpg|\.(?:jpg|png|webp|gif|mp4|mov|m4v)))", "GET", H.r_att),
    (r"/jobs/(\d+)", "GET", H.r_job),
    (r"/jobs/(\d+)/(cancel|retry|followup|feedback|rate|seen|config)", "POST", H.r_job_act),
    (r"/mine/(m?\d+)", "POST", H.r_mine),
    (r"/mine/(m?\d+)/drop", "POST", H.r_mine_drop),
    (r"/permissions", "GET", H.r_permissions), (r"/permissions", "POST", H.r_permissions_set),
    (r"/permissions/log", "GET", H.r_permissions_log), (r"/asks/allow", "POST", H.r_asks_allow),
    (r"/asks/selected", "POST", H.r_asks_selected),
    (r"/asks/deny", "POST", H.r_asks_deny), (r"/permissions/pass", "POST", H.r_permissions_pass), (r"/permissions/of", "GET", H.r_permissions_of),
    (r"/acts", "GET", H.r_acts),
    (r"/me", "GET", H.r_me), (r"/me", "POST", H.r_me_add),
    (r"/me/forget", "POST", H.r_me_forget), (r"/me/undo", "POST", H.r_me_undo), (r"/me/settings", "POST", H.r_me_settings),
    (r"/me/(\d+)", "POST", H.r_me_edit), (r"/me/(\d+)/forget", "POST", H.r_me_forget), (r"/me/maybe/(\d+)", "POST", H.r_me_maybe),
    (r"/remembered", "GET", H.r_remembered),
    (r"/remembered/forget", "POST", H.r_remembered_forget),
    (r"/worker", "POST", H.r_worker),
    (r"/usage/detail", "GET", H.r_usage_detail),
    (r"/usage/refresh", "POST", H.r_usage_refresh),
    (r"/engines", "GET", H.r_engines), (r"/engines", "POST", H.r_engines_set),
    (r"/connectors", "GET", H.r_connectors), (r"/connectors", "POST", H.r_connectors_set),
    (r"/keybox", "GET", H.r_keybox), (r"/keybox", "POST", H.r_keybox_set),
    (r"/cloud", "GET", H.r_cloud),
    (r"/agent/sessions", "POST", H.a_sessions),
    (r"/agent/send", "POST", H.a_send),
    (r"/agent/settle", "POST", H.a_settle),
    (r"/agent/today", "POST", H.a_today),
    (r"/today", "GET", H.r_today),
    (r"/agent/reply/(\d+)", "GET", H.a_reply),
    (r"/agent/inbox", "GET", H.a_inbox),
    (r"/agent/typing", "POST", H.a_typing),
    (r"/agent/commands", "POST", H.a_commands),
    (r"/msg", "POST", H.r_msg),
    (r"/msg/(\d+)/reply", "POST", H.r_msg_reply),
    (r"/msg/(\d+)/read", "POST", H.r_msg_read_one),
    (r"/msg/read", "POST", H.r_msg_read),
    (r"/msgs", "GET", H.r_msgs),
    (r"/controls", "GET", H.r_controls),
    (r"/controls/([A-Za-z0-9_-]+)/([A-Za-z0-9_-]+)", "POST", H.r_control_run),
    (r"/internal/asks", "POST", H.i_ask_new),
    (r"/internal/asks/(\d+)", "GET", H.i_ask_get),
    (r"/internal/asks/(\d+)/gone", "POST", H.i_ask_gone),
    (r"/internal/super", "GET", H.i_super),   # super-1210 approve.py 가 샌드박스 밖 다시 돌리기를 넘길지 묻는다
    (r"/internal/hooks", "GET", H.i_hooks),
    (r"/internal/jobs", "POST", H.i_job_new),
    (r"/internal/jobs/(\d+)", "POST", H.i_job_patch),
    (r"/internal/jobs/(\d+)/finish", "POST", H.i_job_finish),
    (r"/internal/done", "POST", H.i_done),
    (r"/internal/usage", "POST", H.i_usage),
]


class PlopFacade:
    """바깥 통로(channels)가 플롭에 글을 넣을 때 쓰는 좁은 문."""

    def capture(self, text, src="hub"):
        return WORKER.capture(text, src, "auto")

    @oops.give(False)
    def hold_offline(self, text, src="hub", wrote=0):
        """플롭-481: plop 이 꺼져 있던 동안 쓴 글이면 바로 처리하지 않고 받아 둔다(held.py). 받아 뒀으면 True."""
        import held
        return held.offline(WORKER, text, src, wrote)

    def wait_talk(self, reply_id, seconds):
        end = time.time() + seconds
        while time.time() < end:
            r = STORE.q("SELECT text, done FROM talk WHERE id=?", (reply_id,))
            if not r:
                return None
            if r[0]["done"]:
                return r[0]["text"]
            time.sleep(1)
        return None


class Server(localweb.Threaded):
    allow_reuse_address = True
    request_queue_size = 64


def main():
    global STORE, WORKER, LOCK, SENT
    devkit.mount()
    os.environ["PLOP_INSIDE"] = "1"   # 플롭이 띄운 AI 라는 표시: tools/ai_hook.py 가 이것을 보고 비켜난다 (플롭이 제 길로 이미 묻는다)
    os.makedirs(DATA, exist_ok=True)
    with oops.quiet(ValueError, OSError):   # launchd 기본 파일 한도 256 은 연결·DB·로그만으로 금방 찬다(12-17 점검 높음 9)
        import resource
        soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
        want = 4096 if hard == resource.RLIM_INFINITY else min(4096, hard)
        if soft < want:
            resource.setrlimit(resource.RLIMIT_NOFILE, (want, hard))
    with suppress(OSError):
        os.chmod(DATA, 0o700)
    # plopfix-334: 같은 data 로 서버가 둘 켜지면 뒤에 켜진 것이 하는 중인 일을 줄로 되돌리고, 확인 카드를 닫고, 일꾼을 하나 더 돌리고, data/port 를 덮었다
    LOCK = store_mod.lock_server(DATA) or (time.sleep(0.5) or store_mod.lock_server(DATA))   # 한 번 더: 다른 프로그램이 켜져 있나 보느라 잠깐 잡았을 수 있다
    if LOCK is None:
        sys.exit("이 data 폴더로 켜진 plop 서버가 이미 있어서 켜지 않아요: %s" % DATA)
    first = int(os.environ.get("PLOP_SERVER_PORT", "8787"))
    srv = None
    for port in range(first, first + 10):
        try:
            srv = Server(("127.0.0.1", port), H)
            break
        except OSError:
            continue
    if not srv:
        sys.exit("열 수 있는 포트가 없어요 (%d~%d)." % (first, first + 9))
    with open(os.path.join(DATA, "port"), "w") as f:
        f.write(str(port))
    STORE = store_mod.Store(oldnames.db(DATA), owner=True)
    SENT = SentOnce(store=STORE)
    STORE.usage_fn = usage.build
    STORE.listeners.append(_dirty.set)
    STORE.emitters.append(lambda ev, data: push(ev, json.dumps(data, ensure_ascii=False)))
    WORKER = worker_mod.Worker(STORE, "http://127.0.0.1:%d" % port)
    access_guard.warm()   # 보안 1130: 서명 열쇠 미리 받기
    permissions.SELF.update("%s:%d" % (h, port) for h in ("127.0.0.1", "localhost", "0.0.0.0"))
    permissions.SELF.update(h for h in (re.sub(r"^https?://", "", str(v)).split("/")[0] for v in (config.get().get("links") or {}).values() if isinstance(v, str)) if "." in h)
    permissions.PLOP_DIRS.update({os.path.realpath(HERE), os.path.realpath(DATA)})
    permissions.SINCE = lambda job: (STORE.job(job) or {}).get("created")
    permissions.MOVES = lambda job: [r["tool_input"] for r in STORE.q(
        "SELECT tool_input FROM asks WHERE job_id=? AND status='allowed' AND tool_name='Bash' AND (tool_input LIKE '%mv %' OR tool_input LIKE '%.move(%' OR tool_input LIKE '%.rename(%' OR tool_input LIKE '%.replace(%')", (job,))]
    STORE.engines_fn = WORKER.engines_state
    STORE.worker_fn = WORKER.status
    STORE.ram_fn = WORKER.ram_state
    STORE.wait_fn = WORKER.wait_reasons_map
    STORE.notify_fns.append(channels.Notifier(PlopFacade()))
    notice.install(STORE, ROUTES, Bad)   # 플롭-246: 아이폰 푸시 주소, 조용한 시간, 기한·닫히기 전 알림
    usage.install_refresh(STORE, WORKER, ROUTES, Bad)   # 플롭-451: 쿨다운 해제·사용량 강제 새로 고침 (POST /usage/refresh)
    plugins.load(sys.modules[__name__], "early")   # 일꾼을 켜기 전에 붙는 조각 (plugins.py EARLY)
    mark = os.path.join(HERE, ".resume-after-restart")   # 플롭-238: 다시 켜려고 일을 멈춰 뒀으면(안에 이 플롭의 data 경로) 켜자마자 푼다
    with suppress(OSError):
        if open(mark, encoding="utf-8").read().strip() == os.path.realpath(DATA):
            STORE.set("paused", False)
            os.remove(mark)
    WORKER.start()
    if os.environ.get("PLOP_PROBE") != "0":   # v1.13 바깥 연결: 처음이거나 오래됐으면 뒤에서 한 번 알아본다 (모델을 부르지 않음)
        with oops.quiet():
            connectors.refresh_if_old()
        import aiusage  # plopfix-337: AI별 사용량도 화면이 물을 때 뒤에서 알아본다 (모델을 부르지 않음)
        aiusage.ON = True
        def _on_account_switch(name, old_acct, new_acct):
            WORKER.clear_cooldown(name)
        aiusage.ON_SWITCH = _on_account_switch
        import limitwatch
        aiusage.ON_LIFT = lambda name, keep: limitwatch.lift(WORKER, name, keep)
        threading.Thread(target=aiusage.refresh, args=(STORE,), kwargs={"force_account": True}, daemon=True).start()
    threading.Thread(target=broadcaster, daemon=True).start()
    plugins.load(sys.modules[__name__], "late")   # 조각 40여 개를 차례대로 붙인다 (plugins.py LATE). 없거나 실패해도 plop 은 돈다
    status.Writer(STORE).start()
    with oops.quiet():   # 답의 카드에 사진과 지도를 붙이는 도구를 미리 만들어 둔다
        import richtalk
        richtalk.ready()
    threading.Thread(target=session_watcher, daemon=True).start()

    def tick():  # 몇 분마다 사용량·만료를 다시 계산해 화면에 알림
        while True:
            time.sleep(180)
            STORE.expire_asks()
            STORE.expire_msgs()
            _dirty.set()
    threading.Thread(target=tick, daemon=True).start()

    def server_watch():  # plopfix-151: 꺼지면 알림. 알림은 메신저 '서버 감시' 로 와서 폰 알림·바깥 통로를 그대로 탄다
        controls.watch_load(STORE.get("watch_controls") or [])
        while True:
            time.sleep(60)
            if getattr(controls, "taken_by_signals", False):   # watch1-1210: 바깥 신호가 함께 보면 여기서는 쉰다(알림 두 번 막기)
                continue
            try:
                if controls.watch_tick(lambda kind, text, **kw: STORE.msg_send("servers", text, kind=kind, label="서버 감시", **kw)):
                    push("controls", json.dumps({"controls": controls.listing()}, ensure_ascii=False))
            except Exception as e:
                sys.stderr.write("[plop] server watch error %s\n" % type(e).__name__)
    threading.Thread(target=server_watch, daemon=True).start()
    names = ", ".join("%s%s" % (e["label"], "" if e["ok"] else "(없음)") for e in engines.overview()["engines"] if e["roles"])
    print("plop 서버가 켜졌어요: http://127.0.0.1:%d  (AI: %s)" % (port, names or "없음"), flush=True)
    if config.error():
        print("주의: " + config.error(), flush=True)
    def _stop(signum, frame):  # launchd 가 다시 켤 때(SIGTERM): 이어받을 수 없는 AI 만 끈다 (12-03: 파일로 도는 AI 는 새 plop 이 이어받는다)
        try:
            (getattr(WORKER, "_kill_for_restart", None) or WORKER._kill)()
        finally:
            os._exit(0)
    with suppress(ValueError, OSError, AttributeError):
        signal.signal(signal.SIGTERM, _stop)
        signal.signal(signal.SIGHUP, _stop)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print("\nplop 서버를 끕니다.")
        WORKER._kill()


if __name__ == "__main__":
    main()
