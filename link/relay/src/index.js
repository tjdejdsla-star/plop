// plop 중계(relay) — 폰과 Mac 이 둘 다 바깥으로 붙어 만나는 자리.
//
// 중계는 잠긴 상자만 옮긴다. 폰과 Mac 은 Noise IK 로 둘만 아는 열쇠를 만들고(docs/PROTOCOL.md),
// 중계는 열쇠도 내용도 모른다. 저장하는 것은 알림을 보낼 기기 번호(폰이 스스로 등록)뿐이다.
//
//   GET  /v1/host/<방>     WebSocket. Authorization: Bearer <방 열쇠>. sha256 로 방 이름을 다시 계산해 맞을 때만 Mac 자리.
//   GET  /v1/client/<방>   WebSocket. 폰·웹·Windows. 누구나 붙을 수 있지만 Mac 열쇠 없이는 악수가 안 된다.
//   POST /v1/push/register {token, env}            -> {push_id, secret}
//   POST /v1/push/update   {push_id, secret, token, env}
//   POST /v1/push/forget   {push_id, secret}
//   POST /v1/push/send     {push_id, c, kind, level, collapse, thread, badge}   (c = 폰 열쇠로 잠근 알림 글)
//   GET  /v1/health
//
// 누구나 자기 Cloudflare 계정에 그대로 올려 쓸 수 있다(README). 알림은 App Store 앱의 Apple 열쇠가 있어야 해서
// 열쇠가 없는 중계는 /v1/push/* 에 501 을 준다. 그때 Mac 은 알림만 기본 중계로 보내면 된다(link.push_url).

const VERSION = "1.0.0";
const ROOM_RE = /^[a-z2-7]{26}$/;
const MAX_FRAME = 70000;          // Noise 한 통 65535 + 머리 5
const MAX_CLIENTS = 16;
const PUSH_PER_HOUR = 120;

const T_OPEN = 1, T_DATA = 2, T_CLOSE = 3;

function json(obj, status = 200) {
  return new Response(JSON.stringify(obj), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" },
  });
}

function b64u(bytes) {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function unb64u(s) {
  const t = atob(s.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((s.length + 3) % 4));
  const out = new Uint8Array(t.length);
  for (let i = 0; i < t.length; i++) out[i] = t.charCodeAt(i);
  return out;
}

const B32 = "abcdefghijklmnopqrstuvwxyz234567";
function base32(bytes) {
  let bits = 0, val = 0, out = "";
  for (const b of bytes) {
    val = (val << 8) | b; bits += 8;
    while (bits >= 5) { out += B32[(val >>> (bits - 5)) & 31]; bits -= 5; }
  }
  if (bits > 0) out += B32[(val << (5 - bits)) & 31];
  return out;
}

async function roomOf(token) {
  const pre = new TextEncoder().encode("plop-room/1");
  const buf = new Uint8Array(pre.length + token.length);
  buf.set(pre); buf.set(token, pre.length);
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", buf));
  return base32(d).slice(0, 26);
}

async function sha256hex(text) {
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)));
  return [...d].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function frame(type, cid, payload) {
  const p = payload ? new Uint8Array(payload) : new Uint8Array(0);
  const out = new Uint8Array(5 + p.length);
  out[0] = type;
  new DataView(out.buffer).setUint32(1, cid >>> 0);
  out.set(p, 5);
  return out;
}

async function readJson(req, limit = 8192) {
  const text = await req.text();
  if (text.length > limit) throw new Error("too big");
  const d = JSON.parse(text || "{}");
  if (!d || typeof d !== "object" || Array.isArray(d)) throw new Error("not object");
  return d;
}

