# -*- coding: utf-8 -*-
"""대화·작업 결과의 소리·영상·그림 출력 (플롭-475).

하는 일
  1. 대화·가벼운 부탁 답 끝의 `[보여주기] 경로 | 설명` (또는 `보여 줄 것: 경로 | 설명`) 줄을 떼어
     안전한 미디어 파일(소리·영상·그림)만 골라 talk.extra.media_files 에 남긴다.
     어디 있는지 모르는 것은 `[보여주기] 찾기: 찾을 말`, 인터넷의 사진은 `[보여주기] 웹 사진: 대상 | 장수` 로 적고 worker 가 찾아 붙인다.
     실시간으로 글자가 늘어나며 보일 때는 hide() 가 그 줄을 가려 원문 경로가 드러나지 않게 한다.
  2. 화면으로 내보낼 때(state.talk, event: talk, GET /threads/:id) 내부 경로(media_files)는 숨기고
     바로 재생·표시할 수 있는 공개 목록 media[{kind, url, play_url?, thumb?, name, caption?}] 를 붙인다.
     Mac 파일 찾기(extra.find.items)에 소리·영상·그림이 들어 있으면 그것도 바로 media 로 띄운다.
  3. GET /talk/<id>/media/<n> (Range·HEAD·?play=1 지원) · GET /talk/<id>/media/<n>/thumb 길 제공.
  4. 브라우저가 바로 못 트는 macOS 소리 형식(.caf, .aiff, .aif)은 ?play=1 요청 시
     /usr/bin/afconvert 로 WAV/M4A 로 바꿔 DATA/media_cache 에 캐시해 내려 준다.
"""
from __future__ import annotations
from contextlib import suppress

import oops  # c1-1210
import docview
import hashlib
import json
import os
import re
import subprocess
import sys
import unicodedata

V = 1
MAX_MEDIA = 6
PLAY_TRANSCODE_EXTS = (".caf", ".aiff", ".aif")
MEDIA_KINDS = ("image", "audio", "video", "pdf", "file")
TAG = "[보여주기]"
_TAG_LINE = re.compile(r"^\s*(?:\[보여주기\]|보여\s*줄\s*것\s*[:：])\s*(.+)$")
_TAG_START = ("[보여주기]", "보여 줄 것:", "보여 줄 것：", "보여줄 것:", "보여줄 것：")
_NONE = re.compile(r"^\s*(없음|없어요|없습니다|해당 없음|-)\s*[.]?\s*$")
_FIND = re.compile(r"(?:(?:파일|사진)\s*)?찾기\s*[:：]\s*([^|]*[^|\s])\s*(?:\|.*)?")
_WEB = re.compile(r"(?:웹|인터넷)\s*(?:사진|이미지|그림)\s*[:：]\s*([^|]*[^|\s])\s*(?:\|\s*(\d+)?.*)?")


def _err(where, e):
    sys.stderr.write("[plop] mediaout %s: %s %s\n" % (where, type(e).__name__, str(e)[:160]))


def needs_web_play(path_or_name):
    ext = os.path.splitext(str(path_or_name or ""))[1].lower()
    return ext in PLAY_TRANSCODE_EXTS


