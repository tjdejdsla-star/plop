# -*- coding: utf-8 -*-
"""이 Mac 안에서만 듣는 웹 서버 셋이 켤 때 DNS 를 묻지 않는지 (bind-1222). python3 tests/localweb_1222_test.py"""
import contextlib
import io
import os
import socket
import struct
import sys
import tempfile
import threading
import time
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
tmp = tempfile.TemporaryDirectory()
os.environ.update(PLOP_DATA=tmp.name, PLOP_WORK_DIR=tmp.name, PLOP_PROBE="0", PLOP_SIGNALS="0")


def asked(*_):
    raise AssertionError("DNS 에 이름을 물었어요")


import direct_google  # noqa: E402
import otel  # noqa: E402
import server  # noqa: E402

socket.getfqdn = socket.gethostbyaddr = asked
srv = server.Server(("127.0.0.1", 0), type("H", (server.BaseHTTPRequestHandler,), {
    "do_GET": lambda h: (h.send_response(204), h.end_headers()), "do_POST": lambda h: 1 / 0, "log_message": lambda *a: None}))
assert srv.server_name == "127.0.0.1" and srv.server_port == srv.server_address[1] and srv.daemon_threads
threading.Thread(target=srv.serve_forever, daemon=True).start()
assert urllib.request.urlopen("http://127.0.0.1:%d/" % srv.server_port, timeout=5).status == 204


def wrote(raw):
    """그만큼 보내고 갑자기 끊었을 때 서버가 오류로 적은 것"""
    with contextlib.redirect_stderr(io.StringIO()) as said:
        c = socket.create_connection(srv.server_address, timeout=5)
        c.sendall(raw)
        time.sleep(.2)
        c.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
        c.close()
        time.sleep(.3)
    return said.getvalue()


assert wrote(b"GET / HT") == "", "끊긴 것은 적지 않는다"
assert "ZeroDivisionError" in wrote(b"POST / HTTP/1.1\r\nHost: a\r\n\r\n"), "진짜 오류는 적는다"
srv.shutdown()
srv.server_close()
otel._conf = lambda: {}
assert otel.start(tmp.name)
otel.stop()
direct_google.Loopback(("127.0.0.1", 0), direct_google.Callback).server_close()
print("통과: 서버 셋 모두 DNS 를 묻지 않고 켜지고, 끊긴 연결은 오류로 적지 않음")