const HOME = `plop relay ${VERSION}

This relay connects a phone to a Mac running plop. Both ends encrypt everything
with keys only they hold (Noise IK), so this server cannot read what passes through.
Source code: see the plop repository, relay/ folder. Anyone can run their own copy.
`;

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    const path = url.pathname;

    if (path === "/" && req.method === "GET") {
      return new Response(HOME, { headers: { "content-type": "text/plain; charset=utf-8" } });
    }
    if (path === "/v1/health") {
      return json({ ok: true, v: VERSION, push: Boolean(env.APNS_KEY) });
    }

    const m = path.match(/^\/v1\/(host|client)\/([^/]+)$/);
    if (m) {
      const [, role, room] = m;
      if (!ROOM_RE.test(room)) return json({ ok: false, error: "bad-room" }, 400);
      if ((req.headers.get("Upgrade") || "").toLowerCase() !== "websocket") {
        return json({ ok: false, error: "websocket-only" }, 426);
      }
      if (role === "host") {
        const auth = req.headers.get("Authorization") || "";
        const tok = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
        let ok = false;
        try { ok = tok.length >= 40 && tok.length <= 64 && (await roomOf(unb64u(tok))) === room; } catch { ok = false; }
        if (!ok) return json({ ok: false, error: "not-this-room" }, 401);
      }
      // 역할은 여기서 확인한 뒤에만 붙인다(바깥에서 보낸 같은 머리글은 지운다).
      const h = new Headers(req.headers);
      h.delete("x-plop-role");
      h.delete("Authorization");
      h.set("x-plop-role", role);
      const stub = env.ROOMS.get(env.ROOMS.idFromName(room));
      return stub.fetch(new Request(req.url, { headers: h }));
    }

    // share-1211(238): 결과를 기한 있는 보기 전용 링크로. 글은 Mac 이 잠가 오고 열쇠는 링크의 # 뒤에만 있다.
    if (path === "/s" || path.startsWith("/s/")) {
      if (!/^\/s\/[A-Za-z0-9_-]{22}$/.test(path)) return new Response("not found", { status: 404 });
      return new Response(SHARE_PAGE, { headers: {
        "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "referrer-policy": "no-referrer",
        "x-robots-tag": "noindex", "content-security-policy":
          "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'" } });
    }
    if (path === "/v1/share.js") {
      return new Response(SHARE_JS, { headers: { "content-type": "text/javascript; charset=utf-8", "cache-control": "public, max-age=300" } });
    }
    const sm = path.match(/^\/v1\/share\/([A-Za-z0-9_-]{22})$/);
    if (sm && req.method === "GET") {
      const r = await env.SHARE.get(env.SHARE.idFromName(sm[1])).fetch("https://share/get", { method: "POST", body: "{}" });
      return new Response(r.body, r);
    }
    if (path === "/v1/share/put" || path === "/v1/share/stop") {
      if (req.method !== "POST") return json({ ok: false, error: "post-only" }, 405);
      let body;
      try { body = await readJson(req, 1500000); } catch { return json({ ok: false, error: "bad-json" }, 400); }
      const auth = req.headers.get("Authorization") || "";
      const tok = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
      let ok = false;
      try { ok = ROOM_RE.test(body.room || "") && tok.length >= 40 && tok.length <= 64 && (await roomOf(unb64u(tok))) === body.room; } catch { ok = false; }
      if (!ok) return json({ ok: false, error: "not-this-room" }, 401);
      if (path === "/v1/share/put") {
        if (typeof body.c !== "string" || body.c.length > 1400000 || !/^[A-Za-z0-9_-]+$/.test(body.c)) return json({ ok: false, error: "bad-content" }, 400);
        const days = Math.max(1, Math.min(30, Number(body.days) || 7));
        const id = b64u(crypto.getRandomValues(new Uint8Array(16)));
        const until = Date.now() + days * 86400000;
        const r = await env.SHARE.get(env.SHARE.idFromName(id)).fetch("https://share/put", { method: "POST", body: JSON.stringify({ c: body.c, room: body.room, until }) });
        if (!r.ok) return new Response(r.body, r);
        return json({ ok: true, id, until });
      }
      if (typeof body.id !== "string" || !/^[A-Za-z0-9_-]{22}$/.test(body.id)) return json({ ok: false, error: "bad-id" }, 400);
      const r = await env.SHARE.get(env.SHARE.idFromName(body.id)).fetch("https://share/stop", { method: "POST", body: JSON.stringify({ room: body.room }) });
      return new Response(r.body, r);
    }
    if (path.startsWith("/v1/push/")) {
      if (req.method !== "POST") return json({ ok: false, error: "post-only" }, 405);
      if (!env.APNS_KEY || !env.APNS_KEY_ID || !env.APNS_TEAM_ID || !env.APNS_TOPIC) {
        return json({ ok: false, error: "push-not-configured" }, 501);
      }
      let body;
      try { body = await readJson(req); } catch { return json({ ok: false, error: "bad-json" }, 400); }
      const op = path.slice("/v1/push/".length);
      if (op === "register") {
        if (!validToken(body.token) || !validEnv(body.env)) return json({ ok: false, error: "bad-token" }, 400);
        const id = b64u(crypto.getRandomValues(new Uint8Array(16)));
        const secret = b64u(crypto.getRandomValues(new Uint8Array(16)));
        const stub = env.PUSH.get(env.PUSH.idFromName(id));
        await stub.fetch("https://push/set", { method: "POST", body: JSON.stringify({ token: body.token, env: body.env, sh: await sha256hex(secret), fresh: true }) });
        return json({ ok: true, push_id: id, secret });
      }
      if (typeof body.push_id !== "string" || !/^[A-Za-z0-9_-]{22}$/.test(body.push_id)) {
        return json({ ok: false, error: "bad-push-id" }, 400);
      }
      const stub = env.PUSH.get(env.PUSH.idFromName(body.push_id));
      if (op === "update" || op === "forget") {
        if (typeof body.secret !== "string") return json({ ok: false, error: "bad-secret" }, 400);
        if (op === "update" && (!validToken(body.token) || !validEnv(body.env))) return json({ ok: false, error: "bad-token" }, 400);
        const r = await stub.fetch("https://push/" + op, { method: "POST", body: JSON.stringify({ sh: await sha256hex(body.secret), token: body.token, env: body.env }) });
        return new Response(r.body, r);
      }
      if (op === "send") {
        if (typeof body.c !== "string" || body.c.length > 3000 || !/^[A-Za-z0-9_-]+$/.test(body.c)) {
          return json({ ok: false, error: "bad-content" }, 400);
        }
        const r = await stub.fetch("https://push/send", { method: "POST", body: JSON.stringify(body) });
        return new Response(r.body, r);
      }
      return json({ ok: false, error: "unknown" }, 404);
    }
    return json({ ok: false, error: "not-found" }, 404);
  },
};

