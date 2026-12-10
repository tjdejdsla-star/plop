# -*- coding: utf-8 -*-
"""plop 연결 암호(Noise IK) — 폰·Mac 이 둘만 아는 열쇠로 잠그는 부분.

Noise_IK_25519_ChaChaPoly_SHA256 (https://noiseprotocol.org/noise.html) 을 그대로 따른다.
  폰(initiator) 은 QR 로 Mac 의 공개 열쇠를 미리 안다.  -> e, es, s, ss   (폰 열쇠도 잠가서 보냄)
  Mac(responder) 은 폰 열쇠가 짝지은 목록에 있는지 본다. <- e, ee, se
그래서 중계는 내용을 못 보고, Mac 은 기기마다 따로 끊을 수 있고, 매번 새 열쇠라 지난 대화가 새지 않는다.

cryptography 패키지(X25519, ChaCha20-Poly1305)를 쓴다. 다른 구현(Swift CryptoKit, JS noble)과
맞는지는 tests/vectors.json 으로 확인한다.
"""
from __future__ import annotations

import base64
import hashlib
import hmac
import os
import struct

from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey, X25519PublicKey
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
from cryptography.hazmat.primitives import serialization

PROTOCOL = b"Noise_IK_25519_ChaChaPoly_SHA256"   # 꼭 32바이트라 그대로 h 가 된다
PROLOGUE = b"plop-link/1"
DHLEN = 32
TAGLEN = 16
MAX_MSG = 65535
MAX_PLAIN = MAX_MSG - TAGLEN
NONCE_MAX = 2 ** 64 - 1


class NoiseError(Exception):
    pass


# ---------------------------------------------------------------- 작은 도구
def b64u(raw: bytes) -> str:
    return base64.urlsafe_b64encode(raw).decode("ascii").rstrip("=")


def unb64u(s: str) -> bytes:
    s = s.strip()
    return base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))


def _raw_pub(pub: X25519PublicKey) -> bytes:
    return pub.public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)


class KeyPair:
    def __init__(self, priv: X25519PrivateKey):
        self.priv = priv
        self.pub = _raw_pub(priv.public_key())

    @classmethod
    def generate(cls):
        return cls(X25519PrivateKey.generate())

    @classmethod
    def from_private(cls, raw: bytes):
        return cls(X25519PrivateKey.from_private_bytes(raw))

    def private_bytes(self) -> bytes:
        return self.priv.private_bytes(serialization.Encoding.Raw, serialization.PrivateFormat.Raw,
                                       serialization.NoEncryption())

    def dh(self, pub: bytes) -> bytes:
        pub = bytes(pub)
        if len(pub) != DHLEN:
            raise NoiseError("bad public key")
        out = self.priv.exchange(X25519PublicKey.from_public_bytes(pub))
        if out == b"\x00" * 32:       # 낮은 차수 점 막기
            raise NoiseError("weak key")
        return out


def _hkdf(ck: bytes, ikm: bytes, n: int):
    temp = hmac.new(ck, ikm, hashlib.sha256).digest()
    o1 = hmac.new(temp, b"\x01", hashlib.sha256).digest()
    if n == 1:
        return (o1,)
    o2 = hmac.new(temp, o1 + b"\x02", hashlib.sha256).digest()
    return o1, o2


def _nonce(n: int) -> bytes:
    return b"\x00\x00\x00\x00" + struct.pack("<Q", n)


# ---------------------------------------------------------------- CipherState
class CipherState:
    def __init__(self, key: bytes | None = None):
        self.k = key
        self.n = 0
        self._aead = ChaCha20Poly1305(key) if key else None

    def has_key(self):
        return self.k is not None

    def encrypt(self, ad: bytes, plain: bytes) -> bytes:
        if not self._aead:
            return plain
        if self.n >= NONCE_MAX:
            raise NoiseError("nonce exhausted")
        out = self._aead.encrypt(_nonce(self.n), plain, ad)
        self.n += 1
        return out

    def decrypt(self, ad: bytes, data: bytes) -> bytes:
        if not self._aead:
            return data
        if self.n >= NONCE_MAX:
            raise NoiseError("nonce exhausted")
        try:
            out = self._aead.decrypt(_nonce(self.n), data, ad)
        except Exception:
            # 순서가 바뀌었거나, 되풀이했거나, 고쳐진 글. 셈은 올리지 않고 연결을 끊게 한다.
            raise NoiseError("decrypt failed")
        self.n += 1
        return out


class SymmetricState:
    def __init__(self):
        self.h = PROTOCOL if len(PROTOCOL) == 32 else hashlib.sha256(PROTOCOL).digest()
        self.ck = self.h
        self.cs = CipherState()

    def mix_hash(self, data: bytes):
        self.h = hashlib.sha256(self.h + data).digest()

    def mix_key(self, ikm: bytes):
        self.ck, temp = _hkdf(self.ck, ikm, 2)
        self.cs = CipherState(temp)

    def encrypt_and_hash(self, plain: bytes) -> bytes:
        c = self.cs.encrypt(self.h, plain)
        self.mix_hash(c)
        return c

    def decrypt_and_hash(self, data: bytes) -> bytes:
        p = self.cs.decrypt(self.h, data)
        self.mix_hash(data)
        return p

    def split(self):
        k1, k2 = _hkdf(self.ck, b"", 2)
        return CipherState(k1), CipherState(k2)


