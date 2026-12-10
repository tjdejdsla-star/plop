# -*- coding: utf-8 -*-
"""터널로 들어온 요청의 Cloudflare 로그인 증표(Cf-Access-Jwt-Assertion)를 플롭이 직접 확인한다 (보안 1130).

지금까지 플롭은 Cloudflare Access 가 앞에서 막아 준다고 믿기만 했다. Access 설정이 잘못 바뀌거나
누가 터널을 우회하면 플롭이 통째로 열린다. 그래서 겹으로 한 번 더 본다.

설정(data/config.json 의 "access"):
  mode   "log"(기본, 확인해서 기록만 하고 막지 않음) | "enforce"(틀리면 막음) | "off"
  team   Cloudflare Zero Trust 팀 이름(예: "my-team" → https://my-team.cloudflareaccess.com)
  aud    받을 Access 앱 AUD 값 목록. 비어 있으면 aud 는 보지 않음
  owners 사람 로그인으로 받을 이메일 목록. 비어 있으면 서명이 맞는 사람 로그인은 모두 받음
  apps   서비스 토큰(앱·단축어 열쇠)으로 받을 common_name(Client ID) 목록. 비어 있으면 서명이 맞는 서비스 토큰은 모두 받음

기록: data/access-guard.log 에 한 줄씩(시각, 결과, 이유, 누구, 방법, 경로). 증표 값과 주소 뒤 물음은 남기지 않는다.
파이썬 기본 기능만 쓴다. 서명 확인은 projects/mac-screen/access.py 와 같은 방식.
"""
from __future__ import annotations
import oops  # c1-1210
import base64, hashlib, hmac, json, os, subprocess, threading, time, urllib.request

import config

HERE = os.path.dirname(os.path.abspath(__file__))
LOG = os.path.join(os.environ.get("HUB_DATA") or os.path.join(HERE, "data"), "access-guard.log")
SHA256_PREFIX = bytes.fromhex("3031300d060960864801650304020105000420")
_lock = threading.Lock()
_keys = {}          # kid -> (n, e)
_fetched = 0.0
_team_loaded = ""
STATS = {"ok": 0, "bad": 0, "last_bad": None}


def b64u(s):
    return base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))


def rsa_sha256_ok(n, e, signed, sig):
    """RSASSA-PKCS1-v1_5 + SHA-256 서명 확인."""
    k = (n.bit_length() + 7) // 8
    if len(sig) != k or k < 256:          # 2048비트 미만 열쇠는 받지 않음
        return False
    em = pow(int.from_bytes(sig, "big"), e, n).to_bytes(k, "big")
    t = SHA256_PREFIX + hashlib.sha256(signed).digest()
    want = b"\x00\x01" + b"\xff" * (k - len(t) - 3) + b"\x00" + t
    return hmac.compare_digest(em, want)


def conf():
    try:
        c = config.get().get("access")
    except Exception:
        c = None
    c = c if isinstance(c, dict) else {}
    mode = c.get("mode") if c.get("mode") in ("log", "enforce", "off") else "log"
    lst = lambda k: [str(x).strip().lower() if k == "owners" else str(x).strip() for x in (c.get(k) or []) if str(x).strip()]
    return {"mode": mode, "team": str(c.get("team") or "").strip(), "aud": lst("aud"), "owners": lst("owners"),
            "apps": lst("apps"), "certs_file": str(c.get("certs_file") or "")}


def _refresh(c, force=False):
    """서명 열쇠를 받는다. 30초에 한 번까지만. 실패하면 있던 열쇠를 그대로 쓴다."""
    global _fetched, _keys, _team_loaded
    with _lock:
        if not force and time.time() - _fetched < 30 and _team_loaded == c["team"]:
            return
        _fetched = time.time()
    try:
        if c["certs_file"]:
            with open(c["certs_file"], "rb") as f:
                raw = f.read(200000)
        else:
            url = "https://%s.cloudflareaccess.com/cdn-cgi/access/certs" % c["team"]
            try:
                with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "plop-hub"}), timeout=6) as r:
                    raw = r.read(200000)
            except Exception:
                # 파이썬에 인증서 묶음이 없는 Mac 이 있어 그때는 Mac 의 curl 로 받는다
                raw = subprocess.run(["/usr/bin/curl", "-fsS", "--max-time", "6", url],
                                     capture_output=True, timeout=10, check=True).stdout[:200000]
        keys = {}
        for k in json.loads(raw).get("keys", []):
            if k.get("kty") == "RSA" and k.get("kid"):
                keys[k["kid"]] = (int.from_bytes(b64u(k["n"]), "big"), int.from_bytes(b64u(k["e"]), "big"))
        if keys:
            with _lock:
                _keys, _team_loaded = keys, c["team"]
    except Exception as _oops_e:
        oops.note(_oops_e)