function validToken(t) {
  return typeof t === "string" && /^[0-9a-fA-F]{32,200}$/.test(t);
}
function validEnv(e) {
  return e === "production" || e === "sandbox";
}

// ---------------------------------------------------------------- 방 하나 = Mac 하나
export class RelayRoom {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
    // 늘 켜 둔 연결을 깨우지 않고 살아 있음만 확인(잠든 동안 비용이 들지 않음)
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  host() {
    return this.ctx.getWebSockets("host")[0] || null;
  }

  client(cid) {
    return this.ctx.getWebSockets("c" + cid)[0] || null;
  }

  async fetch(req) {
    const role = req.headers.get("x-plop-role");
    const pair = new WebSocketPair();
    const [outside, inside] = Object.values(pair);
    if (role === "host") {
      for (const old of this.ctx.getWebSockets("host")) safeClose(old, 4001, "replaced");
      for (const c of this.ctx.getWebSockets("client")) safeClose(c, 4002, "mac-reconnected");
      this.ctx.acceptWebSocket(inside, ["host"]);
      inside.serializeAttachment({ role: "host" });
    } else if (role === "client") {
      const host = this.host();
      if (!host) {
        this.ctx.acceptWebSocket(inside, ["dead"]);
        inside.close(4004, "mac-offline");
      } else if (this.ctx.getWebSockets("client").length >= MAX_CLIENTS) {
        this.ctx.acceptWebSocket(inside, ["dead"]);
        inside.close(4029, "too-many");
      } else {
        let cid;
        do { cid = crypto.getRandomValues(new Uint32Array(1))[0]; } while (cid === 0 || this.client(cid));
        this.ctx.acceptWebSocket(inside, ["client", "c" + cid]);
        inside.serializeAttachment({ role: "client", cid });
        host.send(frame(T_OPEN, cid));
      }
    } else {
      return new Response("forbidden", { status: 403 });
    }
    return new Response(null, { status: 101, webSocket: outside });
  }

