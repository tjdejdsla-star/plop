// plop link — Noise_IK_25519_ChaChaPoly_SHA256 initiator for browsers (docs/PROTOCOL.md).
// The static key may be a non-extractable WebCrypto CryptoKey (kept in IndexedDB) or raw bytes (noble fallback).
import { x25519 } from "@noble/curves/ed25519.js";
import { chacha20poly1305 } from "@noble/ciphers/chacha.js";
import { sha256 } from "@noble/hashes/sha2.js";
import { hmac } from "@noble/hashes/hmac.js";

const enc = new TextEncoder();
export const PROTOCOL = enc.encode("Noise_IK_25519_ChaChaPoly_SHA256");
export const PROLOGUE = enc.encode("plop-link/1");
const DHLEN = 32, TAGLEN = 16, MAX_MSG = 65535;

export function cat(...a) {
  let n = 0; for (const x of a) n += x.length;
  const o = new Uint8Array(n); let i = 0;
  for (const x of a) { o.set(x, i); i += x.length; }
  return o;
}
export function b64u(b) {
  let s = ""; for (const c of b) s += String.fromCharCode(c);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
export function unb64u(s) {
  const t = atob(s.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((s.length + 3) % 4));
  const o = new Uint8Array(t.length); for (let i = 0; i < t.length; i++) o[i] = t.charCodeAt(i);
  return o;
}
function hkdf(ck, ikm) {
  const t = hmac(sha256, ck, ikm);
  const o1 = hmac(sha256, t, Uint8Array.of(1));
  const o2 = hmac(sha256, t, cat(o1, Uint8Array.of(2)));
  return [o1, o2];
}
function nonce(n) {
  const b = new Uint8Array(12);
  const v = new DataView(b.buffer);
  v.setUint32(4, n % 0x100000000, true);
  v.setUint32(8, Math.floor(n / 0x100000000), true);
  return b;
}

export class Cipher {
  constructor(k) { this.k = k; this.n = 0; }
  encrypt(ad, p) {
    if (!this.k) return p;
    const c = chacha20poly1305(this.k, nonce(this.n), ad).encrypt(p);
    this.n++; return c;
  }
  decrypt(ad, c) {
    if (!this.k) return c;
    let p;
    try { p = chacha20poly1305(this.k, nonce(this.n), ad).decrypt(c); }
    catch { throw new Error("decrypt failed"); }
    this.n++; return p;
  }
}

class Sym {
  constructor() { this.h = PROTOCOL; this.ck = PROTOCOL; this.cs = new Cipher(null); }
  mixHash(d) { this.h = sha256(cat(this.h, d)); }
  mixKey(ikm) { const [ck, k] = hkdf(this.ck, ikm); this.ck = ck; this.cs = new Cipher(k); }
  encHash(p) { const c = this.cs.encrypt(this.h, p); this.mixHash(c); return c; }
  decHash(c) { const p = this.cs.decrypt(this.h, c); this.mixHash(c); return p; }
  split() { const [a, b] = hkdf(this.ck, new Uint8Array(0)); return [new Cipher(a), new Cipher(b)]; }
}

// Static key: { pub: Uint8Array(32), dh: async (pub) => Uint8Array(32) }
export function rawStatic(priv) {
  return { pub: x25519.getPublicKey(priv), dh: async (p) => x25519.getSharedSecret(priv, p) };
}
export async function webStatic(cryptoKey, pubRaw) {
  return {
    pub: pubRaw,
    dh: async (p) => {
      const pk = await crypto.subtle.importKey("raw", p, { name: "X25519" }, true, []);
      return new Uint8Array(await crypto.subtle.deriveBits({ name: "X25519", public: pk }, cryptoKey, 256));
    },
  };
}

export class Initiator {
  constructor(s, rs, ePriv) {
    this.s = s; this.rs = rs;
    this.ePriv = ePriv || x25519.utils.randomSecretKey();
    this.ePub = x25519.getPublicKey(this.ePriv);
    this.st = new Sym();
    this.st.mixHash(PROLOGUE);
    this.st.mixHash(rs);
  }
  async write1(payload) {
    const st = this.st;
    st.mixHash(this.ePub);
    st.mixKey(x25519.getSharedSecret(this.ePriv, this.rs));
    const sc = st.encHash(this.s.pub);
    st.mixKey(await this.s.dh(this.rs));
    const out = cat(this.ePub, sc, st.encHash(payload));
    if (out.length > MAX_MSG) throw new Error("message too big");
    return out;
  }
  async read2(msg) {
    const st = this.st;
    if (msg.length < DHLEN + TAGLEN) throw new Error("short message");
    const re = msg.slice(0, DHLEN);
    st.mixHash(re);
    st.mixKey(x25519.getSharedSecret(this.ePriv, re));
    st.mixKey(await this.s.dh(re));
    const payload = st.decHash(msg.slice(DHLEN));
    const [tx, rx] = st.split();
    this.hash = st.h;
    return { payload, tx, rx };
  }
}

export function roomOf(token) {
  const d = sha256(cat(enc.encode("plop-room/1"), token));
  const A = "abcdefghijklmnopqrstuvwxyz234567";
  let bits = 0, val = 0, out = "";
  for (const b of d) { val = (val << 8) | b; bits += 8; while (bits >= 5) { out += A[(val >>> (bits - 5)) & 31]; bits -= 5; } }
  return out.slice(0, 26);
}
export function deviceId(pub) { return b64u(sha256(cat(enc.encode("plop-device/1"), pub))).slice(0, 12); }
export { x25519 };
