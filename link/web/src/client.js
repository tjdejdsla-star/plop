// plop link web client: keys in IndexedDB, Noise IK over the relay WebSocket, HTTP inside the tunnel.
import { Initiator, rawStatic, webStatic, b64u, unb64u, cat, x25519 } from "./noise.js";

const K_JSON = 1, K_DATA = 2, CHUNK = 60000;
const te = new TextEncoder(), td = new TextDecoder();

// ---------------------------------------------------------------- IndexedDB
function idb() {
  return new Promise((ok, no) => {
    const r = indexedDB.open("plop-link", 1);
    r.onupgradeneeded = () => r.result.createObjectStore("kv");
    r.onsuccess = () => ok(r.result);
    r.onerror = () => no(r.error);
  });
}
export async function kvGet(k) {
  const db = await idb();
  return new Promise((ok, no) => {
    const r = db.transaction("kv").objectStore("kv").get(k);
    r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error);
  });
}
export async function kvSet(k, v) {
  const db = await idb();
  return new Promise((ok, no) => {
    const t = db.transaction("kv", "readwrite");
    if (v === undefined) t.objectStore("kv").delete(k); else t.objectStore("kv").put(v, k);
    t.oncomplete = () => ok(); t.onerror = () => no(t.error);
  });
}

// This browser's own key. Prefer a non-extractable WebCrypto X25519 key; older browsers fall back to noble.
export async function myKey() {
  let me = await kvGet("me");
  if (!me) {
    try {
      const kp = await crypto.subtle.generateKey({ name: "X25519" }, false, ["deriveBits"]);
      const pub = new Uint8Array(await crypto.subtle.exportKey("raw", kp.publicKey));
      me = { kind: "webcrypto", priv: kp.privateKey, pub };
    } catch {
      me = { kind: "raw", priv: x25519.utils.randomSecretKey() };
    }
    await kvSet("me", me);
  }
  return me.kind === "webcrypto" ? webStatic(me.priv, me.pub) : rawStatic(me.priv);
}

// ---------------------------------------------------------------- pairing text
// Accepts "plop://pair#v=1&k=..", "https://<web>/#v=1&k=.." or just "v=1&k=..".
export function parsePair(text) {
  let s = String(text || "").trim();
  const i = s.indexOf("#");
  if (i >= 0) s = s.slice(i + 1);
  const kv = {};
  for (const p of s.split("&")) { const j = p.indexOf("="); if (j > 0) kv[p.slice(0, j)] = p.slice(j + 1); }
  if (kv.v !== "1" || !kv.k || !kv.r || !kv.u) return null;
  let k;
  try { k = unb64u(kv.k); } catch { return null; }
  if (k.length !== 32 || !/^[a-z2-7]{26}$/.test(kv.r)) return null;
  return { k: kv.k, r: kv.r, t: kv.t || null, u: decodeURIComponent(kv.u).replace(/\/+$/, ""), n: decodeURIComponent(kv.n || "") };
}

export class Refused extends Error { constructor(why) { super(why); this.why = why; } }