  async webSocketMessage(ws, msg) {
    if (typeof msg === "string") return;           // ping 은 자동 응답, 그 밖의 글은 버림
    if (msg.byteLength > MAX_FRAME) { safeClose(ws, 1009, "too-big"); return; }
    const a = ws.deserializeAttachment() || {};
    if (a.role === "host") {
      if (msg.byteLength < 5) return;
      const v = new DataView(msg);
      const type = v.getUint8(0), cid = v.getUint32(1);
      const c = this.client(cid);
      if (!c) { if (type !== T_CLOSE) ws.send(frame(T_CLOSE, cid)); return; }
      if (type === T_DATA) c.send(msg.slice(5));
      else if (type === T_CLOSE) safeClose(c, 4000, "closed-by-mac");
    } else if (a.role === "client") {
      const h = this.host();
      if (!h) { safeClose(ws, 4004, "mac-offline"); return; }
      h.send(frame(T_DATA, a.cid, msg));
    }
  }

  async webSocketClose(ws, code, reason) {
    this.gone(ws);
    safeClose(ws, 1000, "bye");
  }

  async webSocketError(ws) {
    this.gone(ws);
  }

  gone(ws) {
    const a = ws.deserializeAttachment() || {};
    if (a.role === "host") {
      if (this.host() && this.host() !== ws) return;     // 이미 새 Mac 연결로 바뀜
      for (const c of this.ctx.getWebSockets("client")) safeClose(c, 4004, "mac-offline");
    } else if (a.role === "client") {
      const h = this.host();
      if (h) { try { h.send(frame(T_CLOSE, a.cid)); } catch {} }
    }
  }
}

function safeClose(ws, code, reason) {
  try { ws.close(code, reason); } catch {}
}

// ---------------------------------------------------------------- 알림 상자 = 폰 하나
let JWT = null, JWT_AT = 0;

