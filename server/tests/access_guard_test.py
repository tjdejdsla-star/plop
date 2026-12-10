# -*- coding: utf-8 -*-
"""access_guard.py 시험. 가짜 Cloudflare 서명 열쇠로 증표를 만들어 확인한다.
쓰는 법: python3 tests/access_guard_test.py <access_guard.py 가 든 폴더>
열쇠 만들기에 openssl 명령을 쓴다(Mac·리눅스 기본). 바깥으로 아무것도 보내지 않는다."""
import base64, json, os, subprocess, sys, tempfile, time, types

src = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), ".."))
tmp = tempfile.mkdtemp()
CONF = {}
fake = types.ModuleType("config"); fake.get = lambda: {"access": CONF}
sys.modules["config"] = fake
sys.path.insert(0, src)
import access_guard as ag
ag.LOG = os.path.join(tmp, "access-guard.log")

def b64u(b): return base64.urlsafe_b64encode(b).rstrip(b"=").decode()

def newkey(name):
    pem = os.path.join(tmp, name + ".pem")
    subprocess.run(["openssl", "genrsa", "-out", pem, "2048"], check=True, capture_output=True)
    txt = subprocess.run(["openssl", "rsa", "-in", pem, "-noout", "-modulus"], check=True, capture_output=True, text=True).stdout
    n = int(txt.strip().split("=", 1)[1], 16)
    return pem, n

def sign(pem, kid, body, alg="RS256"):
    h = b64u(json.dumps({"alg": alg, "kid": kid}).encode()); p = b64u(json.dumps(body).encode())
    with open(os.path.join(tmp, "m"), "wb") as f: f.write((h + "." + p).encode())
    sig = subprocess.run(["openssl", "dgst", "-sha256", "-sign", pem, os.path.join(tmp, "m")], check=True, capture_output=True).stdout
    return h + "." + p + "." + b64u(sig)

pem, n = newkey("k1"); pem2, n2 = newkey("k2")
certs = os.path.join(tmp, "certs.json")
json.dump({"keys": [{"kty": "RSA", "kid": "k1", "n": b64u(n.to_bytes(256, "big")), "e": "AQAB"}]}, open(certs, "w"))
ISS = "https://team-x.cloudflareaccess.com"
now = time.time()
person = {"iss": ISS, "aud": ["AUD1"], "email": "Owner@Example.com", "exp": now + 600, "iat": now - 5}
app = {"iss": ISS, "aud": ["AUD1"], "common_name": "abc123.access", "exp": now + 600, "iat": now - 5}
fails = []
def expect(name, headers, want_ok, want_why=None):
    ok, who, why = ag.check(headers)
    good = ok == want_ok and (want_why is None or why == want_why)
    print(("통과 " if good else "실패 ") + name, ok, who, why)
    if not good: fails.append(name)

CONF.clear(); CONF.update({"mode": "log", "team": "team-x", "certs_file": certs})
H = lambda t: {"Cf-Access-Jwt-Assertion": t}
expect("사람 로그인", H(sign(pem, "k1", person)), True)
expect("서비스 토큰", H(sign(pem, "k1", app)), True)
expect("증표 없음", {}, False, "no-jwt")
expect("모양 틀림", H("a.b"), False, "jwt-shape")
expect("다른 열쇠로 서명", H(sign(pem2, "k1", person)), False, "jwt-sign")
expect("모르는 kid", H(sign(pem2, "k9", person)), False, "jwt-key")
expect("alg none", H(sign(pem, "k1", person, alg="none")), False, "jwt-alg")
expect("발급처 다름", H(sign(pem, "k1", dict(person, iss="https://evil.cloudflareaccess.com"))), False, "jwt-iss")
expect("만료", H(sign(pem, "k1", dict(person, exp=now - 100))), False, "jwt-old")
expect("미래 발급", H(sign(pem, "k1", dict(person, iat=now + 1000, nbf=now + 1000))), False, "jwt-early")
tok = sign(pem, "k1", person); h, p, s = tok.split(".")
p2 = b64u(json.dumps(dict(person, email="attacker@x.com")).encode())
expect("내용 바꿔치기", H(h + "." + p2 + "." + s), False, "jwt-sign")
CONF.update({"aud": ["AUD2"]})
expect("aud 다름", H(sign(pem, "k1", person)), False, "jwt-aud")
CONF.update({"aud": ["AUD1"], "owners": ["owner@example.com"], "apps": ["abc123.access"]})
expect("주인 이메일(대소문자)", H(sign(pem, "k1", person)), True)
expect("주인 아님", H(sign(pem, "k1", dict(person, email="other@example.com"))), False, "not-owner")
expect("적어 둔 앱", H(sign(pem, "k1", app)), True)
expect("안 적은 앱", H(sign(pem, "k1", dict(app, common_name="zzz.access"))), False, "app-not-listed")
expect("누구도 없음", H(sign(pem, "k1", {"iss": ISS, "aud": ["AUD1"], "exp": now + 600})), False, "jwt-no-who")

# 모드: log 는 늘 통과(기록만), enforce 는 막음, off 는 보지 않음
CONF.update({"mode": "log"}); r1 = ag.gate({}, "GET", "/state?x=secret")
CONF.update({"mode": "enforce"}); r2 = ag.gate({}, "GET", "/state"); r3 = ag.gate(H(sign(pem, "k1", person)), "POST", "/capture")
CONF.update({"mode": "off"}); r4 = ag.gate({}, "GET", "/state")
for name, got, want in (("log 모드는 막지 않음", r1, True), ("enforce 는 막음", r2, False), ("enforce 맞는 증표 통과", r3, True), ("off", r4, True)):
    print(("통과 " if got == want else "실패 ") + name, got); fails += [] if got == want else [name]
CONF.update({"mode": "log", "team": "", "certs_file": ""})
expect("팀 이름 없음", H(tok), False, "no-team")
log = open(ag.LOG, encoding="utf-8").read()
for name, cond in (("기록에 물음 안 남김", "secret" not in log), ("기록에 증표 안 남김", tok.split(".")[2][:20] not in log),
                   ("기록 파일 600", oct(os.stat(ag.LOG).st_mode & 0o777) == "0o600")):
    print(("통과 " if cond else "실패 ") + name); fails += [] if cond else [name]
print("결과: %d개 실패" % len(fails) if fails else "결과: 모두 통과")
sys.exit(1 if fails else 0)
