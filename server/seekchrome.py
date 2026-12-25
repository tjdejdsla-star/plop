# -*- coding: utf-8 -*-
"""조사 도구(seek.py)가 쓰는 창 없는 Chrome. 사용자의 Chrome 과 따로 하나를 켜고, 끝나면 끄고 지운다."""
from __future__ import annotations
import base64, html, json, os, pathlib, shutil, subprocess, tempfile, time

MOST = 8            # 한 번에 여는 쪽
GROWN = r"""JSON.stringify([document.readyState, [document, ...[...document.querySelectorAll('iframe')].map(f => { try { return f.contentDocument } catch (e) { return null } })]
.reduce((n, d) => n + (d && d.body ? d.body.innerText.length + d.images.length * 9 : 0), 0)])"""


class Stopped(Exception):
    """이곳을 더 열지 않는 까닭."""


class Chrome:
    """창 없는 Chrome 하나. with 로 쓰고 끝나면 꺼진다."""

    def __init__(self, end):
        self.end, self.n, self.p, self.dir = end, 0, None, None

    def __enter__(self):
        import preview, wsock
        exe = preview.chrome()
        if not exe:
            raise Stopped("이 컴퓨터에 Chrome 이 없어요")
        self.dir = tempfile.mkdtemp(prefix="plop-seek-chrome-")
        try:
            self.p = subprocess.Popen([exe, "--headless=new", "--window-size=1200,2400", "--host-resolver-rules=MAP localhost ~NOTFOUND,MAP *.localhost ~NOTFOUND,MAP *.local ~NOTFOUND", "--use-mock-keychain", "--user-data-dir=" + self.dir, "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check",
                                       "--disable-extensions", "--mute-audio", "--lang=ko", "about:blank"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                      start_new_session=True)
            port = os.path.join(self.dir, "DevToolsActivePort")
            while True:
                if os.path.exists(port):
                    with open(port) as f:
                        a = f.read().split()
                    if len(a) >= 2:
                        break
                if time.time() > self.end or self.p.poll() is not None:
                    raise Stopped("Chrome 이 켜지지 않았어요")
                time.sleep(0.1)
            self.ws = wsock.WS.connect("ws://127.0.0.1:%s%s" % (a[0], a[1]), timeout=max(3, self.end - time.time()))
        except BaseException:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        if self.p:
            self.p.terminate()
            try:
                self.p.wait(5)
            except subprocess.TimeoutExpired:
                self.p.kill()
                self.p.wait()
        shutil.rmtree(self.dir, ignore_errors=True)   # 이번에 만든 빈 자리일 뿐이다

    def call(self, method, params=None, sid=None):
        self.n += 1
        self.ws.send(json.dumps({"id": self.n, "method": method, "params": params or {}, **({"sessionId": sid} if sid else {})}))
        while time.time() < self.end + 3:
            m = json.loads(self.ws.recv())
            if m.get("id") == self.n:
                if m.get("error"):
                    raise OSError(str(m["error"].get("message"))[:200])
                return m.get("result") or {}
        raise TimeoutError()

    def run(self, sid, js):
        r = (self.call("Runtime.evaluate", {"expression": js, "returnByValue": True}, sid).get("result") or {}).get("value")
        return json.loads(r) if isinstance(r, str) else None

    def pages(self, asks):
        """asks = [(주소, 읽는 식)] → [읽은 것 | None]. 한꺼번에 열고, 글이 다 나와 더 늘지 않을 때 읽는다."""
        tabs = []
        for url, js in asks[:MOST]:
            tid = self.call("Target.createTarget", {"url": url})["targetId"]
            tabs.append([self.call("Target.attachToTarget", {"targetId": tid, "flatten": True})["sessionId"], js, -1, None])
            time.sleep(0.4)
        stop = min(self.end - 1, time.time() + 14)
        while time.time() < stop and any(t[3] is None for t in tabs):
            time.sleep(0.7)
            for t in tabs:
                if t[3] is None:
                    st = self.run(t[0], GROWN) or ["", 0]
                    if st[0] == "complete" and st[1] > 150 and st[1] == t[2]:
                        t[3] = self.run(t[0], t[1])
                    t[2] = st[1]
        return [t[3] or self.run(t[0], t[1]) for t in tabs]


def sheet(files, path, seconds=20):
    """받아 둔 그림들을 이름과 함께 한 장에 모아 찍는다(하나씩 열지 않고 견주려고)."""
    cells = "".join('<figure><img src="%s"><figcaption>%s</figcaption></figure>' % (pathlib.Path(f).as_uri(), html.escape(os.path.basename(f))) for f in files)
    with tempfile.TemporaryDirectory(prefix="plop-sheet-") as d, Chrome(time.time() + seconds) as c:
        page = os.path.join(d, "a.html")
        with open(page, "w", encoding="utf-8") as f:
            f.write("<meta charset=utf-8><style>body{margin:12px;display:grid;grid-template-columns:repeat(4,1fr);gap:12px;font:600 18px sans-serif}"
                    "figure{margin:0}img{width:100%%;height:380px;object-fit:contain;background:#eee}</style>%s" % cells)
        tid = c.call("Target.createTarget", {"url": pathlib.Path(page).as_uri()})["targetId"]
        sid = c.call("Target.attachToTarget", {"targetId": tid, "flatten": True})["sessionId"]
        c.call("Emulation.setDeviceMetricsOverride", {"width": 1500, "height": 900, "deviceScaleFactor": 1, "mobile": False}, sid)
        while time.time() < c.end - 4 and not c.run(sid, "JSON.stringify(document.readyState=='complete'&&document.images.length>0)"):
            time.sleep(0.2)
        tall = c.run(sid, "JSON.stringify(document.documentElement.scrollHeight)") or 900
        shot = c.call("Page.captureScreenshot", {"format": "jpeg", "quality": 65, "captureBeyondViewport": True, "clip": {"x": 0, "y": 0, "width": 1500, "height": tall, "scale": 0.7}}, sid)
    with open(path, "wb") as f:
        f.write(base64.b64decode(shot["data"]))
    return path