def playable_audio(src, cache_dir):
    """브라우저에서 바로 재생할 수 없는 .caf/.aiff/.aif 파일을 macOS afconvert 로 변환해 (경로, Content-Type) 를 돌려준다.
    변환이 필요 없거나 도구가 없으면 None."""
    ext = os.path.splitext(src)[1].lower()
    if ext not in PLAY_TRANSCODE_EXTS:
        return None
    afconvert = "/usr/bin/afconvert"
    if not os.path.isfile(afconvert) or not os.path.isfile(src):
        return None
    try:
        st = os.stat(src)
    except OSError:
        return None
    os.makedirs(cache_dir, exist_ok=True)
    key = hashlib.sha1(("%s|%d|%d" % (os.path.realpath(src), st.st_mtime_ns, st.st_size)).encode("utf-8")).hexdigest()[:20]
    # 5MB 이하 효과음·짧은 소리는 모든 브라우저가 여는 무손실 WAV 로, 큰 파일은 M4A(AAC) 로
    targets = [(".wav", "audio/wav", ["-f", "WAVE", "-d", "LEI16"]),
               (".m4a", "audio/mp4", ["-f", "m4af", "-d", "aac"])]
    if st.st_size > 5 * 1024 * 1024:
        targets.reverse()
    for out_ext, ctype, flags in targets:
        out = os.path.join(cache_dir, key + out_ext)
        if os.path.isfile(out) and os.path.getsize(out) > 0:
            return out, ctype
        tmp = out + ".tmp.%d" % os.getpid()
        try:
            r = subprocess.run([afconvert] + flags + [src, tmp], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)
            if r.returncode == 0 and os.path.isfile(tmp) and os.path.getsize(tmp) > 0:
                os.replace(tmp, out)
                return out, ctype
        except Exception as _oops_e:
            oops.note(_oops_e)
        finally:
            if os.path.exists(tmp):
                with suppress(OSError):
                    os.remove(tmp)
    return None


def norm_path(cand):
    """[보여주기] 줄의 경로 정리: 링크·<>·백틱·file://·%XX·~ 를 풀어 실제/상대 경로로."""
    from urllib.parse import unquote
    s = str(cand or "").strip().strip("`\"' ")
    m = re.search(r"\]\(\s*<?([^)>]+?)>?\s*\)", s)
    if m:
        s = m.group(1)
    s = s.strip().strip("<>").strip("`\"' ")
    if s.lower().startswith("file://"):
        s = s[7:]
        if s.lower().startswith("localhost/"):
            s = s[9:]
    if "%" in s:
        with oops.quiet():
            s = unquote(s)
    s = unicodedata.normalize("NFC", os.path.expanduser(s) if s.startswith("~") else s).rstrip(".,;:)")
    return s


def hide(text):
    """스트리밍 중 `[보여주기]` 줄과 미완성 머리(`[보여` 등)를 말풍선에서 가린다."""
    s = str(text or "")
    if not s:
        return s
    lines = s.split("\n")
    out = []
    for i, ln in enumerate(lines):
        st = ln.strip()
        if _TAG_LINE.match(ln):
            continue
        if i == len(lines) - 1 and st and any(t.startswith(st) for t in _TAG_START):
            continue
        out.append(ln)
    return "\n".join(out).rstrip()


def _default_resolve(cand):
    """server.H._media_file 을 우선 쓰고, 서버가 아직 없을 때는 find + FILE_KINDS 규칙으로 검증한다."""
    with oops.quiet():
        import server as srv_mod
        if hasattr(srv_mod, "H") and hasattr(srv_mod.H, "_media_file"):
            return srv_mod.H._media_file(cand)
    try:
        import config, find, worker as worker_mod
        p = norm_path(cand)
        if not p:
            return None
        full = os.path.realpath(p if os.path.isabs(p) else os.path.join(worker_mod.WORK_DIR, p))
        if not os.path.isfile(full):
            return None
        ext = os.path.splitext(full)[1].lower()
        kinds = {
            ".png": ("image", "image/png"), ".jpg": ("image", "image/jpeg"), ".jpeg": ("image", "image/jpeg"),
            ".gif": ("image", "image/gif"), ".webp": ("image", "image/webp"), ".svg": ("image", "image/svg+xml"),
            ".bmp": ("image", "image/bmp"), ".avif": ("image", "image/avif"),
            ".mp4": ("video", "video/mp4"), ".mov": ("video", "video/quicktime"),
            ".m4v": ("video", "video/x-m4v"), ".webm": ("video", "video/webm"),
            ".mp3": ("audio", "audio/mpeg"), ".m4a": ("audio", "audio/mp4"), ".wav": ("audio", "audio/wav"),
            ".aac": ("audio", "audio/aac"), ".ogg": ("audio", "audio/ogg"), ".oga": ("audio", "audio/ogg"),
            ".opus": ("audio", "audio/opus"), ".flac": ("audio", "audio/flac"),
            ".aiff": ("audio", "audio/aiff"), ".aif": ("audio", "audio/aiff"), ".caf": ("audio", "audio/x-caf"),
        }
        k = kinds.get(ext)
        if not k:
            return None
        root = os.path.realpath(os.path.join(worker_mod.WORK_DIR, config.workshop()))
        data = os.path.realpath(os.environ.get("PLOP_DATA") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "data"))
        if full.startswith(data + os.sep):
            return None
        if not (full.startswith(root + os.sep) or find.allowed(full)):
            return None
        sz = os.path.getsize(full)
        limit = 100 * 1024 * 1024 if k[0] == "video" else (50 * 1024 * 1024 if k[0] == "audio" else 20 * 1024 * 1024)
        if sz <= 0 or sz > limit:
            return None
        return full, k[0], k[1]
    except Exception:
        return None