// ---------------------------------------------------------------- tunnel
export class Link {
  constructor(mac, me, info) {
    this.mac = mac; this.me = me; this.info = info;
    this.ws = null; this.tx = null; this.rx = null; this.hello = null;
    this.nextId = 1; this.waiting = new Map(); this.onclose = null; this.timer = null;
  }
  url() {
    const u = (this.mac.relay || this.mac.u).replace(/^http/, "ws");
    return u + "/v1/client/" + this.mac.r;
  }
  connect(pair, timeoutMs = 10000) {
    return new Promise((resolve, reject) => {
      let done = false, ini;
      const fail = (e) => { if (done) return; done = true; clearTimeout(to); try { ws.close(); } catch {} reject(e); };
      const ws = new WebSocket(this.url());
      ws.binaryType = "arraybuffer";
      const to = setTimeout(() => fail(new Error("timeout")), timeoutMs);
      ws.onopen = async () => {
        try {
          ini = new Initiator(this.me, unb64u(this.mac.k));
          const p = Object.assign({ v: 1 }, this.info);
          if (pair) p.pair = pair;
          ws.send(await ini.write1(te.encode(JSON.stringify(p))));
        } catch (e) { fail(e); }
      };
      ws.onmessage = async (ev) => {
        if (typeof ev.data === "string") return;
        if (!done) {
          try {
            const r = await ini.read2(new Uint8Array(ev.data));
            const hello = JSON.parse(td.decode(r.payload));
            if (!hello.ok) return fail(new Refused(hello.why || "refused"));
            this.tx = r.tx; this.rx = r.rx; this.hello = hello; this.ws = ws;
            done = true; clearTimeout(to);
            this.timer = setInterval(() => this.sendJson({ t: "ping" }), 25000);
            resolve(hello);
          } catch (e) { fail(e); }
          return;
        }
        this._recv(new Uint8Array(ev.data));
      };
      ws.onclose = (ev) => {
        if (!done) return fail(new Error(ev.code === 4004 ? "mac-offline" : "closed " + ev.code));
        this._closed(ev.code === 4004 ? "mac-offline" : "closed");
      };
      ws.onerror = () => {};
    });
  }
  get open() { return !!this.ws && this.ws.readyState === 1; }
  close() { try { this.ws && this.ws.close(); } catch {} }
  _closed(why) {
    clearInterval(this.timer);
    const w = this.ws; this.ws = null;
    if (!w) return;
    for (const h of this.waiting.values()) h({ t: "err", msg: why });
    this.waiting.clear();
    this.onclose && this.onclose(why);
  }
  _send(plain) { this.ws.send(this.tx.encrypt(new Uint8Array(0), plain)); }
  sendJson(o) { if (this.open) this._send(cat(Uint8Array.of(K_JSON), te.encode(JSON.stringify(o)))); }
  _recv(m) {
    let p;
    try { p = this.rx.decrypt(new Uint8Array(0), m); } catch { this.close(); this._closed("decrypt"); return; }
    if (p[0] === K_DATA) {
      const id = new DataView(p.buffer, p.byteOffset + 1, 4).getUint32(0);
      const h = this.waiting.get(id);
      if (h) h({ t: "data", b: p.slice(5) });
      return;
    }
    let d; try { d = JSON.parse(td.decode(p.subarray(1))); } catch { return; }
    if (d.t === "bye") { this.close(); this._closed("forgotten"); return; }
    const h = this.waiting.get(d.id);
    if (h) {
      h(d);
      if (d.t === "end" || d.t === "err") this.waiting.delete(d.id);
    }
  }
  // Starts a request; handler gets {t:"head",s,h} {t:"data",b} {t:"end"} {t:"err",msg}. Returns id.
  start(method, path, headers, body, handler) {
    const id = this.nextId++;
    const b = body ? new Uint8Array(body) : new Uint8Array(0);
    this.waiting.set(id, handler);
    this.sendJson({ t: "req", id, m: method, p: path, h: headers || {}, len: b.length });
    for (let i = 0; i < b.length; i += CHUNK) {
      const head = new Uint8Array(5); head[0] = K_DATA; new DataView(head.buffer).setUint32(1, id);
      this._send(cat(head, b.subarray(i, i + CHUNK)));
    }
    return id;
  }
  cancel(id) { if (this.waiting.delete(id)) this.sendJson({ t: "cancel", id }); }
  // Small helper for whole responses.
  request(method, path, headers, body) {
    return new Promise((ok, no) => {
      let head = null; const parts = [];
      this.start(method, path, headers, body, (d) => {
        if (d.t === "head") head = d;
        else if (d.t === "data") parts.push(d.b);
        else if (d.t === "end") ok({ status: head && head.s, headers: (head && head.h) || {}, body: cat(...parts) });
        else if (d.t === "err") no(new Error(d.msg || "error"));
      });
    });
  }
}
export { b64u };