def claims(token, c, now=None):
    """(증표 내용, 이유). 서명·발급처·aud·시간을 확인한 것만 돌려준다."""
    now = time.time() if now is None else now
    try:
        h, p, s = token.split(".")
        head, body, sig = json.loads(b64u(h)), json.loads(b64u(p)), b64u(s)
    except Exception:
        return None, "jwt-shape"
    if not isinstance(body, dict) or not isinstance(head, dict) or head.get("alg") != "RS256":
        return None, "jwt-alg"
    kid = head.get("kid")
    if kid not in _keys or _team_loaded != c["team"]:
        _refresh(c, force=kid not in _keys and time.time() - _fetched > 60)
    key = _keys.get(kid)
    if not key:
        return None, "jwt-key"
    if not rsa_sha256_ok(key[0], key[1], (h + "." + p).encode("ascii"), sig):
        return None, "jwt-sign"
    if c["team"] and body.get("iss") != "https://%s.cloudflareaccess.com" % c["team"]:
        return None, "jwt-iss"
    if c["aud"]:
        aud = body.get("aud")
        aud = aud if isinstance(aud, list) else [aud]
        if not any(a in c["aud"] for a in aud):
            return None, "jwt-aud"
    try:
        if float(body.get("exp", 0)) < now - 30:
            return None, "jwt-old"
        if float(body.get("nbf", body.get("iat", 0)) or 0) > now + 120:
            return None, "jwt-early"
    except (TypeError, ValueError):
        return None, "jwt-time"
    return body, ""


def check(headers, now=None):
    """(통과, 누구, 이유). 누구는 'email:주소' 또는 'app:앞6자리'. 모드와 상관없이 판단만 한다."""
    c = conf()
    if c["mode"] == "off":
        return True, "", "off"
    if not c["team"] and not c["certs_file"]:
        return False, "", "no-team"
    token = headers.get("Cf-Access-Jwt-Assertion") or ""
    if not token:
        return False, "", "no-jwt"
    body, why = claims(token, c, now)
    if body is None:
        return False, "", why
    email = str(body.get("email") or "").strip().lower()
    if email:
        if c["owners"] and email not in c["owners"]:
            return False, "email:" + email, "not-owner"
        return True, "email:" + email, ""
    cn = str(body.get("common_name") or "")[:80]
    if not cn:
        return False, "", "jwt-no-who"
    who = "app:" + cn[:6]
    if c["apps"] and cn not in c["apps"]:
        return False, who, "app-not-listed"
    return True, who, ""


_last_line = {}


def _log(ok, why, who, method, path, mode):
    # 같은 결과가 줄줄이 쌓이지 않게, 같은 (결과, 이유, 누구) 는 10분에 한 줄만
    sig = (ok, why, who)
    t = time.time()
    if t - _last_line.get(sig, 0) < 600:
        return
    _last_line[sig] = t
    try:
        if os.path.exists(LOG) and os.path.getsize(LOG) > 2 * 1024 * 1024:
            os.replace(LOG, LOG + ".1")
        fd = os.open(LOG, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
        with os.fdopen(fd, "a", encoding="utf-8") as f:
            f.write("%s\t%s\t%s\t%s\t%s\t%s\t%s\n" % (time.strftime("%Y-%m-%d %H:%M:%S"), mode, "ok" if ok else "bad",
                                                     why or "-", who or "-", method, (path or "").split("?")[0][:120]))
    except OSError:
        pass


def _relay(headers):
    """계정 서버 중계로 온 요청인지(로그인·연동 스레드의 account.py, 켤 때마다 바뀌는 X-Plop-Relay 표시를 비교).
    그 요청은 계정 서버가 세션을 확인했고 Cloudflare 증표가 없으므로 여기서는 보지 않는다. account.py 가 없으면 False."""
    try:   # 폰 연결(link.py): Noise 로 기기를 이미 확인함
        import link
        if link.is_link(headers):
            return True
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        import account
        return bool(account.is_relay(headers))
    except Exception:
        return False


def gate(headers, method, path):
    """서버의 guard() 가 터널로 온 요청에만 부른다. 막아야 하면 False.
    log 모드에서는 판단을 기록만 하고 늘 True."""
    mode = conf()["mode"]
    if mode == "off" or _relay(headers):
        return True
    try:
        ok, who, why = check(headers)
    except Exception as e:     # 확인 코드가 깨져도 log 모드에서는 플롭을 막지 않는다
        ok, who, why = False, "", "error-" + type(e).__name__
    STATS["ok" if ok else "bad"] += 1
    if not ok:
        STATS["last_bad"] = {"at": int(time.time()), "why": why}
    _log(ok, why, who, method, path, mode)
    return ok or mode != "enforce"


def warm():
    """서버가 켜질 때 따로 도는 줄에서 서명 열쇠를 미리 받아 둔다(첫 요청이 기다리지 않게)."""
    c = conf()
    if c["mode"] != "off" and (c["team"] or c["certs_file"]):
        threading.Thread(target=_refresh, args=(c, True), daemon=True).start()


def status():
    """화면·/health 에 보일 한 줄 상태."""
    c = conf()
    return {"mode": c["mode"], "team": bool(c["team"]), "ok": STATS["ok"], "bad": STATS["bad"], "last_bad": STATS["last_bad"]}