async function apnsJwt(env) {
  const now = Math.floor(Date.now() / 1000);
  if (JWT && now - JWT_AT < 40 * 60) return JWT;
  const pem = env.APNS_KEY.replace(/-----[^-]+-----/g, "").replace(/\s+/g, "");
  const der = unb64u(pem.replace(/\+/g, "-").replace(/\//g, "_"));
  const key = await crypto.subtle.importKey("pkcs8", der, { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
  const enc = (o) => b64u(new TextEncoder().encode(JSON.stringify(o)));
  const head = enc({ alg: "ES256", kid: env.APNS_KEY_ID });
  const claims = enc({ iss: env.APNS_TEAM_ID, iat: now });
  const sig = new Uint8Array(await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, key, new TextEncoder().encode(head + "." + claims)));
  JWT = head + "." + claims + "." + b64u(sig);
  JWT_AT = now;
  return JWT;
}

export class PushBox {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
  }

  async fetch(req) {
    const op = new URL(req.url).pathname.slice(1);
    const d = await req.json();
    const cur = await this.ctx.storage.get("p");
    if (op === "set") {
      if (cur && d.fresh) return json({ ok: false, error: "exists" }, 409);
      await this.ctx.storage.put("p", { token: d.token, env: d.env, sh: d.sh, at: Date.now(), win: 0, n: 0 });
      return json({ ok: true });
    }
    if (!cur) return json({ ok: false, error: "gone", gone: true }, 404);
    if (op === "update" || op === "forget") {
      if (d.sh !== cur.sh) return json({ ok: false, error: "bad-secret" }, 403);
      if (op === "forget") { await this.ctx.storage.deleteAll(); return json({ ok: true }); }
      cur.token = d.token; cur.env = d.env;
      await this.ctx.storage.put("p", cur);
      return json({ ok: true });
    }
    if (op === "send") {
      const hour = Math.floor(Date.now() / 3600000);
      if (cur.win !== hour) { cur.win = hour; cur.n = 0; }
      if (cur.n >= PUSH_PER_HOUR) return json({ ok: false, error: "rate-limited" }, 429);
      cur.n += 1;
      await this.ctx.storage.put("p", cur);
      return this.send(cur, d);
    }
    return json({ ok: false, error: "unknown" }, 404);
  }

  async send(cur, d) {
    const env = this.env;
    const silent = d.kind === "silent";
    const aps = silent ? { "content-available": 1 } : {
      alert: { "title-loc-key": "PLOP_PUSH_TITLE", "loc-key": "PLOP_PUSH_BODY" },
      "mutable-content": 1,
      sound: "default",
    };
    if (!silent) {
      if (["passive", "active", "time-sensitive"].includes(d.level)) aps["interruption-level"] = d.level;
      if (typeof d.thread === "string" && d.thread.length <= 64) aps["thread-id"] = d.thread;
      if (Number.isInteger(d.badge) && d.badge >= 0 && d.badge < 10000) aps.badge = d.badge;
    }
    const payload = JSON.stringify({ aps, e: d.c });
    const origin = cur.env === "sandbox"
      ? (env.APNS_SANDBOX_ORIGIN || "https://api.sandbox.push.apple.com")
      : (env.APNS_ORIGIN || "https://api.push.apple.com");
    const headers = {
      authorization: "bearer " + (await apnsJwt(env)),
      "apns-topic": env.APNS_TOPIC,
      "apns-push-type": silent ? "background" : "alert",
      "apns-priority": silent ? "5" : (d.level === "passive" ? "5" : "10"),
    };
    if (typeof d.collapse === "string" && d.collapse.length <= 64) headers["apns-collapse-id"] = d.collapse;
    let r;
    try {
      r = await fetch(origin + "/3/device/" + cur.token, { method: "POST", headers, body: payload });
    } catch (e) {
      return json({ ok: false, error: "apns-unreachable" }, 502);
    }
    if (r.status === 200) return json({ ok: true });
    let why = "";
    try { why = (await r.json()).reason || ""; } catch {}
    if (r.status === 410 || why === "BadDeviceToken" || why === "Unregistered" || why === "DeviceTokenNotForTopic") {
      await this.ctx.storage.deleteAll();
      return json({ ok: false, error: "gone", gone: true, why }, 410);
    }
    return json({ ok: false, error: "apns", status: r.status, why }, 502);
  }
}


// ---------------------------------------------------------------- share-1211 링크로 보내기 하나 = 상자 하나
export class ShareBox {
  constructor(ctx, env) { this.ctx = ctx; this.env = env; }
  async fetch(req) {
    const op = new URL(req.url).pathname.slice(1);
    const d = await req.json();
    const cur = await this.ctx.storage.get("s");
    if (op === "put") {
      if (cur) return json({ ok: false, error: "exists" }, 409);
      await this.ctx.storage.put("s", { c: d.c, room: d.room, until: d.until });
      await this.ctx.storage.setAlarm(d.until);
      return json({ ok: true });
    }
    if (!cur || cur.until <= Date.now()) {
      if (cur) await this.ctx.storage.deleteAll();
      return json({ ok: false, error: "gone" }, 404);
    }
    if (op === "get") return json({ ok: true, c: cur.c, until: cur.until });
    if (op === "stop") {
      if (d.room !== cur.room) return json({ ok: false, error: "not-this-room" }, 403);
      await this.ctx.storage.deleteAll();
      return json({ ok: true });
    }
    return json({ ok: false, error: "unknown" }, 404);
  }
  async alarm() { await this.ctx.storage.deleteAll(); }
}

const SHARE_PAGE = `<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex"><title>plop</title>
<style>
:root{color-scheme:light dark;--fg:#111;--sub:#6b6b6b;--line:#e6e6e6;--bg:#fff}
@media (prefers-color-scheme:dark){:root{--fg:#f2f2f2;--sub:#9a9a9a;--line:#2a2a2a;--bg:#0c0c0c}}
body{margin:0;background:var(--bg);color:var(--fg);font:16px/1.65 -apple-system,BlinkMacSystemFont,"Apple SD Gothic Neo","Pretendard",system-ui,sans-serif;letter-spacing:-.01em}
main{max-width:680px;margin:0 auto;padding:48px 22px 72px}
h1{font-size:28px;line-height:1.3;margin:0 0 6px;letter-spacing:-.02em}
.meta{color:var(--sub);font-size:13px;margin-bottom:28px}
h2{font-size:18px;margin:28px 0 8px}
p{margin:0 0 14px;white-space:pre-wrap;word-break:keep-all;overflow-wrap:anywhere}
li{margin:0 0 6px}
pre{background:color-mix(in srgb,var(--fg) 5%,transparent);padding:14px;border-radius:10px;overflow:auto;font:13px/1.55 ui-monospace,Menlo,monospace}
footer{margin-top:48px;padding-top:16px;border-top:1px solid var(--line);color:var(--sub);font-size:12px}
.msg{color:var(--sub);margin-top:30vh;text-align:center}
</style></head><body><main id="m"><p class="msg" id="msg">여는 중…</p></main><script src="/v1/share.js"></script></body></html>`;

const SHARE_JS = `(function(){
var m=document.getElementById("m"),msg=document.getElementById("msg");
function say(t){msg.textContent=t}
function unb(s){s=s.replace(/-/g,"+").replace(/_/g,"/");while(s.length%4)s+="=";var b=atob(s),o=new Uint8Array(b.length);for(var i=0;i<b.length;i++)o[i]=b.charCodeAt(i);return o}
function el(t,txt,cls){var e=document.createElement(t);if(txt!=null)e.textContent=txt;if(cls)e.className=cls;return e}
var id=location.pathname.split("/").pop(),key=location.hash.slice(1);
if(!key){say("링크가 잘렸어요. 받은 주소를 # 뒤까지 모두 열어 주세요.");return}
fetch("/v1/share/"+id,{cache:"no-store"}).then(function(r){return r.json()}).then(function(d){
 if(!d.ok){say("기한이 지났거나 보낸 사람이 거둔 링크예요.");return}
 var raw=unb(d.c);
 return crypto.subtle.importKey("raw",unb(key),"AES-GCM",false,["decrypt"]).then(function(k){
  return crypto.subtle.decrypt({name:"AES-GCM",iv:raw.slice(0,12),additionalData:new TextEncoder().encode("plop-share/1")},k,raw.slice(12))
 }).then(function(buf){
  var x=JSON.parse(new TextDecoder().decode(buf));m.textContent="";
  document.title=x.title||"plop";m.appendChild(el("h1",x.title||""));
  var until=new Date(d.until);m.appendChild(el("div",(x.meta?x.meta+" · ":"")+(until.getMonth()+1)+"월 "+until.getDate()+"일까지 볼 수 있어요","meta"));
  var ul=null;(x.blocks||[]).forEach(function(b){
   if(b.t==="li"){if(!ul){ul=el("ul");m.appendChild(ul)}ul.appendChild(el("li",b.s));return}ul=null;
   if(b.t==="h")m.appendChild(el("h2",b.s));else if(b.t==="code"){var p=el("pre");p.appendChild(el("code",b.s));m.appendChild(p)}else m.appendChild(el("p",b.s))});
  m.appendChild(el("footer","plop 에서 보낸 보기 전용 링크예요. 글은 보낸 Mac 에서 잠겨 왔고, 이 주소의 # 뒤 열쇠로만 열려요."));
 })
}).catch(function(){say("열지 못했어요. 주소가 바르게 복사됐는지 봐 주세요.")})
})();`;
