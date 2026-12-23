"""시험들이 함께 쓰는 셋: 맞는지 보기(check), 될 때까지 기다리기(wait_for), 서버에 묻기(caller). 불러도 환경은 바뀌지 않는다."""
import json
import time
import urllib.error
import urllib.request


class Check:
    """check("무엇", 맞는지, 틀리면 보일 것). 틀리면 그 자리에서 멈춘다. stop=False 면 끝까지 보고 bad 에 모은다. n 은 통과한 수."""

    def __init__(self, stop=True):
        self.stop, self.n, self.bad = stop, 0, []

    def __call__(self, name, cond, info=None):
        print(("  통과  " if cond else "  실패  ") + str(name), flush=True)
        if cond:
            self.n += 1
            return
        if info is not None:
            print("        ", str(info)[:1500], flush=True)
        if self.stop:
            raise SystemExit(1)
        self.bad.append(name)


check = Check()


def wait_for(fn, sec=40):
    """fn 이 참인 값을 줄 때까지 기다려 그 값을 준다. fn 의 오류는 삼키지 않는다."""
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)


def caller(base, sec=60):
    """call(길, 보낼 것=None) → (상태, 답). 보낼 것이 있으면 POST."""
    def call(path, body=None):
        req = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={"Content-Type": "application/json"}, method="GET" if body is None else "POST")
        try:
            with urllib.request.urlopen(req, timeout=sec) as r:
                return r.status, json.loads(r.read())
        except urllib.error.HTTPError as e:
            return e.code, json.loads(e.read() or b"{}")
    return call
