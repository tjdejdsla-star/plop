"""같은 가상 엔진과 세 가지 요청의 배정 시간을 잰다. 공급자나 실제 기록에 접근하지 않는다."""
import os
import statistics
import sys
import time
from pathlib import Path

sys.path.insert(0, os.environ.get("BENCH_PLOP") or str(Path(__file__).resolve().parents[1]))
import config, engines, route, worker


class Offline:
    auth = "subscription"
    type = "acp"

    def __init__(self, index, count):
        self.name = self.label = "account-%s" % index
        self.conf = {"card":{"tools":True,"level":4,"web":True}}
        self.ids = ["trial-%d" % i for i in range(count)]

    def available(self):
        return True

    def models(self):
        return self.ids


def run(count, explicit, *, cold=False):
    pool = [Offline(i, count) for i in range(3)]
    cfg = {"roles":{}, "route":{}}
    config.get = lambda: cfg
    engines.chain = lambda *a,**k: [(e, e.ids[0] if explicit else "") for e in pool]
    w = worker.Worker.__new__(worker.Worker)
    w.mcool, w.cool, w.mdefault = {}, {}, {}
    w._load = w._learned = w._pace = w._used = lambda: {}
    tasks = [route.request("", need=t) for t in ("code", "write", "research")]
    revision = 0
    def measure():
        nonlocal revision
        start = time.process_time_ns()
        for i in range(90):
            if cold:
                revision += 1
                for eng in pool:
                    eng.ids[-1] = "new-%d" % revision
            pairs, _, _ = w._choose("work", req=tasks[i % 3])
            assert len(pairs) == 3 and pairs[0][0] is pool[0]
            if explicit:
                assert pairs[0][1] == pool[0].ids[0]
        return (time.process_time_ns() - start) / 90000
    measure()
    return round(statistics.median(measure() for _ in range(9)), 2)


if __name__ == "__main__":
    print("지정", run(4, True), "자동", run(4, False), "대규모 자동", run(60, False),
          "매번 교체", run(60, False, cold=True))