def extract(text, resolver=None, wants=None):
    """답 끝의 `[보여주기] 경로 | 설명` 줄을 떼어 (깨끗한 답, media_files) 를 돌려준다.
    wants 목록을 주면 찾아서 보여 달라는 줄을 담는다: ("find", 찾을 말), ("web", 대상, 장수), 그 자리에 없는 파일은 ("lost", 이름)."""
    resolve = resolver or _default_resolve
    keep, items, seen = [], [], set()
    for ln in str(text or "").split("\n"):
        m = _TAG_LINE.match(ln)
        if not m:
            keep.append(ln)
            continue
        raw = m.group(1).strip()
        if not raw or _NONE.match(raw):
            continue
        web, look = _WEB.fullmatch(raw), _FIND.fullmatch(raw)
        if wants is not None and (web or look):
            wants.append(("web", web[1], min(4, max(1, int(web[2] or 2)))) if web else ("find", look[1]))
            continue
        p, _, cap = raw.partition("|")
        p = norm_path(p)
        if not p or len(items) >= MAX_MEDIA:
            continue
        got = resolve(p)
        if not got or got[1] not in MEDIA_KINDS:
            if wants is not None:
                wants.append(("lost", os.path.splitext(os.path.basename(p))[0]))
            continue
        real = os.path.realpath(got[0])
        if real in seen:
            continue
        seen.add(real)
        cap_clean = " ".join(cap.strip().split())[:60]
        rec = {"path": real, "kind": got[1], "name": os.path.basename(real)}
        if cap_clean:
            rec["caption"] = cap_clean
        items.append(rec)
    clean = re.sub(r"\n{3,}", "\n\n", "\n".join(keep)).strip()
    if items and not clean:
        clean = "바로 확인해 보실 수 있게 준비했어요."
    return clean, items


def completed_files(jobs, previous, resolver=None):
    """완료된 일의 원본 파일을 기존 대화 답장에 이어 붙인다."""
    resolve = resolver or _default_resolve
    items = list(previous[:MAX_MEDIA])
    seen = {os.path.realpath(it["path"]) for it in items if isinstance(it, dict) and it.get("path")}
    for job in jobs:
        if job["status"] != "done":
            continue
        try:
            report = json.loads(job["report"] or "{}")
        except (ValueError, TypeError):
            report = {}
        candidates = list(report.get("show_files") or []) if isinstance(report, dict) else []
        candidates.append({"path": job["path"]})
        for candidate in candidates:
            if len(items) >= MAX_MEDIA:
                return items
            if not isinstance(candidate, dict) or not candidate.get("path"):
                continue
            got = resolve(candidate["path"])
            if not got or got[1] not in MEDIA_KINDS:
                continue
            path = os.path.realpath(got[0])
            if path not in seen:
                items.append({"path": path, "kind": got[1], "name": os.path.basename(path),
                              "caption": str(candidate.get("caption") or "")[:60]})
                seen.add(path)
    return items


