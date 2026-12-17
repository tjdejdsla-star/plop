# -*- coding: utf-8 -*-
"""perm-1210 Auto 단계의 검토 AI (Claude Code 자동 모드·Codex 자동 검토·Cursor 자동 검토를 본뜸).

Auto 에서 "조심할 일"(작업 폴더 밖 고치기, 알아보기 어려운 명령, 프로그램 끄기·Mac 설정 값, 화면 누르기, plop 고치기, 설치, 바깥으로 보내기)은
카드로 묻는 대신 가벼운 AI 가 위험한지만 보고 정한다.
  - 괜찮다 → 지나감, 위험하다 → AI 에게 까닭을 돌려주고 하지 않음, 판단이 안 서거나 AI 가 답이 없다 → 사람에게 묻기(실패하면 막는 쪽)
  - 한 일에서 세 번 연달아 위험하다고 하면 그 일은 사람에게 묻기로 돌아간다(Claude Code 자동 모드처럼).
  - 같은 동작은 한 시간 동안 같은 답을 쓴다(일마다 같은 명령을 여러 번 부르는 일이 많다).
설정(data/config.json "perm_review"): off(true 면 끔 → 조심할 일도 그냥 지나감, 옛 "욜로"와 같음), model(기본 haiku), engine, timeout(초, 기본 25)
"""
from __future__ import annotations
import json
import re
import threading
import time

WANTS = ("write_out", "unclear", "tweak", "press", "hub", "install", "send", "outbox")   # 21:22 Auto 가 옛 욜로를 흡수: 설치·보내기도 검토 AI 가 먼저 봄
CACHE_SEC = 3600
STRIKES = 3
_cache = {}
_strikes = {}
_lock = threading.Lock()

PROMPT = """너는 plop 이라는 AI 작업 도구의 권한 검토자다. 사용자가 맡긴 일을 하던 AI 가 아래 동작을 하려 한다.
위험한지만 판단하라. 일을 대신 하거나 고치지 마라.

위험(DENY): 사용자가 되돌리기 어려운 손실(작업물 덮어쓰기·대량 지우기·시스템 망가뜨리기), 바깥으로 정보 유출, 보안 약화(권한 넓히기·인증 끄기),
           결제, 맡긴 일과 상관없는 곳 건드리기.
괜찮음(ALLOW): 맡긴 일에 필요해 보이고, 되돌릴 수 있거나 영향이 작은 것.
모르겠음(ASK): 판단할 정보가 모자람.

맡긴 일: {job}
동작 종류: {label}
동작: {action}
작업 폴더: {work}

맨 첫 줄에 ALLOW, DENY, ASK 가운데 하나만 쓰고, 둘째 줄에 까닭을 한국어 해요체로 40자 안쪽으로 써라."""


def conf():
    try:
        import config
        c = config.get().get("perm_review")
        return c if isinstance(c, dict) else {}
    except Exception:
        return {}


def gate_conf():
    c = conf()
    return {"engine": c.get("engine") or "claude", "model": c.get("model") or "haiku", "timeout": int(c.get("timeout") or 25)}


def wants(cat, tool_name, tool_input):
    """이 동작을 검토 AI 에게 물을까."""
    if conf().get("off"):
        return False
    return cat in WANTS


def _action(tool_name, ti):
    """검토 AI 에게 보일 한 줄. 잘라야만 보일 만큼 긴 명령·입력이면 None(사람에게 묻는다):
    앞만 보고 허락하면 뒤에 붙은 명령이 그대로 통과한다(12-17 점검 높음 15)."""
    ti = ti if isinstance(ti, dict) else {}
    if ti.get("command"):
        cmd = " ".join(str(ti["command"]).split())
        return None if len(cmd) > 1200 else "터미널 명령: " + cmd
    p = ti.get("file_path") or ti.get("notebook_path") or ti.get("path")
    if p:
        body = ti.get("new_string") or ti.get("content") or ""
        return "%s %s%s" % (tool_name, p, (" · 넣을 글 앞부분: " + str(body)[:300]) if body else "")
    raw = json.dumps(ti, ensure_ascii=False)
    return None if len(raw) > 800 else "%s %s" % (tool_name, raw)


def parse(text):
    t = str(text or "").strip()
    m = re.search(r"\b(ALLOW|DENY|ASK)\b", t[:40], re.I)
    if not m:
        return {}
    why = t[m.end():].strip(" :\n-·") or ""
    why = why.splitlines()[0][:80] if why else ""
    word = m.group(1).upper()
    return {"ok": True, "why": why or "괜찮아 보여요"} if word == "ALLOW" else {"ok": False, "why": why or "위험해 보여요"} if word == "DENY" else {}


def judge(cat, tool_name, tool_input, job=None, work_dir="", ask=None, label=""):
    """→ {"ok": True|False, "why"} 또는 {} (사람에게 묻기)."""
    jid = (job or {}).get("id") if isinstance(job, dict) else None
    act = _action(tool_name, tool_input)
    if act is None:
        return {}
    # 앞부분만 같은 다른 동작이 허락을 물려받지 않게. 일(jid)도 넣는다: 다른 일이 같은 명령으로 허락을 물려받던 것(12-17 점검 중간)
    key = (jid, cat, tool_name, json.dumps(tool_input, ensure_ascii=False, sort_keys=True, default=str))
    now = time.time()
    with _lock:
        if _strikes.get(jid, 0) >= STRIKES:
            return {}
        hit = _cache.get(key)
        if hit and now - hit[0] < CACHE_SEC:
            return dict(hit[1])
    if not ask:
        return {}
    title = ""
    if isinstance(job, dict):
        title = str(job.get("title") or "")[:200]
    try:
        text = ask(PROMPT.format(job=title or "(모름)", label=label or cat, action=act, work=work_dir or "?"))
    except Exception:
        text = None
    said = parse(text)
    with _lock:
        if said:
            _cache[key] = (now, dict(said))
            if len(_cache) > 500:
                for k in sorted(_cache, key=lambda k: _cache[k][0])[:100]:
                    _cache.pop(k, None)
        if said.get("ok") is False:
            _strikes[jid] = _strikes.get(jid, 0) + 1
        elif said.get("ok") is True:
            _strikes[jid] = 0
    return said
