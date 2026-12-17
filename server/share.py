# -*- coding: utf-8 -*-
"""결과를 기한 있는 보기 전용 링크로 (대조 238, 12-11).

끝난 일의 결과(제목·요약·결과 글)를 이 Mac 에서 잠가(AES-GCM, 새 열쇠) 중계(link.relay)에 맡기고,
열쇠는 링크의 # 뒤에만 넣는다: https://<중계>/s/<id>#<열쇠>. 중계는 잠긴 글만 들고 있어 내용을 못 본다.
기한(1~30일, 기본 7일)이 지나면 중계가 지우고, 언제든 거둘 수 있다. 파일 경로·집 경로는 글에서 뺀다.

GET  /shares                 → {"items": [{id, job, title, url, until, live}]}
POST /share {"job", "days"?} → {"ok", "url", "id", "until"}
POST /share/<id>/stop        → {"ok"}
"""
from __future__ import annotations

import json
import os
import re
import time
import urllib.request

import oops

_S = {"store": None}
KEEP = 50
AD = b"plop-share/1"


def _path():
    d = os.environ.get("HUB_DATA") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")
    os.makedirs(d, exist_ok=True)
    return os.path.join(d, "shares.json")


def _load():
    try:
        with open(_path(), encoding="utf-8") as f:
            v = json.load(f)
        return v if isinstance(v, list) else []
    except (OSError, ValueError):
        return []


def _save(v):
    p = _path()
    tmp = p + ".tmp"
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        json.dump(v[-KEEP:], f, ensure_ascii=False, indent=1)
    os.replace(tmp, p)


_HOME = re.compile(r"(/Users/[^/\s]+|/home/[^/\s]+|~)(/[^\s)\]]*)?")


def blocks(text):
    """결과 글 → 보기 조각. 마크다운 기호는 떼고, 집·파일 경로는 뺀다."""
    out, code = [], None
    for ln in str(text or "").splitlines():
        if ln.strip().startswith("```"):
            if code is None:
                code = []
            else:
                out.append({"t": "code", "s": "\n".join(code)[:20000]})
                code = None
            continue
        if code is not None:
            code.append(_HOME.sub("…", ln))
            continue
        s = _HOME.sub("…", ln).strip()
        if not s:
            continue
        m = re.match(r"^#{1,6}\s+(.*)", s)
        if m:
            out.append({"t": "h", "s": m.group(1).strip("* ")})
            continue
        m = re.match(r"^(?:[-*•]|\d+[.)])\s+(.*)", s)
        s2 = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", (m.group(1) if m else s))
        s2 = re.sub(r"(\*\*|__|`)", "", s2)
        if re.match(r"^(파일|경로|file)\s*[:：]", s2, re.I):
            continue
        out.append({"t": "li" if m else "p", "s": s2})
    if code:
        out.append({"t": "code", "s": "\n".join(code)[:20000]})
    return out[:600]


def content(store, jid):
    j = store.job(int(jid)) if hasattr(store, "job") else None
    if not j:
        raise KeyError(jid)
    d = store.q("SELECT title, summary FROM done WHERE job_id=? ORDER BY at DESC LIMIT 1", (int(jid),))
    title = (d[0]["title"] if d else None) or j.get("title") or "결과"
    summary = (d[0]["summary"] if d else None) or j.get("summary") or ""
    body = j.get("result_text") or ""
    try:
        import flow
        title = flow.plain(title, 80)
    except Exception:
        pass
    bl = blocks(summary) + ([{"t": "h", "s": "자세히"}] + blocks(body) if body and body.strip() != summary.strip() else [])
    when = time.localtime(float(j.get("finished") or time.time()))
    return {"v": 1, "title": title, "meta": "%d월 %d일 plop 결과" % (when.tm_mon, when.tm_mday), "blocks": bl}


def seal(obj):
    import link  # noqa: F401  vendor/ 의 cryptography 를 길에 올림
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM
    import linkcrypto as lc
    key = AESGCM.generate_key(bit_length=256)
    nonce = os.urandom(12)
    ct = AESGCM(key).encrypt(nonce, json.dumps(obj, ensure_ascii=False).encode("utf-8"), AD)
    return lc.b64u(nonce + ct), lc.b64u(key)


def _relay():
    import link
    import linkcrypto as lc
    lk = link.LINK
    if not lk:
        raise RuntimeError("폰 연결(중계)이 꺼져 있어 링크를 만들 수 없어요")
    return lk.relay.rstrip("/"), lk.room, lc.b64u(lk.host_token)


def _post(url, body, tok):
    req = urllib.request.Request(url, data=json.dumps(body).encode("utf-8"),
                                 headers={"Content-Type": "application/json", "Authorization": "Bearer " + tok, "User-Agent": "plop"})
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.load(r)


def make(store, jid, days=7, post=None, relay=None):
    days = max(1, min(30, int(days or 7)))
    c, key = seal(content(store, jid))
    if len(c) > 1400000:
        raise ValueError("결과가 너무 커서 링크로 보낼 수 없어요")
    base, room, tok = relay or _relay()
    r = (post or _post)(base + "/v1/share/put", {"room": room, "c": c, "days": days}, tok)
    if not r.get("ok"):
        raise RuntimeError("중계가 받지 않았어요(%s)" % r.get("error"))
    url = "%s/s/%s#%s" % (base, r["id"], key)
    rec = {"id": r["id"], "job": int(jid), "title": content(store, jid)["title"], "url": url,
           "until": int(r["until"] / 1000) if r["until"] > 1e11 else int(r["until"]), "at": int(time.time())}
    v = _load()
    v.append(rec)
    _save(v)
    return dict(rec, ok=True)


def stop(sid, post=None, relay=None):
    v = _load()
    rec = next((x for x in v if x.get("id") == sid), None)
    if not rec:
        raise KeyError(sid)
    base, room, tok = relay or _relay()
    try:
        (post or _post)(base + "/v1/share/stop", {"room": room, "id": sid}, tok)
    except Exception as e:   # 이미 지워졌으면(404) 그대로 거둔 것으로
        oops.note(e)
    rec["stopped"] = int(time.time())
    _save(v)
    return {"ok": True}


def listing():
    now = time.time()
    return {"items": [dict(x, live=not x.get("stopped") and x.get("until", 0) > now) for x in reversed(_load())]}


def install(srv):
    Bad = srv.Bad
    store = srv.STORE
    _S["store"] = store

    def r_list(h, qs):
        return listing()

    def r_make(h, qs):
        d = h.body() or {}
        try:
            return make(store, int(d.get("job")), d.get("days") or 7)
        except (KeyError, TypeError, ValueError) as e:
            raise Bad(400, str(e) if isinstance(e, ValueError) and str(e) else "그 결과를 찾지 못했어요.")
        except RuntimeError as e:
            raise Bad(503, str(e))
        except Exception as e:
            raise Bad(502, "중계에 닿지 못했어요(%s)." % type(e).__name__)

    def r_stop(h, qs, sid):
        h.body()
        try:
            return stop(sid)
        except KeyError:
            raise Bad(404, "그런 링크가 없어요.")

    srv.ROUTES += [(r"/shares", "GET", r_list), (r"/share", "POST", r_make), (r"/share/([A-Za-z0-9_-]{22})/stop", "POST", r_stop)]
    return True
