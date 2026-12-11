import sys, os
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
D = sys.argv[2]
class H(SimpleHTTPRequestHandler):
    def __init__(s, *a, **k): super().__init__(*a, directory=D, **k)
    def log_message(s, *a): pass
    def end_headers(s):
        s.send_header("Cache-Control", "no-store")
        if s.path.split("?")[0] in ("/", "/index.html"):
            s.send_header("Content-Security-Policy", "default-src 'self'; connect-src 'self' ws: wss:; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; frame-src 'self'; worker-src 'self'; media-src 'self' blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
        super().end_headers()
    def send_head(s):
        p = s.path.split("?")[0]
        if p != "/" and not os.path.exists(os.path.join(D, p.lstrip("/"))):
            s.send_error(404); return None
        return super().send_head()
ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
