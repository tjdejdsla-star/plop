# -*- coding: utf-8 -*-
"""한 TLS 연결을 읽는 실과 쓰는 실이 함께 써도 안 깨지는지 (wsock.TLS, 2026-12-17).
    python3 tests/wsock_tls_1217_test.py
그냥 SSLSocket 이면 BlockingIOError·망가진 글·멈춤이 나서 폰 연결(중계)이 통째로 끊겼다. WSOCK_OLD=1 이면 옛 방식으로 돌려 본다."""
import os, socket, ssl, subprocess, sys, tempfile, threading, time
PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import wsock  # noqa: E402

wrap = (lambda s: s) if os.environ.get("WSOCK_OLD") else wsock.TLS
tmp = tempfile.mkdtemp(prefix="wsock-")
subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", tmp + "/k", "-out", tmp + "/c",
                "-days", "1", "-subj", "/CN=localhost"], check=True, capture_output=True)
a, b = socket.socketpair()
sc = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
sc.load_cert_chain(tmp + "/c", tmp + "/k")
cc = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
cc.check_hostname, cc.verify_mode = False, ssl.CERT_NONE
got = {}
t = threading.Thread(target=lambda: got.update(s=sc.wrap_socket(a, server_side=True)), daemon=True)
t.start()
c = cc.wrap_socket(b)
t.join(5)
ends = [wsock.WS(wrap(got["s"]), client=False), wsock.WS(wrap(c), client=True)]
N, bad, left = 400, [], []


def tx(ws, who):
    try:
        for i in range(N):
            ws.send(bytes([who]) + i.to_bytes(4, "big") + bytes([i % 251]) * (i * 97 % 60000))
    except Exception as e:
        bad.append("send %s %s" % (type(e).__name__, e))


def rx(ws, whos):
    seen = {w: 0 for w in whos}
    try:
        while any(v < N for v in seen.values()):
            m = ws.recv()
            w, i = m[0], int.from_bytes(m[1:5], "big")
            if i != seen[w] or m[5:] != bytes([i % 251]) * (i * 97 % 60000):
                raise ValueError("순서나 내용이 틀림 %s %s" % (w, i))
            seen[w] += 1
        left.append(1)
    except Exception as e:
        bad.append("%s %s %s" % (type(e).__name__, e, seen))


for ws in ends:
    ws.sock.settimeout(10)
th = [threading.Thread(target=tx, args=(ends[k // 3], k + 1), daemon=True) for k in range(6)]
th += [threading.Thread(target=rx, args=(ends[1], (1, 2, 3)), daemon=True), threading.Thread(target=rx, args=(ends[0], (4, 5, 6)), daemon=True)]
[x.start() for x in th]
end = time.time() + 60
[x.join(max(0, end - time.time())) for x in th]
assert not bad and len(left) == 2, bad or "멈춤"
print("  통과  여러 실이 함께 보내고 받아도 순서와 내용이 그대로 (%d통)" % (N * 6))

ends[1].sock.settimeout(.3)
try:
    ends[1].recv()
    raise SystemExit("시간 넘김이 안 남")
except socket.timeout:
    pass
ends[0].send(b"after")
assert ends[1].recv() == b"after"
print("  통과  글 사이의 시간 넘김 뒤에도 이어서 받음")

ends[0].sock.sendall(b"\x82\x7e\x10\x00half")        # 4096바이트라고 하고 4바이트만
try:
    ends[1].recv()
    raise SystemExit("반 토막 글을 받음")
except wsock.WSClosed:
    print("  통과  글 가운데에서 멈추면 어긋난 채 잇지 않고 끊음")
