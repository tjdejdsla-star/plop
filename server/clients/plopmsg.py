#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭 메신저 연결부. 에이전트(봇, 스크립트)가 플롭으로 말을 보내고 답을 받는다. 표준 라이브러리만 쓴다.

이 파일 하나를 에이전트 폴더에 복사해 쓰면 된다. 텔레그램 봇 부품(tg.py)과 같은 이름의 함수를 갖고 있어서
`import tg` 를 `import plopmsg as tg` 로 바꾸면 그대로 돈다.

    import plopmsg
    plopmsg.send("주간회의 자료를 캘린더에 넣었어요.")                       # 알림
    answer = plopmsg.ask("책장을 다시 켤까요?", options=["네", "아니요"])     # 물음: 답이 올 때까지 기다림 (없으면 None)
    for u in plopmsg.updates(offset, timeout=50):                          # 사용자가 이 에이전트에게 쓴 말 받기
        msg = plopmsg.incoming(u); offset = msg["update_id"] + 1

정하는 값(환경 변수 또는 plopmsg.configure):
    PLOP_URL          플롭 주소. 기본 http://127.0.0.1:8787
    PLOP_AGENT        이 에이전트의 이름(영문·숫자·-_). 기본 "agent"
    PLOP_AGENT_LABEL  화면에 보일 이름. 예: 회의에이전트
    PLOP_AGENT_KEY    Mac 밖에서 붙을 때만 필요한 열쇠 (플롭의 data/agents/<이름>.key 와 같은 값)

명령줄로도 쓴다 (셸 스크립트, 다른 언어에서):
    python3 plopmsg.py send "백업이 끝났어요"
    python3 plopmsg.py ask "지금 배포할까요?" 네 아니요        # 고른 답을 출력
