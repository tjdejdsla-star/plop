# -*- coding: utf-8 -*-
"""엔진(AI) 부품의 공통 약속.

플롭은 엔진에게 세 가지 역할만 시킨다.
  plan  받은 글을 일 단위로 나누기      (도구 없음, 한 번에 답)
  talk  물음에 바로 답하기              (읽기 도구만, 글자가 늘어나며 옴)
  work  맡은 일을 끝까지 하기           (모든 도구, 허락이 필요하면 플롭 카드로 물음)

엔진은 `start(req)` 로 실행 하나(Run)를 돌려주고, Run.events() 는 아래 모양의 사건을 차례로 낸다.
  {"t": "session", "id": "..."}            이어 하기에 쓸 대화 번호
  {"t": "delta", "text": "..."}            답의 다음 조각 (talk 용)
  {"t": "gap"}                             도구를 쓴 뒤 새 말이 시작됨
  {"t": "text", "text": "..."}             말 한 덩어리 (진행 표시 [단계 N] 을 찾는 데 씀)
  {"t": "tool", "name": "...", "input": {}} 도구를 부름
  {"t": "tool_result", "text": "..."}      도구 결과 (macOS 가 막았는지 볼 때 씀)
  {"t": "limit", "raw": {...}}             한도 안내 (Claude 의 rate_limit_event)
  {"t": "log", "line": "..."}              기록용 한 줄 (내용 없이 종류만)
  {"t": "beat"}                            아직 하는 중이라는 기척 (생각하는 중 등, 보일 내용은 없음)
  {"t": "result", "ok": bool, "text": "...", "usage": {...}, "fail": None|"limit"|"login"|"timeout"|"down"|"other",
   "subtype": "...", "stderr": "..."}       마지막에 꼭 한 번

새 엔진을 더하려면 Engine 을 이어받아 available() 과 start() 를 만들고 engines/__init__.py 의 TYPES 에 한 줄 더한다.
"""
from __future__ import annotations
import json, os, re, socket, threading, time, urllib.request, urllib.error
from contextlib import suppress

import config
import oops

LIMIT_PAT = re.compile(r"usage limit|rate limit|limit reached|hit your [\w\- ]*limit|5-hour limit|weekly limit|out of (extra )?usage|overloaded|quota|RESOURCE_EXHAUSTED|too many requests|\b429\b", re.I)
# credit-1210 종량제 열쇠(Claude API)의 충전 잔액이 바닥난 경우. 12-07~10 일 5개가 "Credit balance is too low" 를 받고도
# 종류를 몰라 "(success)" 로 멈췄고, 다시 하기를 눌러도 같은 AI 로만 돌아갔다. 한도처럼 쉬게 하고 다른 AI 로 넘긴다.
BILLING_PAT = re.compile(r"credit balance is too low|insufficient (?:credit|balance|funds)|purchase (?:more )?credits|add (?:more )?credits"
                         r"|payment required|billing (?:issue|error|problem)|\b402\b", re.I)
BILLING_PAUSE = 6 * 3600   # 잔액이 없으면 6시간 쉬었다가 한 번 다시 해 본다(그사이 채웠을 수 있음)


def billing(blob):
    """오류 글이 충전 잔액 부족인가."""
    return bool(BILLING_PAT.search(blob or ""))


LOGIN_PAT = re.compile(r"/login|not logged in|invalid api key|authentication|OAuth token|unauthorized|sign in|UNAUTHENTICATED|\b401\b", re.I)


def classify(blob):
    """오류 글에서 종류를 짐작한다."""
    if LIMIT_PAT.search(blob or ""):
        return "limit"
    if LOGIN_PAT.search(blob or ""):
        return "login"
    return "other"


# ---- 한도 안내가 '정상 답'으로 올 때 (plopfix-336)
# 2026-12-02 21시 Gemini 가 "⚠ Individual quota reached. … Resets in 1h13m29s." 를 답으로 내고 정상 종료해, 일 11개가 빈 결과로 끝남 처리됐다.
# LIMIT_PAT 보다 좁다: 정상 답 속의 "quota", "429" 같은 낱말에 걸리지 않게 안내문 꼴만 본다.
NOTICE_PAT = re.compile(r"quota (reached|exceeded|exhausted)|usage limit|rate limit (reached|exceeded)|limit reached|hit your [\w\- ]*limit"
                        r"|out of (extra )?usage|RESOURCE_EXHAUSTED|too many requests", re.I)
_RESET_IN = re.compile(r"(?:resets?|try again|retry|available)(?: again)? (?:in|after) ((?:\s*\d+\s*(?:days?|hours?|hrs?|minutes?|mins?|seconds?|secs?|[dhms])(?![a-z]),?(?: and)?)+)", re.I)
_UNIT = {"d": 86400, "h": 3600, "m": 60, "s": 1}