def public_items(tid, extra, resolver=None):
    """talk.extra(dict) → 화면에 보낼 공개 media 목록 [{kind, url, play_url?, thumb?, name, caption?}]."""
    if not isinstance(extra, dict):
        return []
    resolve = resolver or _default_resolve
    out = []
    files = extra.get("media_files")
    if isinstance(files, list) and tid is not None:
        for idx, it in enumerate(files[:MAX_MEDIA]):
            if not isinstance(it, dict) or not it.get("path"):
                continue
            got = resolve(it["path"])
            if not got or got[1] not in MEDIA_KINDS:
                continue
            kind = got[1]
            name = it.get("name") or os.path.basename(got[0])
            url = "/talk/%s/media/%d" % (tid, idx)
            d = {"kind": kind, "url": url, "name": name}
            if kind == "audio" and needs_web_play(got[0]):
                d["play_url"] = url + "?play=1"
            if kind == "video":
                d["thumb"] = url + "/thumb"
            if it.get("caption"):
                d["caption"] = str(it["caption"])[:60]
            out.append(docview.tag(d))
    if out:
        return out
    # Mac 파일 찾기(extra.find.items)에 소리·영상·그림이 있으면 말풍선 안에서 바로 재생·표시되게 연결한다
    fnd = extra.get("find")
    if isinstance(fnd, dict) and isinstance(fnd.get("items"), list):
        for it in fnd["items"]:
            if len(out) >= MAX_MEDIA:
                break
            if not isinstance(it, dict):
                continue
            kind = it.get("kind")
            url = str(it.get("url") or "")
            if kind not in MEDIA_KINDS or not url.startswith("/found/"):
                continue
            name = str(it.get("name") or "")
            d = {"kind": kind, "url": url, "name": name}
            if kind == "audio" and needs_web_play(name):
                d["play_url"] = url + "?play=1"
            if it.get("thumb"):
                d["thumb"] = str(it["thumb"])
            cap = " · ".join(x for x in (name, it.get("where")) if x)
            if cap:
                d["caption"] = cap[:60]
            out.append(docview.tag(d))
    return out


def strip_private(extra):
    """화면에 내보내기 전 내부 로컬 경로(media_files)를 떼어 낸다."""
    if not isinstance(extra, dict) or "media_files" not in extra:
        return extra
    cleaned = {k: v for k, v in extra.items() if k != "media_files"}
    return cleaned or None


def _talk_media_file(store, H, tid, idx):
    r = store.q("SELECT extra FROM talk WHERE id=?", (int(tid),))
    if not r or not r[0]["extra"]:
        return None
    try:
        ex = json.loads(r[0]["extra"])
    except (TypeError, ValueError):
        return None
    files = (ex or {}).get("media_files") if isinstance(ex, dict) else None
    if not isinstance(files, list) or int(idx) < 0 or int(idx) >= len(files):
        return None
    it = files[int(idx)]
    if not isinstance(it, dict) or not it.get("path"):
        return None
    return H._media_file(it["path"]) if hasattr(H, "_media_file") else _default_resolve(it["path"])


