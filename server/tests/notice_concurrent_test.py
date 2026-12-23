"""서로 다른 설정을 동시에 저장해도 최근 항목과 기기별 값이 남는다. 격리된 파일만 사용한다."""
import concurrent.futures
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import time

root = Path(tempfile.mkdtemp(prefix="plop-settings-"))
path = root / "config.json"
path.write_text(json.dumps({"notify": {"untouched": 77}, "report_level": "mid"}))
os.environ.update(PLOP_DATA=str(root), PLOP_CONFIG=str(path), PLOP_LINK="0")
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import config
import notice

assert Path(config.PATH).resolve() == path.resolve()
routes = []


class Store:
    def changed(self):
        pass


notice.install(Store(), routes, ValueError)
notice.ai_hook = lambda *a, **kw: {}
handlers = {path: fn for path, method, fn in routes if method == "POST"}
writes = [("/notify/settings", {key: value}) for key, value in
          dict(done="always", problem="off", hide=True, quiet="", sound="ask", outside=False).items()]
writes += [("/notify/mute", dict(thread=i, on=True)) for i in range(1, 7)]
writes += [("/push/device", dict(device="device%d" % i, take="me")) for i in range(6)]
start = threading.Barrier(len(writes))
save = config.save


def slow_save(patch):
    time.sleep(0.015)
    return save(patch)


config.save = slow_save


def request(entry):
    url, body = entry

    class Request:
        def body(self):
            start.wait(timeout=5)
            return body

    return handlers[url](Request(), {})


with concurrent.futures.ThreadPoolExecutor(max_workers=len(writes)) as pool:
    list(pool.map(request, writes))
data = json.loads(path.read_text())
n = data["notify"]
assert data["report_level"] == "mid" and n["untouched"] == 77
assert all(n.get(key) == value for _, change in writes[:6] for key, value in change.items())
assert sorted(n["mute"]["threads"]) == list(range(1, 7))
assert n["take"] == {"device%d" % i: "me" for i in range(6)}
print("OK concurrent notification edits", len(writes))
