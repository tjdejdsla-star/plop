"""가짜 plop: 웹 화면(/)·상태·흐르는 소식·그림·올리기·옮기기."""
import json, sys, time, hashlib
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler

PAGE = r"""<!doctype html><html><head><meta charset="utf-8"><title>(2) plop</title>
<script>window.PLOP_API="";</script><script src="/i18n.js"></script></head><body>
<h1 id="h">fake plop</h1><div id="st">-</div><div id="ev"></div><img id="im" src="/img.png" width="8" height="8">
<div id="up">-</div><div id="rd">-</div><div id="nf">-</div>
<script>
window.T = [];
fetch(PLOP_API+'/state').then(r=>r.json()).then(d=>{document.getElementById('st').textContent=d.path+' '+d.headers['X-Forwarded-For']; T.push('state')});
const es = new EventSource(PLOP_API+'/events'); let n=0;
es.onmessage = e => { n++; document.getElementById('ev').textContent = 'ev'+n+':'+e.data; if(n>=3){ es.close(); T.push('events')} };
document.getElementById('im').onload = () => T.push('img');
const big = new Uint8Array(200000); for (let i=0;i<big.length;i++) big[i]=i%253;
fetch('/up', {method:'POST', body: big, headers:{'content-type':'application/octet-stream'}}).then(r=>r.json()).then(d=>{document.getElementById('up').textContent=d.len+' '+d.sha; T.push('up')});
fetch('/go').then(r=>r.json()).then(d=>{document.getElementById('rd').textContent=d.path; T.push('redirect')});
fetch('/missing').then(r=>{document.getElementById('nf').textContent=r.status; T.push('404')});
</script></body></html>"""
PNG = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010806000000" "1f15c4890000000d49444154789c6360f8cfc0f01f0005000201" "5d5a1e8d0000000049454e44ae426082")


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def _send(self, code, ctype, body, extra=()):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        for k, v in extra: self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        p = self.path
        if p == "/":
            return self._send(200, "text/html; charset=utf-8", PAGE.encode(), [("Content-Security-Policy", "default-src 'self' 'unsafe-inline'; frame-ancestors 'none'")])
        if p == "/i18n.js":
            return self._send(200, "text/javascript", b"window.I18N_OK=1;")
        if p == "/img.png":
            return self._send(200, "image/png", PNG)
        if p == "/go":
            return self._send(302, "text/plain", b"", [("Location", "/landed")])
        if p == "/missing":
            return self._send(404, "text/plain", b"nope")
        if p == "/events":
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Connection", "close")
            self.close_connection = True
            self.end_headers()
            for i in range(3):
                self.wfile.write(("data: {\"n\": %d}\n\n" % i).encode()); self.wfile.flush(); time.sleep(0.3)
            return
        self._send(200, "application/json", json.dumps({"ok": True, "path": p, "headers": dict(self.headers)}).encode())
    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        b = self.rfile.read(n)
        self._send(200, "application/json", json.dumps({"len": len(b), "sha": hashlib.sha256(b).hexdigest()}).encode())


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
