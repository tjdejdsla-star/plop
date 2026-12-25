"""Capture the actual outbound Req without starting a CLI or sending data."""
import time
from route_eval import build, worker_mod as wm


class Captured(Exception):
    pass


class Capture:
    name, auth = "codex", "subscription"
    label = "Codex"

    def start(self, req):
        raise Captured(req)


def samples():
    st, worker = build()
    worker._history_text = lambda q: ""
    wm.aboutme.context = lambda *a: ""
    wm.linkmemo = None
    question = "지금 맡긴 일 중에 확인할 일이 있어?"
    for size in (0, 8):
        lines = ["- 사용량: 5시간 20%, 이번 주 32%"]
        lines += ["- 하는 중: 모임 자료 %d 정리 [작업]" % i for i in range(size)]
        lines += ["- 확인 기다리는 카드: 모임 자료 %d / 공개 범위를 확인해 주세요." % i for i in range(min(size, 5))]
        lines += ["- 끝냄 2026-12-13 12:00: 모임 자료 %d → 사진과 문서 목록을 정리했어요." % i for i in range(size)]
        snapshot = "\n".join(lines)
        worker._status_text = lambda: snapshot
        for mode in ("cold", "warm", "resume"):
            worker._talk_warm_ok = lambda *a: mode == "warm"
            sid = "session-%d" % size if mode == "resume" else None
            st.set("talk_session", {"sid": sid, "at": time.time(), "engine": "codex"})
            try:
                worker._talk_one(123, question, "hub", True, Capture(), None, False)
            except Captured as e:
                req = e.args[0]
                assert req.resume == sid and req.warm == (mode == "warm")
                assert req.prompt.count(question) == 1 and req.prompt.count(snapshot) == 1
                yield mode, size, req, snapshot
            else:
                raise AssertionError("no outbound request")


if __name__ == "__main__":
    seen = set()
    for mode, size, req, snapshot in samples():
        assert snapshot not in req.system
        seen.add((mode, size))
    assert len(seen) == 6
    print("PASS talk payload cold/warm/resume x empty/busy")
