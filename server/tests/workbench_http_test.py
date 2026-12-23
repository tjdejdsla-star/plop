"""작업실 API 통합 검증. 임시 plop 만 사용하고 AI에 메시지를 보내지 않는다."""
from pathlib import Path
import hashlib, json, os, socket, subprocess, sys, tempfile
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
from urllib.error import HTTPError
from urllib.request import Request, urlopen

plop = Path(__file__).resolve().parents[1]
root = Path(tempfile.mkdtemp(prefix="plop-workbench-http-"))
(root / "Work" / "_AI작업실").mkdir(parents=True)
data = root / "data"
data.mkdir()
(data / "config.json").write_text("{}")
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    port = str(sock.getsockname()[1])
os.environ.update(PLOP_DATA=str(data), PLOP_CONFIG=str(data/"config.json"), PLOP_WORK_DIR=str(root/"Work"),
                  PLOP_SERVER_PORT=port, PLOP_PROBE="0", PLOP_SITE_FETCH="0", PLOP_LINK="0", PLOP_RAM_GATE="0")
sys.path.insert(0, str(plop))
import dispatch, flow
from store import Store
s = Store(str(data / "plop.db"), owner=True)
dispatch.ensure(s)
flow.ensure(s)
tid = dispatch.new_thread(s, "사진", "예제")
job = s.add_job(None, "사진 조정", "사진 조정", "work", [], status="done")
dispatch.attach(s, "job", job, tid)
s.db.close()
base = "http://127.0.0.1:" + port

def fetch(path, obj=None, expected=200):
    req = Request(base+path, data=json.dumps(obj).encode() if obj is not None else None,
                  headers={"Content-Type": "application/json"})
    try:
        res = urlopen(req, timeout=5)
    except HTTPError as exc:
        res = exc
    with res:
        assert res.code == expected, (path, res.code)
        if path.startswith("/workbench"):
            assert res.headers["Cache-Control"] == "no-store"
        return json.load(res)

def event(stream, kind):
    for _ in range(40):
        line = stream.readline()
        assert line, "event stream closed"
        if kind == "workbench":
            assert line != b"event: pulse\n", "unexpected pulse on legacy stream"
        if line == ("event: " + kind + "\n").encode():
            data = stream.readline()
            assert data.startswith(b"data: ")
            return json.loads(data[6:])
    raise AssertionError("missing " + kind)


def item():
    return next(row for row in fetch("/workbench")["items"] if row["id"] == tid)

proc = subprocess.Popen([sys.executable, "-B", str(plop/"server.py")], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
try:
    line = proc.stdout.readline()
    assert "서버가 켜졌어요" in line.decode(errors="ignore"), line[:100]
    path = f"/workbench/{tid}/draft"
    assert item()["draft"] == ""
    body = {"text":"이어서 쓸 글\n두 번째 줄", "rev":0}
    with urlopen(base + "/events?pulse=1", timeout=6) as stream:
        first = event(stream, "state")
        assert isinstance(first["jobs"], list)
        assert first["inbox"]["running"] == []
        assert fetch("/state")["inbox"]["running"] == []
        assert event(stream, "pulse") == 25
    with urlopen(base + "/events", timeout=6) as stream:
        assert isinstance(event(stream, "state"), dict)
        assert fetch(path, body)["rev"] == 1
        # No draft text travels in a broadcast. A second client looks it up after commit.
        assert event(stream, "workbench") == {"id": tid}
        assert item()["draft"] == body["text"]
    assert fetch(path, body)["rev"] == 1
    assert fetch(path, {"text":"다른 편집", "rev":0}, 409)["error"]
    assert item()["draft"] == body["text"]
    assert fetch(f"/threads/{tid}/pin", {"on":True})["pinned"] and item()["pinned"]
    for url in ("/state", "/inbox", f"/threads/{tid}"):
        assert "이어서 쓸 글" not in json.dumps(fetch(url), ensure_ascii=False)
    assert fetch(path, {"text":"", "rev":1})["rev"] == 2
    assert item()["draft"] == ""
    retired = {"sc5.d1958728d7897b48.wav", "sc5.29cf8fe876141db1.wav"}
    for name in retired:
        fetch("/sounds/" + name, expected=404)
    for file in (plop/"web"/"sounds").glob("*.wav"):
        if file.name in retired:
            continue
        url = base + "/sounds/" + file.name
        with urlopen(url, timeout=5) as response:
            blob = response.read()
            assert response.headers["Content-Type"] == "audio/wav" and blob == file.read_bytes()
            tag = response.headers["ETag"]
            assert tag.strip('"') == hashlib.sha256(blob).hexdigest()[:16]
        try:
            urlopen(Request(url, headers={"If-None-Match":tag}), timeout=5)
        except HTTPError as exc:
            assert exc.code == 304
        else:
            raise AssertionError("cache miss")
    print("workbench HTTP OK")
finally:
    proc.terminate()
    proc.communicate(timeout=15)
