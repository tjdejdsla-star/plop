// plop web: every request from the plop page goes to the Mac through the tunnel held by the shell page.
const SHELL = new Set(["/", "/index.html", "/app.js", "/sw.js", "/manifest.webmanifest", "/favicon.svg", "/icon-192.png", "/icon-512.png", "/icon-maskable-512.png", "/apple-touch-icon.png"]);
const PASS = ["content-type", "accept", "last-event-id", "x-plop-key", "x-hub-key", "accept-language", "range", "if-none-match"];
const NOBODY = new Set([101, 204, 205, 304]);

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

function isShell(c) {
  try { return c.frameType === "top-level" && SHELL.has(new URL(c.url).pathname); } catch { return false; }
}

self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (url.origin !== self.location.origin) return;
  e.respondWith(route(e, url));
});

async function route(e, url) {
  const req = e.request;
  let path = url.pathname;
  if (path === "/_" || path.startsWith("/_/")) {
    path = path.slice(2) || "/";
  } else if (req.mode === "navigate") {
    if (SHELL.has(path)) return fetch(req);
  } else {
    const c = e.clientId ? await self.clients.get(e.clientId) : null;
    if (!c || isShell(c)) return fetch(req);
  }
  return tunnel(req, path + url.search);
}

async function shellClient() {
  const all = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
  const s = all.filter(isShell);
  return s.find((c) => c.focused) || s.find((c) => c.visibilityState === "visible") || s[0] || null;
}

function plain(status, text) {
  return new Response(text, { status, headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "no-store" } });
}

async function tunnel(req, path) {
  const shell = await shellClient();
  if (!shell) return req.mode === "navigate" ? Response.redirect("/", 302) : plain(503, "mac-offline");
  const h = {};
  for (const [k, v] of req.headers) if (PASS.includes(k.toLowerCase())) h[k.toLowerCase()] = v;
  const body = req.method === "GET" || req.method === "HEAD" ? null : await req.arrayBuffer();
  const ch = new MessageChannel();
  shell.postMessage({ type: "req", m: req.method, p: path, h, body }, body ? [ch.port2, body] : [ch.port2]);
  return new Promise((resolve) => {
    let ctrl = null, headed = false, closed = false;
    const cancel = () => { if (!closed) { closed = true; ch.port1.postMessage({ t: "cancel" }); } };
    const stream = new ReadableStream({ start(c) { ctrl = c; }, cancel });
    if (req.signal) req.signal.addEventListener("abort", cancel);
    ch.port1.onmessage = (ev) => {
      const d = ev.data || {};
      if (d.t === "head") {
        headed = true;
        let s = d.s | 0;
        if (s < 200 || s > 599) s = 502;
        const hh = new Headers(d.h || {});
        if (s >= 300 && s < 400 && hh.get("location") && [301, 302, 303, 307, 308].includes(s)) {
          closed = true;
          return resolve(Response.redirect(new URL(hh.get("location"), self.location.origin).href, s));
        }
        // The page runs in a frame of this same origin.
        const csp = hh.get("content-security-policy");
        if (csp) hh.set("content-security-policy", csp.replace(/frame-ancestors[^;]*/i, "frame-ancestors 'self'"));
        resolve(new Response(NOBODY.has(s) || req.method === "HEAD" ? null : stream, { status: s, headers: hh }));
      } else if (d.t === "data") {
        if (ctrl && !closed) try { ctrl.enqueue(new Uint8Array(d.b)); } catch {}
      } else if (d.t === "end") {
        closed = true;
        try { ctrl && ctrl.close(); } catch {}
        if (!headed) resolve(plain(502, "no response"));
      } else if (d.t === "err") {
        closed = true;
        if (!headed) resolve(plain(503, d.msg || "mac-offline"));
        else try { ctrl.error(new Error(d.msg || "closed")); } catch {}
      }
    };
  });
}
