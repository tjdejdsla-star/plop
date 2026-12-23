#!/usr/bin/env python3
"""플롭-452: web/index.html Base64 폰트 분리·캐시 서빙·실제 브라우저 글꼴 적용 확인.
쓰는 법: PLOP_RAM_GATE=0 python3 tests/font_split_test.py"""
import http.client, json, os, re, shutil, socket, subprocess, sys, tempfile, time, urllib.error, urllib.request
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

os.environ.setdefault("PLOP_RAM_GATE", "0")
PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HTML_PATH = os.path.join(PLOP, "web", "index.html")
FONT_PATH = os.path.join(PLOP, "web", "fonts", "pretendard-variable.woff2")
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


# 1. 파일 분리 확인
html_text = open(HTML_PATH, encoding="utf-8").read()
assert "data:font/" not in html_text, "web/index.html 에 인라인 data:font/ Base64 가 남아 있어요"
assert "fonts/pretendard-variable.woff2" in html_text, "web/index.html 에 외부 폰트 경로가 없어요"
assert os.path.isfile(FONT_PATH), "분리된 폰트 파일이 없어요: " + FONT_PATH
font_bytes = open(FONT_PATH, "rb").read()
assert font_bytes[:4] == b"wOF2", "WOFF2 시그니처가 아니에요"
assert len(font_bytes) > 100_000, "폰트 파일이 비정상적으로 작아요"

# 2. 서버 서빙·캐시 헤더·ETag/304·보안 확인
tmp = tempfile.mkdtemp(prefix="plopfont-")
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
port = free_port()
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_SERVER_PORT=str(port),
           PLOP_PROBE="0", PLOP_RAM_GATE="0", PYTHONDONTWRITEBYTECODE="1")
srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
line = srv.stdout.readline().decode(errors="replace")
assert "plop 서버가 켜졌어요" in line, "서버 시작 실패: " + line

try:
    base = "http://127.0.0.1:%d" % port
    with urllib.request.urlopen(base + "/", timeout=15) as r:
        body = r.read().decode("utf-8")
        assert r.status == 200
        assert "data:font/" not in body
        assert "fonts/pretendard-variable.woff2" in body

    with urllib.request.urlopen(base + "/fonts/pretendard-variable.woff2?v=5adc70b0", timeout=15) as r:
        got = r.read()
        assert r.status == 200
        assert r.headers.get("Content-Type") == "font/woff2", r.headers.get("Content-Type")
        cc = r.headers.get("Cache-Control") or ""
        assert "max-age=31536000" in cc and "immutable" in cc, cc
        etag = r.headers.get("ETag")
        assert etag and etag.startswith('"'), etag
        assert r.headers.get("X-Content-Type-Options") == "nosniff"
        assert got == font_bytes, "내려준 바이트가 파일과 달라요"

    # 조건부 요청(If-None-Match -> 304)
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    conn.request("GET", "/fonts/pretendard-variable.woff2", headers={"If-None-Match": etag})
    resp = conn.getresponse()
    body304 = resp.read()
    assert resp.status == 304, resp.status
    assert body304 == b""
    assert resp.getheader("ETag") == etag
    assert "max-age=31536000" in (resp.getheader("Cache-Control") or "")
    conn.close()

    # 없는 파일·경로 우회 차단(404)
    for bad in ("/fonts/not-found.woff2", "/fonts/..%2Findex.html", "/fonts/index.html"):
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
        conn.request("GET", bad)
        resp = conn.getresponse()
        resp.read()
        assert resp.status == 404, (bad, resp.status)
        conn.close()

    # 3. 실제 브라우저(Chrome)에서 글꼴 로딩·적용 확인
    if os.path.exists(CHROME):
        prof = os.path.join(tmp, "chrome-prof")
        ch = subprocess.Popen(
            [CHROME, "--headless=new", "--use-mock-keychain", "--remote-debugging-port=0", "--user-data-dir=" + prof,
             "--no-first-run", "--no-default-browser-check", "--disable-extensions",
             "--disable-background-networking", "--mute-audio", "about:blank"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        try:
            pfile = os.path.join(prof, "DevToolsActivePort")
            cport = None
            for _ in range(80):
                if os.path.exists(pfile):
                    lines = open(pfile).read().splitlines()
                    if lines:
                        cport = int(lines[0])
                        break
                time.sleep(0.2)
            assert cport, "Chrome DevTools 포트를 열지 못했어요"
            targets = json.loads(urllib.request.urlopen("http://127.0.0.1:%d/json/list" % cport, timeout=10).read())
            ws_url = [t for t in targets if t.get("type") == "page"][0]["webSocketDebuggerUrl"]
            node_check = r"""
const wsUrl = process.argv[1], pageUrl = process.argv[2];
const s = new WebSocket(wsUrl);
let id = 0, loaded;
const wait = new Map();
const loadP = new Promise(r => loaded = r);
const cdp = (m, p = {}) => new Promise(r => { wait.set(++id, r); s.send(JSON.stringify({ id, method: m, params: p })); });
s.onmessage = e => { const m = JSON.parse(e.data); if (m.method === 'Page.loadEventFired') loaded(); if (wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); } };
await new Promise((ok, no) => { s.onopen = ok; s.onerror = no; });
await cdp('Page.enable');
await cdp('Page.navigate', { url: pageUrl });
await Promise.race([loadP, new Promise(r => setTimeout(r, 15000))]);
const expr = `(async () => {
  await document.fonts.ready;
  const faces = [...document.fonts].map(f => ({ family: f.family, status: f.status, weight: f.weight }));
  const pret = faces.find(f => f.family.includes('Pretendard Variable'));
  const res = performance.getEntriesByType('resource')
    .filter(e => e.name.includes('pretendard-variable.woff2'))
    .map(e => ({ name: e.name, status: e.responseStatus, transferSize: e.transferSize }));
  const bodyFont = getComputedStyle(document.body).fontFamily;
  return {
    loaded: !!(pret && pret.status === 'loaded'),
    check400: document.fonts.check('400 16px "Pretendard Variable"'),
    check700: document.fonts.check('700 16px "Pretendard Variable"'),
    bodyFont,
    pret,
    res
  };
})()`;
const r = await cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
console.log(JSON.stringify(r.result.result.value));
s.close();
"""
            res = subprocess.run(["node", "--input-type=module", "-e", node_check, ws_url, base + "/#demo"],
                                 capture_output=True, text=True, timeout=30)
            assert res.returncode == 0, res.stderr
            info = json.loads(res.stdout.strip())
            assert info["loaded"], info
            assert info["check400"] and info["check700"], info
            assert "Pretendard Variable" in info["bodyFont"], info
            assert info["res"] and info["res"][0]["status"] == 200, info
            print("browser font check ok:", info["res"][0])
        finally:
            ch.kill()
            ch.wait(timeout=5)
finally:
    srv.terminate()
    try:
        srv.communicate(timeout=10)
    except subprocess.TimeoutExpired:
        srv.kill()
    shutil.rmtree(tmp, ignore_errors=True)

print("font_split_test ok (html=%d bytes, font=%d bytes)" % (os.path.getsize(HTML_PATH), len(font_bytes)))
