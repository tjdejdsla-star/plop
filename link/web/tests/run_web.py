"""웹 연결 끝에서 끝까지: 가짜 plop · 중계(wrangler dev) · Mac 쪽 link · 정적 웹(8800) · 진짜 Chromium."""
import json, os, subprocess, sys, tempfile, time, urllib.request
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))            # link/
sys.path.insert(0, os.path.join(ROOT, "..", "server"))             # the Mac side of the link lives in server/
import link as L
PLOP, RELAY, WEB = 18788, 8791, 8800
RELAY_URL = "http://127.0.0.1:%d" % RELAY
os.environ["NO_PROXY"] = os.environ["no_proxy"] = "127.0.0.1,localhost"
os.environ["WRANGLER_SEND_METRICS"] = "false"
procs, tmp = [], tempfile.mkdtemp(prefix="plopweb-")
def wait(url, secs=90):
    t = time.time()
    while time.time() - t < secs:
        try:
            with urllib.request.urlopen(url, timeout=2) as r: return r.read()
        except Exception: time.sleep(0.5)
    raise SystemExit("not up " + url)
try:
    procs.append(subprocess.Popen([sys.executable, os.path.join(HERE, "fake_web_plop.py"), str(PLOP)]))
    procs.append(subprocess.Popen([sys.executable, os.path.join(HERE, "serve_dist.py"), str(WEB), os.path.join(ROOT, "web", "dist")]))
    log = open(os.path.join(tmp, "wrangler.log"), "w")
    procs.append(subprocess.Popen(["npx", "wrangler", "dev", "--port", str(RELAY), "--ip", "127.0.0.1", "--persist-to", os.path.join(tmp, "wr")],
                                  cwd=os.path.join(ROOT, "relay"), stdout=log, stderr=log, start_new_session=True))
    wait(RELAY_URL + "/v1/health", 120)
    lk = L.Link(tmp, lambda: PLOP, "test", conf={"relay": RELAY_URL, "lan_port": 47998, "bonjour": False, "name": "시험 Mac"})
    lk.start()
    for _ in range(40):
        if lk.relay_online: break
        time.sleep(0.25)
    p = lk.start_pairing()
    frag = p["qr"].split("#", 1)[1]
    open(os.path.join(tmp, "qr.txt"), "w").write(p["qr"])
    sig = os.path.join(tmp, "sig"); os.makedirs(sig)
    br = subprocess.Popen(["node", os.path.join(HERE, "browser.js"), "http://localhost:%d" % WEB, frag, p["qr"], sig])
    def waitf(n, secs=180):
        t = time.time()
        while not os.path.exists(os.path.join(sig, n)):
            if br.poll() is not None or time.time() - t > secs: return False
            time.sleep(0.2)
        return True
    if waitf("stop-mac"):
        lk.shutdown(); time.sleep(1.5); open(os.path.join(sig, "mac-stopped"), "w").close()
    if waitf("start-mac"):
        lk = L.Link(tmp, lambda: PLOP, "test", conf={"relay": RELAY_URL, "lan_port": 47997, "bonjour": False, "name": "시험 Mac"})
        lk.start(); open(os.path.join(sig, "mac-started"), "w").close()
    if waitf("forget"):
        for did in list(lk.devices): lk.forget(did)
        open(os.path.join(sig, "forgot"), "w").close()
    br.wait(240)
    class R: returncode = br.returncode
    r = R
    print("devices on mac:", [(d["name"], d["kind"]) for d in lk.devices.values()] if isinstance(lk.devices, dict) else lk.devices)
    sys.exit(r.returncode)
finally:
    for pr in procs:
        try: os.killpg(pr.pid, 15) if pr.args[0] == "npx" else pr.terminate()
        except Exception: pass
