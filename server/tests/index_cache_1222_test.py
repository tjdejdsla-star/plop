"""화면 파일은 바뀐 때만 다시 보내고, 밖에서 이을 때는 줄여서 보낸다."""
import gzip
import io
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ.setdefault("PLOP_DATA", tempfile.mkdtemp())
import server  # noqa: E402


class Fake(server.H):
    command = "GET"

    def __init__(self, headers=None, path="/"):   # 소켓 없이 답만 모은다
        self.headers, self.path = headers or {}, path
        self.sent, self.code, self.wfile = {}, 0, io.BytesIO()

    def send_response(self, code, message=None):
        self.code = code

    def send_header(self, k, v):
        self.sent[k] = v

    def end_headers(self):
        pass


class IndexCache(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        os.mkdir(os.path.join(self.dir, "web"))
        self.page = os.path.join(self.dir, "web", "index.html")
        self.write("<head></head>안녕" + "가" * 9000)
        self.was, server.HERE = server.HERE, self.dir

    def tearDown(self):
        server.HERE = self.was

    def write(self, text):
        with open(self.page, "w", encoding="utf-8") as f:
            f.write(text)

    def get(self, **headers):
        h = Fake({k.replace("_", "-"): v for k, v in headers.items()})
        h.r_index({})
        return h

    def test_whole_then_not_modified(self):
        a = self.get()
        self.assertEqual(a.code, 200)
        self.assertIn(b'window.PLOP_API=""', a.wfile.getvalue())
        self.assertEqual(int(a.sent["Content-Length"]), len(a.wfile.getvalue()))
        for tag in (a.sent["ETag"], "W/" + a.sent["ETag"]):   # 가운데 길이 약한 표로 바꿔도 알아본다
            b = self.get(If_None_Match=tag)
            self.assertEqual((b.code, b.wfile.getvalue()), (304, b""))

    def test_packed(self):
        plain, small = self.get(), self.get(Accept_Encoding="gzip, br")
        self.assertEqual(small.sent["Content-Encoding"], "gzip")
        self.assertEqual(gzip.decompress(small.wfile.getvalue()), plain.wfile.getvalue())

    def test_changed_file_is_sent_again(self):
        tag = self.get().sent["ETag"]
        self.write("<head></head>새 화면")
        b = self.get(If_None_Match=tag)
        self.assertEqual(b.code, 200)
        self.assertIn("새 화면".encode(), b.wfile.getvalue())

    def test_json_packed_only_outside(self):
        big = {"x": "가" * 5000}
        near, far = Fake({"Accept-Encoding": "gzip"}), Fake({"Accept-Encoding": "gzip", "Cf-Ray": "1"})
        near.send_json(big)
        far.send_json(big)
        self.assertNotIn("Content-Encoding", near.sent)
        self.assertEqual(json.loads(gzip.decompress(far.wfile.getvalue())), big)
        self.assertEqual(int(far.sent["Content-Length"]), len(far.wfile.getvalue()))


if __name__ == "__main__":
    unittest.main()
