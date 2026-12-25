# -*- coding: utf-8 -*-
"""대화·작업 결과의 소리·영상·그림 출력 (플롭-475).

하는 일
  1. 대화·가벼운 부탁 답 끝의 `[보여주기] 경로 | 설명` (또는 `보여 줄 것: 경로 | 설명`) 줄을 떼어
     안전한 미디어 파일(소리·영상·그림)만 골라 talk.extra.media_files 에 남긴다.
     어디 있는지 모르는 것은 `[보여주기] 찾기: 찾을 말`, 인터넷의 사진은 `[보여주기] 웹 사진: 대상 | 장수` 로 적고 worker 가 찾아 붙인다.
     그림은 `[보여주기] 그리기: 제목 | 그릴 모습` 으로 적고 drawing.py 가 그린다.
     실시간으로 글자가 늘어나며 보일 때는 hide() 가 그 줄을 가려 원문 경로가 드러나지 않게 한다.
  2. 화면으로 내보낼 때(state.talk, event: talk, GET /threads/:id) 내부 경로(media_files)는 숨기고
     바로 재생·표시할 수 있는 공개 목록 media[{kind, url, play_url?, thumb?, name, caption?}] 를 붙인다.
     Mac 파일 찾기(extra.find.items)에 소리·영상·그림이 들어 있으면 그것도 바로 media 로 띄운다.
  3. GET /talk/<id>/media/<n> (Range·HEAD·?play=1 지원) · GET /talk/<id>/media/<n>/thumb 길 제공.
  4. 브라우저가 바로 못 트는 macOS 소리 형식(.caf, .aiff, .aif)은 ?play=1 요청 시
     /usr/bin/afconvert 로 WAV/M4A 로 바꿔 DATA/media_cache 에 캐시해 내려 준다.
  5. 집 밖의 기기가 큰 영상을 열면 가벼운 판을 만들어 보낸다(phone_video). 앱은 다 받은 뒤 틀기 때문에,
     느린 통신에서는 40MB 영상이 오는 도중에 끊겨 재생되지 않았다. 원본은 ?orig=1 이나 내려받기(?download=1)로 그대로 받는다.
"""
from __future__ import annotations
from contextlib import suppress
from functools import lru_cache

import oops  # c1-1210
import docview
import hashlib
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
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


_DRAW = re.compile(r"그리기\s*[:：]\s*(.+)")
_REDO = re.compile(r"앞\s*그림\W*|/.+\.(?:jpe?g|png|webp)", re.I)   # 가벼운 AI 는 "앞 그림" 자리에 그 파일을 적기도 한다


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


LIGHT_FROM = 6 * 1024 * 1024       # 이보다 작은 영상은 그대로 보낸다
LIGHT_GOAL = 24 * 1024 * 1024      # 긴 영상도 이쯤에 맞춘다
LIGHT_WAIT = 25                    # 처음 여는 사람이 기다리는 가장 긴 시간(초). 넘으면 이번에는 원본
LIGHT_KEEP = 30 * 86400            # 이만큼 안 본 가벼운 판은 지운다(다시 열면 다시 만든다)
CLIP = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools", "capture", "clip.swift")
_light_one = threading.Lock()      # 바꾸기는 한 번에 하나
_light_now = {}                    # 지금 만드는 것: 열쇠 → Event
_light_lock = threading.Lock()
_sent_orig = {}                    # 원본으로 보내기 시작한 영상: 열쇠 → 언제까지. 이어 받는 조각이 다른 파일에서 오지 않게


def _clip_cmd():
    import devkit
    made = os.path.join(os.path.dirname(CLIP), ".bin", "clip")   # 화면 찍기(tools/appshot.mjs)가 묶어 둔 것
    with oops.quiet():
        if os.access(made, os.X_OK) and os.path.getmtime(made) >= os.path.getmtime(CLIP):
            return [made]
    return devkit.swift("plop-clip", CLIP)


def _light_key(src):
    st = os.stat(src)
    return hashlib.sha1(("light1|%s|%d|%d" % (os.path.realpath(src), st.st_mtime_ns, st.st_size)).encode("utf-8")).hexdigest()[:20], st.st_size


