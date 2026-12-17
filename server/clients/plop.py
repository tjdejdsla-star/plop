# -*- coding: utf-8 -*-
"""plop 을 다른 프로그램에서 부르는 작은 꾸러미 (b3c-1211, 대조 152·153). 표준 라이브러리만 쓴다. 파이썬 3.8+.

    import plop
    p = plop.Plop()                         # 주소: PLOP_URL > HUB_URL > http://127.0.0.1:8787 · 키: PLOP_KEY > HUB_KEY
    jid = p.submit("안내문 초안 써 줘")     # → 일 번호 (대화로만 받았으면 None)
    job = p.wait(jid, timeout=900)          # 끝날 때까지(끝남·실패·취소·내 답 기다림)
    print(p.result(jid)["text"])            # 결과 글
    for line in p.follow(jid):              # 일이 하는 말(로그)을 줄마다, 끝나면 멈춤
        print(line)

이 Mac 안에서 부르면 키가 필요 없다. 이 파일 하나만 복사해서 쓰면 된다.
"""
import json
import os
import time
import urllib.error
import urllib.parse
import urllib.request

END = ("done", "failed", "canceled")


class PlopError(Exception):
    def __init__(self, msg, status=None, data=None):
        Exception.__init__(self, msg)
        self.status, self.data = status, data or {}


class Plop:
    def __init__(self, url=None, key=None, timeout=30):
        self.url = (url or os.environ.get("PLOP_URL") or os.environ.get("HUB_URL") or "http://127.0.0.1:8787").rstrip("/")
        self.key = key or os.environ.get("PLOP_KEY") or os.environ.get("HUB_KEY") or ""
        self.timeout = timeout
        self.last = None

    def call(self, method, path, body=None, timeout=None):
        headers = {"Accept": "application/json"}
        data = None
        if method != "GET":
            headers["Content-Type"] = "application/json"
            data = json.dumps(body or {}, ensure_ascii=False).encode("utf-8")
        if self.key:
            headers["X-Hub-Key"] = self.key
        req = urllib.request.Request(self.url + path, data=data, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=timeout or self.timeout) as r:
                raw, code = r.read(), r.status
        except urllib.error.HTTPError as e:
            raw, code = e.read(), e.code
        except (urllib.error.URLError, OSError) as e:
            raise PlopError("plop 에 닿지 않아요(%s): %s" % (self.url, e))
        try:
            d = json.loads(raw.decode("utf-8") or "{}")
        except ValueError:
            d = {"error": raw.decode("utf-8", "replace")[:200]}
        if code != 200:
            raise PlopError((d.get("error") if isinstance(d, dict) else None) or "plop 이 %d 로 답했어요." % code, code, d)
        return d

    # ---- 맡기기
    def submit(self, text, thread=None, engine=None):
        """말 하나를 맡긴다. → 첫 일 번호(여럿이면 self.last["jobs"] 에 모두). 대화로만 받았으면 None."""
        body = {"text": str(text), "mode": "task", "from": "hub"}
        if thread:
            body["thread"] = int(thread)
        if engine:
            body["engine"] = engine
        out = self.call("POST", "/capture", body)
        ids = [x["id"] for x in out.get("parts") or [] if isinstance(x, dict) and isinstance(x.get("id"), int)]
        q = out.get("quick") if isinstance(out.get("quick"), dict) else {}
        if isinstance(q.get("job"), int):
            ids.append(q["job"])
        out["jobs"] = ids
        self.last = out
        return ids[0] if ids else None

    def job(self, jid, wait=0):
        return self.call("GET", "/jobs/%d%s" % (int(jid), "?wait=%d" % wait if wait else ""), timeout=wait + 30)["job"]

    # ---- 기다리기
    def wait(self, jid, timeout=None, step=110):
        """끝남·실패·취소가 되거나 내 답을 기다리면 그 일을 돌려준다. timeout 초가 지나면 TimeoutError."""
        end = time.time() + timeout if timeout else None
        while True:
            left = step if end is None else max(1, min(step, int(end - time.time())))
            j = self.job(jid, wait=left)
            if j.get("status") in END or j.get("need"):
                return j
            if end is not None and time.time() >= end:
                raise TimeoutError("%d번이 아직 %s 이에요." % (int(jid), j.get("status")))

    # ---- 결과
    def result(self, jid):
        j = self.job(jid)
        return {"id": j["id"], "status": j.get("status"), "title": j.get("title") or "", "summary": j.get("summary") or "",
                "text": j.get("result_text") or "", "path": j.get("path") or "", "error": j.get("error") or ""}

    # ---- 따라 보기
    def follow(self, jid, filt="", wait=25):
        """일이 하는 말을 줄마다 내놓는다. 일이 끝나고 남은 줄이 없으면 멈춘다."""
        start = 0
        while True:
            q = urllib.parse.urlencode({"from": start, "wait": wait, "filter": filt})
            d = self.call("GET", "/jobs/%d/log?%s" % (int(jid), q), timeout=wait + 30)
            for line in d.get("lines") or []:
                yield line
            start = d.get("next", start)
            if not d.get("lines") and not d.get("alive"):
                st = self.job(jid).get("status")
                if st in END or not d.get("exists", True):
                    return
