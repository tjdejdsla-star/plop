"""시험용 가짜 plop: 받은 머리글을 그대로 돌려주고, /events 는 SSE, /big 은 큰 답."""
import json, sys, time
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def _json(self, obj, code=200):
        b = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        if self.path == "/events":
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Connection", "close")
            self.close_connection = True
            self.end_headers()
            for i in range(3):
                self.wfile.write(("data: {\"n\": %d}\n\n" % i).encode())
                self.wfile.flush()
                time.sleep(0.2)
            return
        if self.path.startswith("/big"):
            n = int(self.path.split("=")[1]) if "=" in self.path else 1000000
            b = bytes(i % 251 for i in range(n))
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(n))
            self.end_headers()
            self.wfile.write(b)
            return
        self._json({"ok": True, "path": self.path, "headers": dict(self.headers)})

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(n)
        self._json({"ok": True, "len": len(body), "sha": __import__("hashlib").sha256(body).hexdigest(),
                    "headers": dict(self.headers)})


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