"""
import contextlib
import json
import os
import sys
import threading
import time
import urllib.error
import urllib.request

URL = os.environ.get("PLOP_URL", "http://127.0.0.1:8787").rstrip("/")
AGENT = os.environ.get("PLOP_AGENT", "agent")
LABEL = os.environ.get("PLOP_AGENT_LABEL", "")
KEY = os.environ.get("PLOP_AGENT_KEY", "")
MIRROR = None      # 옮겨 가는 동안 예전 통로로도 같이 보내려면 여기에 함수(text -> bool)를 넣는다. 예: plopmsg.MIRROR = tg.send
MAX_LEN = 16000
COMMANDS = []      # [("today", "오늘 한눈에"), ...]  set_commands() 가 플롭에 알려 빠른 단추로 보인다


def configure(url=None, agent=None, label=None, key=None):
    global URL, AGENT, LABEL, KEY
    URL = (url or URL).rstrip("/")
    AGENT, LABEL, KEY = agent or AGENT, label if label is not None else LABEL, key if key is not None else KEY


def api(path, body=None, http_timeout=30):
    """플롭 한 번 부르기. 실패하면 urllib.error.URLError(연결) 또는 RuntimeError(플롭이 거절)."""
    headers = {"Content-Type": "application/json"}
    if KEY:
        headers["X-Agent-Key"] = KEY
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(URL + path, data=data, headers=headers, method="POST" if data is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=http_timeout) as r:
            return json.loads(r.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        try:
            why = json.loads(e.read().decode("utf-8")).get("error")
        except ValueError:
            why = None
        raise RuntimeError("플롭이 받지 않음 (%s): %s" % (e.code, why or ""))


def post(text, kind="info", options=None, wait=False, ttl=None, reply_to=None):
    """말 하나를 보내고 그 번호(id)를 돌려준다. kind: info(알림) report(보고) alert(경고) ask(물음)."""
    body = {"agent": AGENT, "text": text[:MAX_LEN], "kind": kind}
    if LABEL:
        body["label"] = LABEL
    if options:
        body["options"] = list(options)
    if wait:
        body["wait"] = True
    if ttl:
        body["ttl"] = ttl
    if reply_to:
        body["reply_to"] = reply_to
    return api("/agent/send", body)["id"]


def send(text, chat_id=None, kind="info"):
    """글 한 통. 플롭에 닿지 못하면 False (tg.send 와 같은 약속). chat_id 는 받기만 하고 쓰지 않는다."""
    if "PYTEST_CURRENT_TEST" in os.environ:
        return True
    ok = False
    try:
        post(text.strip(), kind=kind)
        ok = True
    except (urllib.error.URLError, RuntimeError, OSError) as e:
        print("  플롭에 못 보냄: %s" % e)
    if MIRROR:
        try:
            ok = bool(MIRROR(text)) or ok
        except Exception as e:  # 예전 통로가 죽어도 플롭으로 간 것은 그대로
            print("  예전 통로로 못 보냄: %s" % e)
    return ok


def ask(text, options=None, timeout=1800, poll=25):
    """물음을 보내고 답을 기다린다. 답한 글(보기를 골랐으면 그 보기 글)을 돌려준다. 시간이 지나거나 닿지 못하면 None."""
    try:
        mid = post(text.strip(), kind="ask", options=options, wait=True, ttl=timeout)
    except (urllib.error.URLError, RuntimeError, OSError) as e:
        print("  플롭에 못 물어봄: %s" % e)
        return None
    end = time.time() + timeout
    while time.time() < end:
        try:
            a = api("/agent/reply/%d?wait=%d" % (mid, poll), http_timeout=poll + 15)
        except (urllib.error.URLError, OSError):
            time.sleep(3)
            continue
        except RuntimeError:
            return None
        if a.get("status") == "answered":
            return a.get("text")
        if a.get("status") in ("expired", "none"):
            return None
    return None


def updates(offset=0, timeout=0):
    """offset 뒤에 사용자가 이 에이전트에게 쓴 말들. timeout>0 이면 올 때까지 그만큼(초) 기다린다.
    돌려주는 모양은 텔레그램과 같다: [{"update_id": 번호, "message": {"text": ..., ...}}]"""
    wait = max(0, min(55, int(timeout)))
    r = api("/agent/inbox?agent=%s&after=%d&wait=%d" % (AGENT, max(0, int(offset) - 1), wait), http_timeout=wait + 15)
    return [{"update_id": m["id"], "message": {"text": m["text"], "chat": {"id": 0}, "from": {"id": 0, "first_name": ""},
                                               "reply_to": m.get("reply_to"), "option": m.get("option")}} for m in r.get("msgs", [])]


def incoming(update):
    """글이 있는 것만 {"update_id", "text", "chat", "user", "name", "reply_to"} 로."""
    m = update.get("message") or {}
    if not m.get("text"):
        return None
    return {"update_id": update["update_id"], "text": m["text"], "chat": 0, "user": 0, "name": "", "reply_to": m.get("reply_to")}


def allowed(msg):
    """플롭으로 온 말은 플롭이 이미 주인을 확인했으므로 늘 True."""
    return True


@contextlib.contextmanager
def typing(chat_id=None):
    """블록 동안 플롭 화면에 '쓰는 중' 을 띄운다. 실패해도 조용히."""
    if "PYTEST_CURRENT_TEST" in os.environ:
        yield
        return
    stop = threading.Event()

    def loop():
        while not stop.is_set():
            with contextlib.suppress(Exception):
                api("/agent/typing", {"agent": AGENT, "on": True}, http_timeout=10)
            stop.wait(5)

    threading.Thread(target=loop, daemon=True).start()
    try:
        yield
    finally:
        stop.set()
        with contextlib.suppress(Exception):
            api("/agent/typing", {"agent": AGENT, "on": False}, http_timeout=10)


def set_commands(commands=None):
    """플롭 화면에 이 에이전트의 빠른 단추(자주 쓰는 말)를 알린다."""
    if "PYTEST_CURRENT_TEST" in os.environ:
        return
    cmds = commands if commands is not None else COMMANDS
    with contextlib.suppress(urllib.error.URLError, RuntimeError, OSError):
        api("/agent/commands", {"agent": AGENT, "label": LABEL, "commands": [{"cmd": c, "desc": d} for c, d in cmds]})


class Mirror:
    """예전 통로(예: 텔레그램 봇)를 그대로 쓰면서 플롭에도 같이 보내고, 플롭에서 쓴 말도 같이 받게 해 주는 다리.

    예전 통로가 주인이다. 플롭이 꺼져 있거나 옛 판이어도 예전 통로는 그대로 돌고, 플롭은 한동안(retry 초) 건너뛴다.
        PLOP = plopmsg.Mirror("plop_state.json")
        PLOP.out("알림 글")                                   # 예전 통로로 보낸 뒤 플롭에도
        PLOP.poll(예전_updates, offset, timeout, 꾸미기)       # 예전 통로를 기다리면서 틈틈이 플롭도 봄
    """

    def __init__(self, state_file, step=5, retry=60):
        self.state_file, self.step, self.retry = str(state_file), step, retry
        self.down_until = 0.0

    def _ok(self):
        return "PYTEST_CURRENT_TEST" not in os.environ and time.time() >= self.down_until

    def _fail(self, what, e):
        self.down_until = time.time() + self.retry
        print("  플롭 %s 실패(%d초 쉬었다 다시): %s" % (what, self.retry, e))

    def _cursor(self):
        try:
            with open(self.state_file, encoding="utf-8") as f:
                return int(json.load(f).get("after") or 0)
        except (OSError, ValueError, TypeError):
            return None

    def _save(self, after):
        tmp = self.state_file + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump({"after": after}, f)
        os.replace(tmp, self.state_file)

    def out(self, text, kind="info"):
        """플롭에도 같은 글을 보낸다. 됐으면 True."""
        if not self._ok() or not str(text or "").strip():
            return False
        try:
            post(str(text).strip(), kind=kind)
            return True
        except (urllib.error.URLError, RuntimeError, OSError, ValueError) as e:
            self._fail("보내기", e)
            return False

    def pull(self):
        """플롭에서 사용자가 이 에이전트에게 쓴 새 말들의 글 목록. 기다리지 않는다."""
        if not self._ok():
            return []
        try:
            after = self._cursor()
            if after is None:  # 처음: 지금까지 쌓인 것은 건너뛰고 지금부터 받는다
                after = 0
                while True:
                    old = api("/agent/inbox?agent=%s&after=%d&wait=0" % (AGENT, after), http_timeout=10).get("msgs") or []
                    if not old:
                        break
                    after = max(int(m["id"]) for m in old)
                self._save(after)
                return []
            r = api("/agent/inbox?agent=%s&after=%d&wait=0" % (AGENT, after), http_timeout=10)
            msgs = r.get("msgs") or []
            if msgs:
                self._save(max(int(m["id"]) for m in msgs))
            return [m["text"] for m in msgs if m.get("text")]
        except (urllib.error.URLError, RuntimeError, OSError, ValueError, KeyError, TypeError) as e:
            self._fail("받기", e)
            return []

    def poll(self, fetch, offset, timeout, make):
        """예전 통로의 fetch(offset, 초) 를 step 초씩 끊어 기다리면서 그 사이사이 플롭을 본다.
        플롭에서 온 말은 make(글, offset) 으로 예전 통로의 모양으로 바꿔 돌려준다."""
        end = time.time() + max(0, timeout)
        while True:
            texts = self.pull()
            if texts:
                return [make(t, offset) for t in texts]
            left = end - time.time()
            wait = int(-(-max(0, min(self.step if self._ok() else left, left)) // 1))  # 올림: 0초로 헛돌지 않게
            got = fetch(offset, wait)
            if got or time.time() >= end:
                return got

    def typing(self, on):
        if self._ok():
            with contextlib.suppress(Exception):
                api("/agent/typing", {"agent": AGENT, "on": bool(on)}, http_timeout=5)


def main(argv):
    if len(argv) >= 2 and argv[0] == "send":
        return 0 if send(" ".join(argv[1:])) else 1
    if len(argv) >= 2 and argv[0] == "ask":
        ans = ask(argv[1], options=argv[2:] or None)
        if ans is None:
            return 1
        print(ans)
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
