"""외부 호출 없이 작업자와 실제 배정 규칙을 모든 계정 구성에서 검증한다."""
from itertools import combinations
from pathlib import Path
import os
import sys
import tempfile
import threading
import time
from types import SimpleNamespace
from unittest.mock import patch
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
tmp = tempfile.mkdtemp()
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp+"/config.json", PLOP_WORK_DIR=tmp, PLOP_RAM_GATE="0",
                  PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_SESSIONS_DIR=tmp)
import askmany, config, detect, engines, model_harness as h, modelchoice, route, worker

TYPES = ("claude_code", "agy", "codex")


class Engine:
    auth = "subscription"

    def __init__(self, kind):
        self.type = self.name = self.label = kind
        self.ids = ["m-1", "m-2"]
        self.conf = {"card": {"level": 5, "tools": True, "web": True, "see": True, "hear": True}}
        self.online = True

    def available(self):
        return self.online

    def models(self):
        return list(self.ids)

    def routing_models(self):
        return self.ids


class Matrix(unittest.TestCase):
    def setUp(self):
        self.w = w = worker.Worker.__new__(worker.Worker)
        w.mcool, w.cool, w.mdefault, w.active, w.adopting = {}, {}, {}, {}, {}
        w.lock = threading.RLock()
        w._pace = w._learned = w._used = w._load = lambda: {}
        w.store = SimpleNamespace(q=lambda *_: [])
        self.conf = {"roles": {}, "route": {"mode": "best"}, "local_only_cats": ["비공개"]}
        self.engines = {}
        for context in (patch.object(config, "get", return_value=self.conf),
                        patch.object(engines, "get", side_effect=self.engines.get),
                        patch.object(engines, "confs", side_effect=lambda: self.engines),
                        patch.object(askmany, "ram", return_value="ok")):
            context.start()
            self.addCleanup(context.stop)
        self.set_engines(TYPES)

    def set_engines(self, kinds):
        self.engines.clear()
        self.engines.update({k: Engine(k) for k in kinds})
        self.conf["roles"] = {r: [{"engine": k, "model": ""} for k in kinds] for r in ("work","plan","talk")}

    def order(self, role="work", **kw):
        return self.w._choose(role, req=route.request("", role=role), **kw)[0]

    def test_combinations(self):
        for n in range(4):
            for kinds in combinations(TYPES, n):
                with self.subTest(kinds=kinds):
                    self.set_engines(kinds)
                    for role in ("work", "plan", "talk"):
                        pairs = self.order(role)
                        self.assertEqual({e.name for e, m in pairs}, set(kinds))
                        self.assertTrue(all(m in e.ids for e, m in pairs))
                    picked, _ = askmany.choose(self.w, {"all": True}, route.request("", role="talk"))
                    self.assertEqual({e.name for e, _ in picked}, set(kinds))
                    for k in kinds:
                        self.assertEqual(self.order(want=k+":m-2")[0], (self.engines[k], "m-2"))
                        peers = self.w._large(exclude=k)[0]
                        self.assertEqual({e.name for e, _ in peers}, set(kinds) - {k})
                        self.engines[k].online = False
                        self.assertEqual({e.name for e, _ in self.order()},set(kinds)-{k})
                        self.engines[k].online = True
                        self.engines[k].ids = ["new"]
                        self.assertEqual(self.order(want=k+":m-2")[0][1], "new")
                        self.engines[k].ids = ["m-1","m-2"]

    def test_lifecycle(self):
        self.set_engines(["future"])
        e = self.engines["future"]
        e.ids = []
        self.assertEqual(self.order(), [])
        e.ids = ["a","b","a"]
        self.assertEqual(self.order(), [(e,"a")])
        self.assertTrue(self.w._rejected_model(e, "a", {"subtype":"invalid_model"}))
        self.assertEqual(self.order(), [(e,"b")])
        self.w.mcool.clear()
        self.assertEqual(self.order(), [(e,"a")])
        for bad in ({"ok":True}, {"usage":{"output_tokens":1}}, {"usage":{"turns":1}}, {"fail":"login"}):
            self.assertFalse(h.rejected(dict(bad,stderr="model_not_found")))
        self.assertFalse(h.rejected({"text":"unknown model"}))
        self.assertFalse(h.rejected({"stderr":"network failure"}))

    def test_roles_cost_health_and_capability(self):
        self.set_engines(["future"])
        e = self.engines["future"]
        for row in ({"tools":False}, {"used_pct":100}, {"roles":["talk"]}, {"retired":True},
                    {"available":False}, {"latency_ms":999999}, {"cost":40}, {"used_pct":92}):
            e.conf["model_profiles"]={"m-1":row}
            self.assertEqual(self.order(), [(e,"m-2")], row)
        e.conf["model_profiles"]={"m-1":{"see":False},"m-2":{"see":False}}
        self.assertFalse(self.w._choose("talk",req=route.request("",uses=["see"]))[0])
        e.conf["model_profiles"]={}
        self.w._model_stats=(time.monotonic(),{("future","m-1","work"):{"n":12,"wins":0}})
        self.assertEqual(self.order(), [(e,"m-2")])
        self.assertEqual(self.order(want="future:m-1"), [(e,"m-1")])
        self.assertEqual(self.order(cat="비공개"), [])
        e.auth="local"
        self.assertEqual(self.order(cat="비공개")[0][0],e)

    def test_retry_rotation_and_cancellation(self):
        w=self.w
        calls=[]
        j={"id":1,"status":"running","cat":"test"}
        w.store.job=lambda jid: j
        w.store.update_job=lambda *args,**kw: j.update(kw)
        w._choose_job=lambda job: w._choose("work",req=route.request(""))
        w._job_req=lambda job: route.request("")
        w._limit_plan=lambda jid,job,pairs,pick:(pairs,pick)
        def run(jid,e,m,**kw):
            calls.append((e.name,m))
            if len(calls)==1:
                self.set_engines(["future"])
                return "next"
            if len(calls)==2:
                w._rejected_model(e,m,{"subtype":"model_not_found"})
                return "next_model"
        w._run_one=run
        with patch.object(worker,"estimate",None):
            w._run(1)
            self.assertEqual(calls[1:],[("future","m-1"),("future","m-2")])
            calls.clear()
            w.active[1]={"cancel":True}
            w._run(1)
            self.assertEqual(len(calls),1)

    @patch.object(worker, "estimate", None)
    def test_handoff_in_every_configuration(self):
        w = self.w
        w._job_req = lambda j: route.request("")
        w._choose_job = lambda j: self.w._choose("work", req=w._job_req(j))
        w._limit_plan = lambda jid, job, pairs, pick: (pairs, pick)
        for n in range(1, len(TYPES) + 1):
            for kinds in combinations(TYPES, n):
                with self.subTest(kinds=kinds):
                    self.set_engines(kinds)
                    w.mcool.clear()
                    calls = []
                    job = {"id": 1, "status": "running", "cat": "trial"}
                    w.store.job = lambda jid: job
                    w.store.update_job = lambda *args, **kw: job.update(kw)
                    def run(jid, engine, model, **kw):
                        calls.append((engine.name, model))
                        if model == "m-1":
                            w._rejected_model(engine, model, {"subtype": "invalid_model"})
                            return "next_model"
                        if len(calls) < n * 2:
                            return "next"
                        job["status"] = "done"
                    w._run_one = run
                    w._run(1)
                    self.assertEqual(job["status"], "done")
                    self.assertEqual(len(calls), n * 2)
                    self.assertEqual(set(calls), {(k, m) for k in kinds for m in ("m-1", "m-2")})

    def test_real_adapters_offline(self):
        engine=engines.ClaudeCode("example", {})
        for models in (["plus"], [{"id":"fresh"}], []):
            list(engine.parse({"type":"system","subtype":"init","available_models":models}, {}, None))
            self.assertEqual(h.inventory(engine), [x.get("id") if isinstance(x,dict) else x for x in models])
        gem=engines.Agy("g", {})
        with patch.object(gem,"models",return_value=["gemini-later-high", "other-provider", "gemini-orchestrator"]):
            self.assertEqual(h.inventory(gem),["gemini-later-high"])
        with patch.object(gem, "bin", return_value="test"), patch.object(gem, "env", return_value={}), \
                patch("engines.agy.subprocess.run") as run:
            for code, out, expected in ((0, b"gemini-new\tdata", ["gemini-new"]),
                                        (1, b"", ["gemini-new"]), (0, b"", [])):
                run.return_value = SimpleNamespace(returncode=code, stdout=out)
                gem._fetch_models()
                self.assertEqual(h.inventory(gem), expected)
        cx=engines.Codex("other", {})
        with patch.object(cx,"bin",return_value="test-cli"), patch.object(detect,"_run") as call:
            detect._cx["test-cli"]=(time.time(),["new"])
            self.assertEqual(h.inventory(cx), ["new"])
            call.assert_not_called()
            detect.clear_codex_models()

    def test_usage_and_cache_change(self):
        self.set_engines(["a","b"])
        self.w._used=lambda:{"a":99}
        self.assertEqual(self.order()[0][0].name,"b")
        self.w._used=lambda:{}
        a=self.engines["a"]
        a.ids=["r"]
        self.w.store.get=lambda k:{"a":["custom"]} if k=="models_custom" else {}
        self.assertEqual(self.order(want="a:custom")[0],(a,"custom"))
        self.w.store.get=lambda k:{}
        self.assertEqual(self.order(want="a:custom")[0],(a,"r"))
        a.online=False
        self.assertEqual(self.order()[0][0].name,"b")

    def test_catalog_delta(self):
        self.set_engines(["future"])
        e = self.engines["future"]
        for ids in (["a", "b", "c"], ["c", "a", "d"], ["d", "b"], ["b", "d"]):
            e.ids = ids
            self.assertEqual(self.order(), [(e, ids[0])])
        e.conf["no_tools"] = True
        self.assertFalse(self.order())
        e.conf["no_tools"] = False
        e.conf["model_profiles"] = {"b": {"available": False}}
        self.assertEqual(self.order(), [(e, "d")])
        e.conf["model_profiles"]["b"]["available"] = True
        self.assertEqual(self.order(), [(e, "b")])
        e.ids = []
        self.assertFalse(self.order())

    def test_large_context_and_ids(self):
        self.set_engines(["future"])
        e = self.engines["future"]
        e.conf["model_profiles"] = {"m-1": {"context": 16}, "m-2": {"context": 512}}
        self.assertEqual(self.order(), [(e, "m-1")])
        req = route.request("", need="longread")
        self.assertEqual(self.w._choose("work", req=req)[0], [(e, "m-2")])
        self.assertEqual(self.order(), [(e, "m-1")])
        self.assertEqual(h.clean_ids(["  valid  ", "--bad", "valid", "bad\n", {}, None]), ["valid"])
        self.assertEqual(h.clean_ids("bad"), [])

    def test_account_boundaries(self):
        self.set_engines(["a", "b", "c"])
        for e in self.engines.values():
            e.type = "future"
        a, b, c = self.engines.values()
        c.conf["model_profiles"] = {"m-1": {"tools": False}}
        self.w._model_stats = (time.monotonic(), {("a", "m-1", "work"): {"n": 10, "wins": 0}})
        self.assertEqual(dict(self.order()), {a: "m-2", b: "m-1", c: "m-2"})
        b.conf["no_tools"] = True
        c.conf["model_profiles"] = {}
        self.assertEqual(dict(self.order()), {a: "m-2", c: "m-1"})
        b.conf["no_tools"] = False
        # 실시간 조회에 맡긴 항목만 검사한다. 수동 능력표는 기존 규칙상 실시간 값보다 우선한다.
        c.conf["card"].pop("tools")
        c.probe_card = lambda name: {"tools": False}
        self.assertEqual(dict(self.order()), {a: "m-2", b: "m-1"})

    def test_snapshot(self):
        detect.clear_codex_models()
        self.addCleanup(detect.clear_codex_models)
        with patch.object(detect,"_run",return_value=(0,'{"models":[{"slug":"a","visibility":"list"}]}')) as call:
            self.assertEqual(detect.codex_models("sample"),["a"])
            self.assertEqual(detect.codex_snapshot("sample"),["a"])
            self.assertEqual(call.call_count,1)
            detect.clear_codex_models()
            call.return_value=(0,'{"models":[]}')
            self.assertEqual(detect.codex_models("sample"),[])
            self.assertEqual(detect.codex_snapshot("sample"),[])
        for kind,model in (("agy","gemini-next-medium"),("claude_code","future"),("codex","nova")):
            self.assertEqual(len(modelchoice.choices(kind,[model,model])),1)


if __name__=="__main__":
    unittest.main()