# ---------------------------------------------------------------- IK 악수
class Initiator:
    """폰 쪽(시험용 손님도 이것을 쓴다). rs = Mac 공개 열쇠(QR)."""

    def __init__(self, s: KeyPair, rs: bytes, e: KeyPair | None = None, prologue: bytes = PROLOGUE):
        self.s, self.rs = s, rs
        self.e = e or KeyPair.generate()
        self.ss = SymmetricState()
        self.ss.mix_hash(prologue)
        self.ss.mix_hash(rs)              # 미리 아는 것: <- s

    def write1(self, payload: bytes = b"") -> bytes:
        st = self.ss
        out = self.e.pub
        st.mix_hash(self.e.pub)                       # e
        st.mix_key(self.e.dh(self.rs))                # es
        out += st.encrypt_and_hash(self.s.pub)        # s
        st.mix_key(self.s.dh(self.rs))                # ss
        out += st.encrypt_and_hash(payload)
        if len(out) > MAX_MSG:
            raise NoiseError("message too big")
        return out

    def read2(self, msg: bytes):
        """(payload, send, recv) 를 돌려준다."""
        msg = bytes(msg)
        st = self.ss
        if len(msg) < DHLEN + TAGLEN:
            raise NoiseError("short message")
        re = msg[:DHLEN]
        st.mix_hash(re)                               # e
        st.mix_key(self.e.dh(re))                     # ee
        st.mix_key(self.s.dh(re))                     # se
        payload = st.decrypt_and_hash(msg[DHLEN:])
        c1, c2 = st.split()
        self.handshake_hash = st.h
        return payload, c1, c2


class Responder:
    """Mac 쪽. read1 뒤에 rs(폰 열쇠)를 보고 받을지 정한 다음 write2."""

    def __init__(self, s: KeyPair, e: KeyPair | None = None, prologue: bytes = PROLOGUE):
        self.s = s
        self.e = e
        self.ss = SymmetricState()
        self.ss.mix_hash(prologue)
        self.ss.mix_hash(s.pub)
        self.rs = None
        self.re = None

    def read1(self, msg: bytes) -> bytes:
        msg = bytes(msg)
        st = self.ss
        if len(msg) < DHLEN + DHLEN + TAGLEN + TAGLEN:
            raise NoiseError("short message")
        if len(msg) > MAX_MSG:
            raise NoiseError("message too big")
        self.re = msg[:DHLEN]
        st.mix_hash(self.re)                          # e
        st.mix_key(self.s.dh(self.re))                # es
        self.rs = st.decrypt_and_hash(msg[DHLEN:DHLEN + DHLEN + TAGLEN])   # s
        st.mix_key(self.s.dh(self.rs))                # ss
        return st.decrypt_and_hash(msg[DHLEN + DHLEN + TAGLEN:])

    def write2(self, payload: bytes = b""):
        """(msg, send, recv). Mac 이 보내는 쪽은 c2, 받는 쪽은 c1."""
        st = self.ss
        self.e = self.e or KeyPair.generate()
        out = self.e.pub
        st.mix_hash(self.e.pub)                       # e
        st.mix_key(self.e.dh(self.re))                # ee
        st.mix_key(self.e.dh(self.rs))                # se
        out += st.encrypt_and_hash(payload)
        c1, c2 = st.split()
        self.handshake_hash = st.h
        return out, c2, c1


# ---------------------------------------------------------------- 알림 상자
PUSH_AD = b"plop-push/1"


def seal_note(key: bytes, plain: bytes) -> str:
    """알림 글을 폰이 준 열쇠(32바이트)로 잠근다. 결과는 b64url(nonce12 || 암호문)."""
    nonce = os.urandom(12)
    return b64u(nonce + ChaCha20Poly1305(key).encrypt(nonce, plain, PUSH_AD))


def open_note(key: bytes, sealed: str) -> bytes:
    raw = unb64u(sealed)
    return ChaCha20Poly1305(key).decrypt(raw[:12], raw[12:], PUSH_AD)


# ---------------------------------------------------------------- 방 이름
def room_of(host_token: bytes) -> str:
    """중계 방 이름. 방 열쇠(host_token)를 가진 쪽만 그 방의 Mac 자리에 앉을 수 있다.
    중계는 저장하는 것 없이 해시만 다시 계산해 맞춰 본다."""
    d = hashlib.sha256(b"plop-room/1" + host_token).digest()
    return base64.b32encode(d).decode("ascii").lower()[:26]