def _make_light(src, out):
    """가벼운 판을 out 에 만든다. 못 만들거나 별로 줄지 않으면 False."""
    cmd = _clip_cmd()
    if not cmd:
        return False
    room = tempfile.mkdtemp(prefix="light-", dir=os.path.dirname(out))   # 만드는 도구가 옆에 남기는 조각까지 함께 치운다
    tmp = os.path.join(room, "a.mp4")
    try:
        r = subprocess.run(cmd + ["light", src, tmp, "--goal", str(LIGHT_GOAL)],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=600)
        if r.returncode == 0 and 0 < os.path.getsize(tmp) < os.path.getsize(src) * 0.7:
            os.replace(tmp, out)
            return True
    except Exception as e:
        oops.note(e)
    finally:
        shutil.rmtree(room, ignore_errors=True)
    return False


def _tidy_light(cache_dir):
    for f in os.listdir(cache_dir):
        if f.endswith((".light.mp4", ".asis")):
            p = os.path.join(cache_dir, f)
            with suppress(OSError):
                if time.time() - os.path.getmtime(p) > LIGHT_KEEP:
                    os.remove(p)


def light_video(src, cache_dir, wait=None):
    """큰 영상의 가벼운 판 경로. 작은 영상이거나, 만들 수 없거나, wait 초 안에 안 되면 None(만들기는 뒤에서 이어진다)."""
    try:
        key, size = _light_key(src)
    except OSError:
        return None
    if size < LIGHT_FROM:
        return None
    out, asis = os.path.join(cache_dir, key + ".light.mp4"), os.path.join(cache_dir, key + ".asis")
    if os.path.isfile(out):
        with suppress(OSError):
            os.utime(out)   # 본 때를 남겨 자주 보는 것은 지우지 않는다
        return out
    if os.path.isfile(asis):
        return None
    with _light_lock:
        done = _light_now.get(key)
        if done is None:
            done = _light_now[key] = threading.Event()

            def run():
                try:
                    with _light_one:
                        os.makedirs(cache_dir, exist_ok=True)
                        _tidy_light(cache_dir)
                        if not os.path.isfile(out) and not _make_light(src, out):
                            with open(asis, "w"):   # 줄일 것이 없는 영상: 다시 해 보지 않는다
                                pass
                except Exception as e:
                    _err("light", e)
                finally:
                    with _light_lock:
                        _light_now.pop(key, None)
                    done.set()
            threading.Thread(target=run, daemon=True, name="light-video").start()
    done.wait(wait)
    return out if os.path.isfile(out) else None