def limit_notice(text):
    """끝남으로 온 답이 사실은 한도 안내뿐인가. 끝맺는 요약이 없고, 마지막 줄이 한글 없는 짧은 한도 안내문일 때만 True.
    (플롭의 답은 한국어이고 끝에 '요약:' 이 붙으므로, 한도를 설명하는 정상 답은 걸리지 않는다.)"""
    text = text or ""
    if re.search(r"^\s*요약\s*[:：]", text, re.M):
        return False
    lines = [l.strip() for l in text.splitlines() if l.strip()]
    last = lines[-1] if lines else ""
    return bool(last) and len(last) <= 300 and not re.search(r"[가-힣]", last) and bool(NOTICE_PAT.search(last))


def reset_in(text):
    """한도 안내문에 적힌 '풀릴 때까지' 를 초로 ("Resets in 1h13m29s" → 4409). 적혀 있지 않으면 None."""
    m = _RESET_IN.search(text or "")
    if not m:
        return None
    sec = sum(int(n) * _UNIT[u[0].lower()] for n, u in re.findall(r"(\d+)\s*([a-zA-Z]+)", m.group(1)))
    return sec if 0 < sec <= 8 * 86400 else None


def settle(res):
    """끝남(ok)으로 온 결과가 한도 안내뿐이면 한도 멈춤으로 바꾼다. 엔진이 결과를 내기 직전에 부른다."""
    txt = str(res.get("text") or "")
    if billing(txt) and (not res.get("ok") or (len(txt) <= 300 and not re.search(r"[가-힣]", txt))):   # credit-1210
        res.update(ok=False, fail="limit", subtype="billing")
    elif res.get("ok") and limit_notice(res.get("text")):
        res.update(ok=False, fail="limit", subtype="limit_notice")
    elif res.get("ok") and not str(res.get("text") or "").strip():   # handoff-1203 빈 결과는 끝남이 아니다 (다음 AI 로 넘긴다)
        res.update(ok=False, fail="down", subtype="empty", mute=True)
    elif res.get("ok") and not re.search(r"[가-힣]", txt) and all(l.startswith("⚠ ") for l in txt.split("\n") if l.strip()):   # Gemini 는 시작하지 못한 까닭도 답으로 내고 정상 종료한다
        res.update(ok=False, fail=classify(txt), subtype="notice")
    return res


def empty_usage():
    return {"input_tokens": 0, "output_tokens": 0, "cache_read": 0, "cache_write": 0, "cost": 0, "duration_ms": 0, "turns": 0}


class Req:
    """실행 하나의 주문서."""

    def __init__(self, role, prompt, system="", model="", cwd=None, resume=None, tools="none", stream=False,
                 timeout=180, job_id=None, plop_url=None, data_dir=None, here=None, light=False, allow=None, effort=""):
        self.effort = effort or ""   # v1.15.1 생각하는 노력(low·medium·high·xhigh). 받을 수 있는 엔진만 쓴다
        self.allow = list(allow or [])  # v1.13 바깥 연결: 읽기 도구에 더해 열어 줄 연결 도구 이름들
        self.light = light   # v1.12 가벼운 일: 엔진이 할 수 있으면 시작을 가볍게 한다 (딸린 도구를 덜 읽기)
        self.role, self.prompt, self.system, self.model = role, prompt, system, model
        self.cwd, self.resume, self.tools, self.stream = cwd, resume, tools, stream
        self.timeout, self.job_id, self.plop_url, self.data_dir, self.here = timeout, job_id, plop_url, data_dir, here
        self.waited = None   # 함수(시각) → 그 뒤로 확인 카드의 답을 기다린 초. 시간 한도에서 뺀다 (Deadline)
        self.plain = False   # 끝맺는 칸(결과 틀)을 붙이지 않는다: 완주의 중간 차례
        self.most, self.tag = 0, ""   # 검토할 기준의 수, 한 일에서 함께 도는 실행마다 따로인 이름(파일 이름 끝)


class Deadline:
    """실행의 시간 한도. 확인 카드의 답을 기다린 시간은 빼고 센다. 다 되면 kill() 을 부르고 out 이 참이 된다."""
    WAIT_MOST = 12 * 3600   # 답을 기다린 시간을 빼 주는 끝

    def __init__(self, req, kill, started=None):
        self.req, self.kill, self.started = req, kill, started or time.time()
        self.out = self.over = False
        self._lock = threading.Lock()
        self._arm(self.left())

    def left(self):
        waited = 0
        with oops.quiet():
            if self.req.waited:
                waited = min(self.WAIT_MOST, float(self.req.waited(self.started)))
        return self.started + self.req.timeout + waited - time.time()

    def _arm(self, sec):
        with self._lock:
            if not self.over:
                self.timer = threading.Timer(max(1.0, sec), self._ring)
                self.timer.daemon = True
                self.timer.start()

    def _ring(self):
        left = self.left()
        if left > 1:
            self._arm(left)
        elif not self.over:
            self.out = True
            self.kill()

    def cancel(self):
        with self._lock:
            self.over = True
            self.timer.cancel()