def install(srv):
    """server.py 에 미디어 출력 길과 말풍선 미디어 부착을 연결한다."""
    store, H, Bad = srv.STORE, srv.H, srv.Bad
    resolver = H._media_file if hasattr(H, "_media_file") else _default_resolve

    # 1. state.talk[] 에 공개 media 부착 + 내부 media_files 숨김
    raw_talk = store.talk_list

    def talk_list(*a, **k):
        out = raw_talk(*a, **k)
        for d in out:
            try:
                ex = d.get("extra")
                if not isinstance(ex, dict):
                    continue
                med = public_items(d.get("id"), ex, resolver)
                if med:
                    d["media"] = med
                cleaned = strip_private(ex)
                if cleaned is None:
                    d.pop("extra", None)
                else:
                    d["extra"] = cleaned
            except Exception as e:
                _err("talk_list", e)
        return out
    store.talk_list = talk_list

    # 2. 실시간 event: talk 에도 공개 media 부착 + media_files 숨김
    raw_emit = store.emit

    def emit(event, data):
        if event == "talk" and isinstance(data, dict):
            try:
                ex = data.get("extra")
                if isinstance(ex, dict):
                    med = public_items(data.get("id"), ex, resolver)
                    cleaned = strip_private(ex)
                    if med or cleaned is not ex:
                        data = dict(data)
                        if med:
                            data["media"] = med
                        if cleaned is None:
                            data.pop("extra", None)
                        else:
                            data["extra"] = cleaned
            except Exception as e:
                _err("emit", e)
        return raw_emit(event, data)
    store.emit = emit

    # 3. 줄 화면(GET /threads/:id)의 talk 항목에도 공개 media 부착
    try:
        import dispatch
        raw_items = dispatch.thread_items

        def thread_items(st, tid):
            items = raw_items(st, tid)
            ids = [int(it["id"]) for it in items if it.get("kind") == "talk" and it.get("who") != "me" and it.get("id") is not None]
            if not ids:
                return items
            extras = {}
            for r in st.q("SELECT id, extra FROM talk WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids)):
                if r["extra"]:
                    with suppress(TypeError, ValueError):
                        extras[r["id"]] = json.loads(r["extra"])
            for it in items:
                if it.get("kind") == "talk" and it.get("who") != "me" and it.get("id") in extras:
                    try:
                        med = public_items(it["id"], extras[it["id"]], resolver)
                        if med:
                            it["media"] = med
                    except Exception as e:
                        _err("thread_items", e)
            return items
        dispatch.thread_items = thread_items
    except Exception as e:
        _err("dispatch", e)

    # 4. 대화 미디어 파일 서빙 길 (/talk/:id/media/:n, /talk/:id/media/:n/thumb)
    def r_talk_media(h, qs, tid, idx):
        got = _talk_media_file(store, H, tid, idx)
        if not got:
            raise Bad(404, "보여 줄 미디어 파일을 찾지 못했어요.")
        path, kind, ctype = got
        if hasattr(h, "_send_preview") and h._send_preview(qs, path):
            return None
        if kind == "file" or (qs or {}).get("download") == ["1"]:
            return h._send_file_range(path, ctype, attachment_name=os.path.basename(path))
        want_play = str(((qs or {}).get("play") or ["0"])[0]) not in ("0", "", "false")
        if kind == "audio" and want_play:
            conv = playable_audio(path, os.path.join(srv.DATA, "media_cache"))
            if conv:
                path, ctype = conv
        raw = str(((qs or {}).get("raw") or ["0"])[0]) not in ("0", "", "false")
        if kind == "image" and ctype == "image/svg+xml" and not raw and hasattr(H, "_svg_png"):
            with oops.quiet():   # plopfix-468 과 같은 뜻: SVG 는 앱에서도 바로 보이게 PNG 로(?raw=1 은 원본)
                png = H._svg_png(path)
                if png:
                    path, ctype = png, "image/png"
        if hasattr(h, "_send_file_range"):
            h._send_file_range(path, ctype)
        else:
            with open(path, "rb") as fh:
                body = fh.read()
            h.send_response(200)
            h.send_header("Content-Type", ctype)
            h.send_header("Content-Length", str(len(body)))
            h.send_header("Cache-Control", "no-store")
            h.send_header("X-Content-Type-Options", "nosniff")
            h.end_headers()
            h.wfile.write(body)
        return None

    def r_talk_media_thumb(h, qs, tid, idx):
        got = _talk_media_file(store, H, tid, idx)
        if not got:
            raise Bad(404, "미리 보기 그림을 만들 수 없어요.")
        p = h._thumb("tk%s-%s" % (tid, idx), got[0], got[1])
        if not p:
            raise Bad(404, "미리 보기 그림을 만들 수 없어요.")
        with open(p, "rb") as fh:
            body = fh.read()
        h.send_response(200)
        h.send_header("Content-Type", "image/jpeg")
        h.send_header("Content-Length", str(len(body)))
        h.send_header("Cache-Control", "private, max-age=3600")
        h.send_header("X-Content-Type-Options", "nosniff")
        h.end_headers()
        if getattr(h, "command", "GET") != "HEAD":
            h.wfile.write(body)
        return None

    srv.ROUTES[0:0] = [
        (r"/talk/(\d+)/media/(\d+)", "GET", r_talk_media),
        (r"/talk/(\d+)/media/(\d+)/thumb", "GET", r_talk_media_thumb),
    ]
    return True
