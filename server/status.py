#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭 밖에서 보는 현황 (v1.7).

- text(): 지금 하는 일, 기다리는 일, 확인 카드, 끝낸 일, 사용량을 사람이 읽는 글로 만든다. GET /status.txt 가 이것을 준다.
- Writer: 같은 글을 작업실의 파일(기본 `플롭-현황.md`)에 적어 둔다. 플롭 화면을 열지 않아도, 다른 AI(Claude 앱의 대화 등)가
  이 파일만 읽으면 진행 상황을 안다. 플롭 자체에 대한 의견은 `플롭-피드백.md` 에 모은다.
받은 글의 원문과 결과물 내용은 적지 않는다(제목과 요약 한 줄까지만).
"""
from __future__ import annotations
import oops  # c1-1210
import os, threading, time

import config

STEPS = ["받음", "정리", "작업", "검토", "끝"]


def _ago(sec):
    sec = max(0, int(sec))
    if sec < 90:
        return "방금"
    if sec < 5400:
        return "%d분째" % (sec // 60)
    return "%d시간 %d분째" % (sec // 3600, sec % 3600 // 60)


def _one(s, n):
    s = " ".join(str(s or "").split())
    return s if len(s) <= n else s[:n - 1] + "…"


def text(store, with_time=True):
    st = store.state()
    now = time.time()
    run = {r["id"]: dict(r) for r in store.q("SELECT id, status, started FROM jobs WHERE status IN ('running','queued','planning','failed')")}
    doing, waiting, stopped = [], [], []
    for j in st["jobs"]:
        r = run.get(j["id"])
        if not r:
            continue
        if j.get("failed"):
            stopped.append("- %s (멈춤: %s)" % (_one(j["title"], 40), _one(j.get("error"), 80)))
        elif r["status"] == "running":
            cur = next((p.get("t") for p in j.get("plan") or [] if p.get("s") == "c"), None)
            bits = [STEPS[min(j["step"], 4)]]
            if j.get("engine"):
                bits.append(j["engine"])
            if r.get("started"):
                bits.append(_ago(now - r["started"]))
            line = "- %s [%s]" % (_one(j["title"], 40), ", ".join(bits))
            if j.get("waiting"):
                line += " 내 확인을 기다리는 중"
            elif cur:
                line += " 지금: " + _one(cur, 30)
            doing.append(line)
        else:
            why = (" (%s)" % j["wait_why"]) if j.get("wait_why") else ""
            waiting.append("- %s%s" % (_one(j["title"], 40), why))
    out = ["plop 현황" + (time.strftime(" (%Y-%m-%d %H:%M)") if with_time else "")]
    if st.get("worker") == "paused":
        out.append("일 처리를 잠시 멈춰 둔 상태입니다.")
    if (st.get("ram") or {}).get("text"):
        out.append(st["ram"]["text"])   # 램이 모자라 새 일을 늦추는 중 (v1.11.4)
    out.append("")
    out.append("지금 하는 일 %d개" % len(doing))
    out += doing
    if waiting:
        out += ["", "차례를 기다리는 일 %d개" % len(waiting)] + waiting[:15]
    if stopped:
        out += ["", "멈춘 일 %d개" % len(stopped)] + stopped[:10]
    if st["asks"]:
        out += ["", "내 확인을 기다리는 카드 %d개" % len(st["asks"])]
        out += ["- %s: %s" % (_one(a["title"], 40), _one(a["what"], 100)) for a in st["asks"][:10]]
    asking = sum(a.get("waiting") or 0 for a in st.get("agents") or [])
    if asking:
        out += ["", "에이전트가 답을 기다리는 물음 %d개" % asking]
    mine = [m for m in st.get("mine") or [] if not m.get("done")]
    if mine:
        out += ["", "확인할 것 %d개" % len(mine)] + ["- " + _one(m["title"], 60) for m in mine[:10]]
    today = time.strftime("%Y-%m-%d")
    done, counts = [], {}
    for d in st["done"]:
        if d.get("day") != today:
            continue
        jid = d.get("id")
        if not jid or jid not in counts:
            done.append(d)
        if jid:
            counts[jid] = counts.get(jid, 0) + 1
    out += ["", "오늘 끝난 일 %d개" % len(done)]
    for d in done[:12]:
        line = "- %s %s" % (d["at"], _one(d["title"], 40))
        if counts.get(d.get("id"), 0) > 1:
            line += " (이전 결과 %d건)" % (counts[d["id"]] - 1)
        if d.get("summary"):
            line += ": " + _one(d["summary"], 100)
        if d.get("path"):
            line += " (%s)" % d["path"]
        out.append(line)
    u = st.get("usage") or {}
    pct = lambda v: ("%s%%" % v) if v is not None else "모름"
    out += ["", "사용량: 5시간 %s, 이번 주 %s" % (pct(u.get("five")), pct(u.get("week")))]
    try:   # 이 컴퓨터에 열려 있는 AI 세션 (v1.12)
        import sessions
        out += ["", sessions.text(limit=10)]
    except Exception as _oops_e:
        oops.note(_oops_e)
    fb = [f for f in st.get("feedback") or [] if f["status"] == "new"]
    if fb:
        out.append("아직 읽어 가지 않은 plop 피드백 %d개" % len(fb))
    return "\n".join(out) + "\n"


def feedback_text(store):
    items = store.feedback_list(days=30, limit=200)
    names = {"new": "새로 들어옴", "taken": "가져가서 고치는 중", "done": "끝남"}
    out = ["# plop 피드백", "", "plop 안에서 plop 자체(화면, 앱, 기능)에 대해 남긴 말을 모은 곳입니다. plop 을 만드는 쪽에서 읽어 갑니다.", ""]
    for key in ("new", "taken", "done"):
        rows = [f for f in items if f["status"] == key]
        if not rows:
            continue
        out.append("## %s (%d개)" % (names[key], len(rows)))
        out.append("")
        for f in rows:
            out.append("- [%d] %s %s: %s" % (f["id"], f["day"], f["at"], " ".join(f["text"].split())))
            if f.get("note"):
                out.append("  - 답: " + " ".join(f["note"].split()))
        out.append("")
    if len(out) == 4:
        out.append("아직 없습니다.")
    return "\n".join(out).rstrip() + "\n"


class Writer:
    """상태가 바뀌면 조금 뒤에 현황 파일과 피드백 파일을 고쳐 적는다. 내용이 같으면 쓰지 않는다."""

    def __init__(self, store, every=10):
        self.store, self.every = store, every
        self.dirty = threading.Event()
        self.last = {}
        store.listeners.append(self.dirty.set)

    def start(self):
        self.dirty.set()
        threading.Thread(target=self._loop, daemon=True).start()

    def _path(self, key, default):
        name = config.get().get(key, default)
        if not name:
            return None
        if os.path.isabs(os.path.expanduser(name)):
            return os.path.expanduser(name)
        return os.path.join(config.work_dir(), config.workshop(), name)

    def _put(self, path, body, stamp=""):
        if not path or self.last.get(path) == body:
            return
        try:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as f:
                f.write(body + stamp)
            self.last[path] = body
        except OSError:
            pass

    def once(self):
        self._put(self._path("status_file", "플롭-현황.md"), text(self.store, with_time=False),
                  "\n(%s 에 적음. 더 새로운 것은 plop 서버의 /status.txt)\n" % time.strftime("%Y-%m-%d %H:%M"))
        self._put(self._path("feedback_file", "플롭-피드백.md"), feedback_text(self.store))

    def _loop(self):
        while True:
            self.dirty.wait(300)  # 바뀐 것이 없어도 5분마다 한 번 (걸린 시간 표시가 바뀜)
            self.dirty.clear()
            try:
                self.once()
            except Exception as _oops_e:
                oops.note(_oops_e)
            time.sleep(self.every)