class Run:
    def events(self):
        raise NotImplementedError

    def kill(self):
        pass


class Engine:
    type = ""
    label = "AI"            # 화면에 보이는 이름
    auth = "subscription"   # subscription(구독 로그인) | key(종량제 열쇠) | local(내 컴퓨터)
    login_hint = ""         # 로그인이 풀렸을 때 사용자에게 줄 말
    nudge = True            # 일을 끝맺는 말 없이 멈추면 한 번 더 물을지
    keeps_warm = False      # 켜 둔 채 한 차례씩 물을 수 있는가 (engines/warm.py)
    folds = False           # 긴 대화를 스스로 간추리며 잇고 모델이 바뀌어도 잇는가. 그러면 이어 하기에서 앞 대화를 버리지 않는다
    system_sticks = False   # 지시문을 글 앞에 붙여 보내 대화에 남는가. 그러면 이어 말할 때 다시 붙이지 않는다 (fast5-1223)

    host = ""              # 이 AI 가 닿아야 하는 서버. 비워 두면 인터넷이 끊겼는지 보지 않는다

    def __init__(self, name, conf):
        self.name = name
        self.conf = conf or {}
        if self.conf.get("label"):
            self.label = str(self.conf["label"])

    def available(self):
        return False

    def offline(self):
        """인터넷이 끊겨 닿을 수 없는가. AI 프로그램들은 끊겨도 말없이 몇 분씩 다시 해 본다. 프록시나 다른 주소를 거치면 알 수 없으니 아니라고 본다."""
        env = {**os.environ, **config.extra_env(self.conf)}
        if not self.host or urllib.request.getproxies() or any(k.upper().endswith(("_BASE_URL", "_PROXY")) for k in env):
            return False
        for _ in range(2):   # 잠깐 막힌 것을 끊긴 것으로 보면 멀쩡히 찾아보던 답을 멈추게 되니 한 번 더 본다
            with suppress(OSError):
                socket.create_connection((self.host, 443), timeout=4).close()
                return False
            time.sleep(0.5)
        return True

    def where(self):
        """실행 파일 위치나 주소 (상태 화면용)."""
        return None

    def models(self):
        return []

    def start(self, req):
        raise NotImplementedError

    def info(self):
        return {"name": self.name, "type": self.type, "label": self.label, "auth": self.auth,
                "ok": bool(self.available()), "where": self.where()}


def ask_plop(plop_url, job_id, tool_name, tool_input, poll=25, cwd=None):
    """플롭에 허락을 구하고 ("allow"|"deny", 말) 을 돌려준다. approve.py 와 같은 길을 쓴다. cwd: 명령이 도는 자리(알 때만)."""
    def call(path, body=None, timeout=40):
        data = json.dumps(body).encode("utf-8") if body is not None else None
        req = urllib.request.Request(plop_url.rstrip("/") + path, data=data, method="POST" if data is not None else "GET",
                                     headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return json.loads(r.read().decode("utf-8"))
    try:
        made = call("/internal/asks", {"job_id": job_id, "tool_name": tool_name, "tool_input": tool_input, **({"cwd": cwd} if cwd else {})})
        aid = made["id"]
        a = made if made.get("status") in ("allowed", "denied") else None  # 묻지 않고 바로 정해진 것
        while True:
            if a is None:
                try:
                    a = call("/internal/asks/%s?wait=%d" % (aid, poll), timeout=poll + 15)
                except (urllib.error.URLError, OSError):
                    time.sleep(3)
                    continue
            st = a.get("status")
            if st == "allowed":
                return "allow", ""
            if st == "denied":
                if a.get("message"):  # 설정에서 금지한 종류
                    return "deny", a["message"]
                return "deny", "사용자가 plop 에서 거절했습니다. 이 동작은 하지 말고 다른 방법으로 이어가거나 못 한 부분을 요약에 적으세요." + ((" 사용자의 말: " + a["note"]) if a.get("note") else "")
            if st == "expired":
                return "deny", ("기다리는 시간 안에 답이 없어 이번에는 하지 않기로 했습니다. 이 동작 없이 할 수 있는 데까지 끝내고, "
                                "이 동작이 꼭 있어야 하는 부분만 요약에 \"확인이 필요해 하지 못한 것\"으로 한 줄 적으세요. 사용자가 할 일로 넘기지는 마세요.")
            a = None
    except Exception as e:
        return "deny", "plop 에 물어볼 수 없어 거절로 처리했습니다 (%s)." % type(e).__name__