def phone_video(h, path, cache_dir):
    """집 밖의 기기가 보려고 연 큰 영상이면 가벼운 판의 경로, 아니면 None(원본 그대로)."""
    from urllib.parse import parse_qs, urlparse
    if not h.via_tunnel() or h.headers.get("X-Plop-Via") == "lan":
        return None   # 이 Mac 이나 같은 Wi-Fi 에서는 원본이 바로 간다
    qs = parse_qs(urlparse(h.path or "").query)
    if any(qs.get(k) == ["1"] for k in ("orig", "download", "raw")):
        return None
    try:
        key = _light_key(path)[0]
    except OSError:
        return None
    now = time.time()
    if _sent_orig.get(key, 0) > now:
        return None
    got = light_video(path, cache_dir, LIGHT_WAIT)
    if not got and h.headers.get("Range"):
        for k in [k for k, t in list(_sent_orig.items()) if t < now]:
            _sent_orig.pop(k, None)
        _sent_orig[key] = now + 600
    return got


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
    wants 목록을 주면 찾아서 보여 달라는 줄을 담는다: ("find", 찾을 말), ("web", 대상, 장수), 그 자리에 없는 파일은 ("lost", 이름),
    그려 달라는 줄은 ("draw", 제목, 그릴 모습, 고칠 앞 그림을 가리킨 말이나 "")."""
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
        draw = _DRAW.fullmatch(raw)
        if wants is not None and draw:
            parts = [p.strip() for p in draw[1].split("|") if p.strip()]
            redo = parts.pop() if len(parts) > 1 and _REDO.fullmatch(parts[-1]) else ""
            if parts:
                wants.append(("draw", parts[0][:60], ", ".join(parts[1:]) or parts[0], redo))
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
    items = list(previous)   # 카드의 사진과 지도는 자리 번호로 가리키니 자르거나 옮기지 않는다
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
            if sum(1 for it in items if not it.get("in")) >= MAX_MEDIA:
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


# 사진의 이름. 저장된 파일의 이름은 사람이 볼 것이 아니라서 화면에 내보내지 않는다
_PIC_EXT = re.compile(r"\.(?:jpe?g|png|webp|gif|heic|heif|avif|svg|bmp|tiff?)$", re.I)
_CODE = re.compile(r"(?=.*\d)[0-9a-f]{8,}|[A-Za-z]{0,6}[\d.:()]+", re.I)          # 지은 글자와 숫자: eef3728f…, IMG7043, 20251225, (2)
_PLAIN = re.compile(r"plop|플롭|kakaotalk|screenshot|subject|img|dsc|image|photo|pic(?:ture)?|download|untitled|unnamed|thumb|file|사진|그림|이미지", re.I)


def _pic_word(s):
    """파일 이름이나 긴 설명 → 무엇인지 알려 주는 짧은 말. 뜻 있는 말이 없으면 빈 글."""
    s = " ".join(str(s or "").split())
    if _PIC_EXT.search(s):
        words = []
        for w in re.split(r"[\s_\-]+", _PIC_EXT.sub("", s)):
            if _CODE.fullmatch(w) or not words and _PLAIN.fullmatch(w):
                if words:
                    break   # 이름 뒤의 날짜와 번호부터는 버린다
            elif w:
                words.append(w)
        s = " ".join(words)
    if len(s) > 24:   # 웹 쪽의 제목처럼 긴 것은 첫 마디만
        s = next((p for p in re.split(r"\s+[|:·–—-]\s+|\s*[|(\[]|,\s", s) if len(p) > 1), s)
    return s[:40].strip()


def pic_names(files):
    """그림들의 이름 → [(이름, 사진 아래에 보일지, 저장할 이름)]. 서로 다른 것이 여럿일 때만 아래에 보인다: 하나뿐이거나 모두 같은 것이면 답의 글이 이미 말한다."""
    names = [_pic_word(f.get("caption")) or _pic_word(f.get("name")) for f in files]
    show = len(set(names) - {""}) > 1
    out = []
    for i, (f, n) in enumerate(zip(files, names)):
        same = [k for k, x in enumerate(names) if x == n]
        ext = os.path.splitext(str(f.get("path") or f.get("name") or ""))[1].lower().replace(".jpeg", ".jpg") or ".jpg"
        stem = " ".join(re.sub(r'[\\/:*?"<>|]', " ", n).split()) or "사진"
        out.append((n, show and bool(n), stem + (" %d" % (same.index(i) + 1) if len(same) > 1 else "") + ext))
    return out


def pic_ratio(path):
    """그림의 너비 나누기 높이(JPEG, PNG). 모르면 None."""
    with suppress(OSError, ValueError, ZeroDivisionError, IndexError):
        return _ratio(path, os.path.getmtime(path))
    return None


@lru_cache(maxsize=512)
def _ratio(path, _mtime):
    with open(path, "rb") as f:
        head = f.read(300_000)
    if head[:8] == b"\x89PNG\r\n\x1a\n":
        return round(int.from_bytes(head[16:20], "big") / int.from_bytes(head[20:24], "big"), 3)
    import webphotos
    size = webphotos._size(head)
    if not size:
        return None
    at = head.find(b"Exif\0\0", 0, 4096) + 6   # 폰으로 찍은 사진은 돌려서 보라는 표시가 따로 있다
    if at > 5:
        end = "little" if head[at:at + 2] == b"II" else "big"
        num = lambda i, n: int.from_bytes(head[i:i + n], end)
        first = at + num(at + 4, 4)
        if any(num(i, 2) == 0x112 and num(i + 8, 2) > 4 for i in range(first + 2, first + 2 + 12 * num(first, 2), 12)):
            size = size[::-1]
    return round(size[0] / size[1], 3)


def _name_pics(items, files):
    """화면에 보낼 그림들에서 파일 이름을 빼고 이름(title), 저장할 이름(save), 너비 나누기 높이(ratio)를 붙인다."""
    pics = [(d, f) for d, f in zip(items, files) if d["kind"] == "image"]
    for (d, f), (title, show, save) in zip(pics, pic_names([f for _, f in pics])):
        d.pop("name", None)
        d.pop("caption", None)
        d["save"] = save
        if title:
            d["title"] = title
        if show:
            d["caption"] = title
        ratio = pic_ratio(f.get("path") or "")
        if ratio:
            d["ratio"] = ratio
    return items


def public_items(tid, extra, resolver=None):
    """talk.extra(dict) → 화면에 보낼 공개 media 목록 [{kind, url, play_url?, thumb?, name, caption?}]."""
    if not isinstance(extra, dict):
        return []
    resolve = resolver or _default_resolve
    out, src = [], []
    files = extra.get("media_files")
    if isinstance(files, list) and tid is not None:
        for idx, it in enumerate(files):
            if len(out) >= MAX_MEDIA:
                break
            if not isinstance(it, dict) or not it.get("path") or it.get("in") in ("map", "video"):   # 지도와 영상 첫 장면은 글 덩이가 가리킨다 (richtalk)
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
            if it.get("in"):
                d["in"] = it["in"]
            out.append(docview.tag(d))
            src.append(it)
    if out:
        return _name_pics(out, src)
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
            if kind == "image":
                [(name, _, d["save"])] = pic_names([it])
                del d["name"]
                if name:
                    d["title"] = name
            cap = " · ".join(x for x in (name, it.get("where")) if x)
            if cap:
                d["caption"] = cap[:60]
            out.append(docview.tag(d))
    return out


def strip_private(extra):
    """화면에 내보내기 전 내부 로컬 경로(media_files)를 떼어 낸다."""
    if not isinstance(extra, dict) or "media_files" not in extra and "rich" not in extra:
        return extra
    cleaned = {k: v for k, v in extra.items() if k not in ("media_files", "rich")}
    return cleaned or None


def _save_name(store, tid, idx, path):
    """대화의 그림을 내려받을 때의 이름: 화면이 아는 이름(save)과 같게."""
    with oops.quiet():
        r = store.q("SELECT extra FROM talk WHERE id=?", (int(tid),))
        files = json.loads(r[0]["extra"])["media_files"]
        pics = [(n, f) for n, f in enumerate(files) if f.get("kind") == "image"]
        return dict(zip([n for n, _ in pics], [s for _, _, s in pic_names([f for _, f in pics])]))[int(idx)]
    return os.path.basename(path)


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


def _fill(d, extra, tid):
    """카드·지도·영상에 찾아 둔 것을 끼운다 (richtalk.py)."""
    if isinstance(extra, dict) and extra.get("rich"):
        import richtalk
        richtalk.fill(d, extra, tid)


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
                _fill(d, ex, d.get("id"))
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
                        _fill(data, ex, data.get("id"))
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
                        _fill(it, extras[it["id"]], it["id"])
                    except Exception as e:
                        _err("thread_items", e)
            return items
        dispatch.thread_items = thread_items
    except Exception as e:
        _err("dispatch", e)

    # 일이 큰 영상을 남기면 가벼운 판을 미리 만들어 둔다. 알림을 누르고 들어왔을 때 기다리지 않게.
    def warm(_out, jid, summary, path, result_text=None):
        def run():
            with oops.quiet():
                rep = json.loads((store.job(int(jid)) or {}).get("report") or "{}")
                for p in [path] + [f.get("path") for f in rep.get("show_files") or [] if isinstance(f, dict)]:
                    got = resolver(p) if p else None
                    if got and got[1] == "video":
                        light_video(got[0], os.path.join(srv.DATA, "media_cache"))
        threading.Thread(target=run, daemon=True, name="light-warm").start()
    hooks.post(store, "finish_job", warm, by="mediaout")

    # 4. 대화 미디어 파일 서빙 길 (/talk/:id/media/:n, /talk/:id/media/:n/thumb)
    def r_talk_media(h, qs, tid, idx):
        got = _talk_media_file(store, H, tid, idx)
        if not got:
            raise Bad(404, "보여 줄 미디어 파일을 찾지 못했어요.")
        path, kind, ctype = got
        if hasattr(h, "_send_preview") and h._send_preview(qs, path):
            return None
        if kind == "file" or (qs or {}).get("download") == ["1"]:
            return h._send_file_range(path, ctype, attachment_name=_save_name(store, tid, idx, path) if kind == "image" else os.path.basename(path))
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
