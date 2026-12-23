"""모델 배정 규칙 자체만 시험한다. 자동 다듬기 사본에 실제 앱이나 계정 자료가 필요 없다."""
from pathlib import Path
from statistics import median
from types import SimpleNamespace
from time import process_time_ns
import sqlite3
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import model_harness as h


class State:
    def __init__(self):
        self.mcool = set()

    def _mcooled(self, engine, model):
        return (engine.name, model) in self.mcool


class Rules:
    cards = {}

    @staticmethod
    def data():
        return Rules.cards

    @staticmethod
    def settings():
        return {"save": "balance", "mode": "best", "learn": True}

    @staticmethod
    def model_for(*args, **kw):
        return ""

    @staticmethod
    def card(engine, model):
        return dict({"tools": True, "level": 4}, **h.profile(engine, model))


def fixture(n):
    pairs = []
    for i in range(n):
        ids = ["sample-%s" % m for m in range(60)]
        eng = SimpleNamespace(name=str(i), type="trial", auth="key", conf={}, models=lambda a=ids:a)
        pairs.append((eng, ""))
    return pairs


def check():
    w = State()
    for n in range(4):
        pairs = fixture(n)
        assert len(h.choose_models(pairs, {}, Rules, w)[0]) == n
    e = pairs[0][0]
    def pick():
        return h.choose_models([(e, "")], {}, Rules, w)[0]
    assert pick()[0][1] == "sample-0"
    w.mcool.add(("0", "sample-0"))
    assert pick()[0][1] == "sample-1"
    w.mcool.clear()
    for p in ({"available":False}, {"roles":["talk"]}, {"tools":False}, {"retired":True},
              {"used_pct":100}, {"cost":2}, {"latency_ms":60000}):
        e.conf["model_profiles"] = {"sample-0":p}
        assert pick()[0][1] == "sample-1", p
    e.models=lambda:["added"]
    assert pick()[0][1] == "added"
    e.routing_models=lambda:[]
    assert not pick()
    assert h.usage_windows({"a":{"at":500,"windows":[{"pct":92,"reset":501},{"pct":98,"reset":499}]},
                            "b":{"at":0,"windows":[{"pct":98}]},
                            "c":{"at":500,"windows":[{"pct":99,"group":"secondary"}]}}, 500) == {"a":92}
    db=sqlite3.connect(":memory:")
    db.row_factory=sqlite3.Row
    db.execute("CREATE TABLE runs(id INTEGER PRIMARY KEY, job_id, engine, model, kind, ok, output_tokens)")
    db.execute("CREATE TABLE jobs(id INTEGER PRIMARY KEY, status)")
    db.executemany("INSERT INTO jobs VALUES(?, ?)", ((1, "failed"), (2, "canceled")))
    db.executemany("INSERT INTO runs(job_id, engine, model, kind, ok, output_tokens) VALUES(NULL, 'e', 'm', 'work', 1, 5)", (() for _ in range(600)))
    def seen(*runs):   # (일, 해냈나, 쓴 글자) 를 더 적은 뒤의 (모두, 해낸 것)
        db.executemany("INSERT INTO runs(job_id, engine, model, kind, ok, output_tokens) VALUES(?, 'e', 'm', 'work', ?, ?)", runs)
        w=State()
        w.store=SimpleNamespace(q=db.execute)
        row=h.recent(w)["e","m","work"]
        return row["n"], row["wins"]
    assert seen() == (512, 512)
    assert seen((2, 0, 9), (1, 0, 0), (None, 0, 0)) == (512, 512)   # 사람이 그만둔 일, 한도에 막혀 한 글자도 못 낸 실행은 모델 탓이 아니다
    assert seen((1, 0, 9), (None, 0, 9)) == (512, 510)
    db.close()
    many, few, none = {"n": 200, "wins": 198}, {"n": 4, "wins": 4}, {}
    assert h.adjustment({}, many, "save") == h.adjustment({}, few, "save") == h.adjustment({}, none, "save") == 0   # 많이 해 봤다고 덤을 주지 않는다
    assert h.adjustment({}, {"n": 12, "wins": 0}, "save") < -1 < h.adjustment({}, {"n": 12, "wins": 9}, "save") < 0


def measure():
    w, pairs = State(), fixture(3)
    samples=[]
    for _ in range(9):
        start=process_time_ns()
        for i in range(500):
            w.mcool={("0", "sample-0")} if i%2 else set()
            order,_=h.choose_models(pairs, {"role":"work"}, Rules, w)
            assert len(order)==3 and order[0][1]=="sample-"+str(i%2)
        samples.append((process_time_ns()-start)/500000)
    return median(samples[1:])


if __name__=="__main__":
    check()
    print("%.3f" % measure() if "--measure" in sys.argv else "배정 규칙 통과")
