"""격리한 저장소와 실제 HTTP 핸들러로 중복 응답과 만료 경계를 검증한다."""
from concurrent.futures import ThreadPoolExecutor
from http.server import ThreadingHTTPServer
import json
import os
from pathlib import Path
import sys
import tempfile
from threading import Barrier, Event, Thread
from types import SimpleNamespace
import urllib.request
import urllib.error

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))


def run(tmp):
    os.environ.update(HOME=tmp, PLOP_DATA=tmp, PLOP_CONFIG=tmp + "/config.json", PLOP_WORK_DIR=tmp,
                      PLOP_AWAKE="0", PLOP_SIGNALS="0", PLOP_PROBE="0", PLOP_LINK_OFFLINE="1")
    import server
    import choice
    from store import Store

    s = server.STORE = Store(str(Path(tmp) / "test.db"))
    server.WORKER = SimpleNamespace(wake=Event())
    cleared = []
    s.notify = lambda event, title, text, data: cleared.extend(data["nids"]) if event == "clear" else None
    with ThreadingHTTPServer(("127.0.0.1", 0), server.H) as http:
        url = "http://127.0.0.1:%d/" % http.server_address[1]
        Thread(target=http.serve_forever, daemon=True).start()

        def call(path, body):
            request = urllib.request.Request(url + path, data=json.dumps(body).encode(),
                                             headers={"Content-Type": "application/json"})
            try:
                with urllib.request.urlopen(request, timeout=6) as response:
                    return response.status, json.load(response)
            except urllib.error.HTTPError as response:
                return response.code, json.load(response)

        def race(a, b):
            gate = Barrier(2)

            def submit(pair):
                gate.wait(4)
                return call(*pair)

            with ThreadPoolExecutor(2) as pool:
                return list(pool.map(submit, (a, b)))

        def add(timeout=None):
            return s.add_ask("확인", "시험", "시험용 선택", "가짜", timeout=timeout)

        other = add()
        for _ in range(12):
            aid = add()
            path = "ask/%s" % aid
            first, second = race((path, {"allow": True, "scope": "once"}), (path, {"allow": False}))
            assert sorted([first[0], second[0]]) == [200, 409]
            assert s.ask(aid)["status"] == ("allowed" if first[0] == 200 else "denied")
            assert cleared.count("ask-%s" % aid) == 1
            assert call(path, {"allow": False})[0] == 409
        for _ in range(12):
            aid = add()
            one, many = race(("ask/%s" % aid, {"allow": False}),
                             ("asks/selected", {"ids": [aid, aid], "allow": True}))
            assert many[0] == 200 and one[0] in [200, 409]
            assert many[1]["decided"] == ([] if one[0] == 200 else [aid])
            assert cleared.count("ask-%s" % aid) == 1
            assert s.ask(other)["status"] == "pending"
        print("PASS 24 HTTP races, losing replies ignored, unrelated request pending")
        mid = s.msg_send("test", "선택", options=["하나", "둘"], wait=True)
        unread = s.msg_send("test", "다른 소식")
        path = "msg/%s/reply" % mid
        replies = race((path, {"option": 0}), (path, {"option": 1}))
        assert sorted(v[0] for v in replies) == [200, 409]
        assert len(s.q("SELECT id FROM msgs WHERE reply_to=?", (mid,))) == 1
        assert s.q("SELECT read FROM msgs WHERE id=?", (unread,))[0]["read"] == 0
        print("PASS one message reply and no collateral reads")
        expired = []
        original_decide = s.decide

        def track_expiry(aid, allow, note=None, status=None):
            result = original_decide(aid, allow, note=note, status=status)
            if result and status == "expired":
                expired.append(aid)
            return result

        s.decide = track_expiry
        aid = add(timeout=-1)
        assert call("ask/%d" % aid, {"allow": True})[0] == 409
        assert s.ask(aid)["status"] == "expired" and expired == [aid]
        assert call("ask/%d" % aid, {"allow": False})[0] == 409 and expired == [aid]
        assert cleared.count("ask-%d" % aid) == 1
        batch = add(timeout=-1)
        assert call("asks/selected", {"ids": [batch], "allow": True})[1]["decided"] == []
        assert s.ask(batch)["status"] != "allowed"
        mid = s.msg_send("test", "시간이 지난 질문", wait=True, ttl=-1)
        public = s.msg_public(s.q("SELECT * FROM msgs WHERE id=?", (mid,))[0])
        assert not public.get("waiting") and public["status"] == "expired"
        assert call("msg/%s/reply" % mid, {"text": "늦은 답"})[0] == 409
        assert s.msg_answer(mid)["status"] == "expired"
        assert not s.q("SELECT id FROM msgs WHERE reply_to=?", (mid,))
        pick = s.add_ask(choice.KIND, "고르기", "시험", "가짜", blocking=False, timeout=-1,
                         more={"options": [{"label": "첫째"}, {"label": "둘째"}]})
        assert choice.answer(s, pick, pick=1) is None and s.ask(pick)["status"] == "expired"
        assert s.ask(other)["status"] == "pending"
        print("PASS expired single, batch, message and choice never accepted")
        http.shutdown()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="plop-decisions-") as directory:
        run(directory)
