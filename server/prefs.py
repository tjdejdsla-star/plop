# -*- coding: utf-8 -*-
"""설정 더하기 (set2-1211, 대조 2차 766·814·815·822·838).

- 766 설정 찾기: GET /settings/find?q= → 설정 장 목록. 작성칸에 "알림 소리 바꿔 줘"·"plop 설정에서 언어"처럼 쓰면
      일을 만들지 않고 그 장을 열라고 답한다(capture 답의 open: "settings:<장>"). 설정 이름이 글에 그대로 있거나
      '설정'·'plop' 이 함께 있을 때만(앱을 만드는 부탁의 "다크 모드 켜 줘" 같은 말을 가로채지 않게).
- 798 AI 가 쓰는 기술 켜고 끄기는 extend 가 이미 함(POST /extend/<id> → job_kit.skip) — 여기서 안 함
- 814 회사 망 프록시: 켤 때 Mac 시스템 프록시(scutil --proxy)를 읽어 AI 프로그램이 따르게 HTTPS_PROXY 를 둔다.
      안 되면 GET/POST /settings/proxy {proxy: "http://주소:포트" | null}
- 815 기본 작업 폴더: GET/POST /settings/workdir {path} → 설정 work_dir (다시 켜면 반영)
- 822 디스크가 거의 차면: 문제 줄(state.problems, kind data) 하나, 6시간에 한 번 오래된 일자리만 치움(가지는 남김)
- 838 바깥 서비스 연결: GET /connectors 항목에 connect_url(폰·웹에서 바로 여는 연결 화면)
끄기: config "prefs": {"off": true}
"""
from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import threading
import time

import oops
import plain
import config, connectors, hooks, route

SRV = None
_S = {"proxy_set": False, "disk_at": 0.0, "disk_freed": 0}
PROXY_KEY = "prefs_proxy"
CONNECT_URL = "https://claude.ai/settings/connectors"

# 766 설정 장: (id, 장, 이름, 찾는 말)
SETTINGS = [
    ("notify.sound", "notify", "알림 소리", "알림 소리 소리 벨 진동"),
    ("notify.quiet", "notify", "조용한 시간", "조용한 시간 방해 금지 밤 알림 끄기"),
    ("notify.when", "notify", "알림 받을 때", "알림 언제 끝남 실패 확인할 것 푸시"),
    ("perm.level", "perm", "권한 단계", "권한 단계 basic manual auto super 허락 허용"),
    ("ai.order", "ai", "맡길 AI", "맡길 ai 모델 claude gemini codex 순서 엔진"),
    ("ai.accounts", "ai", "AI 계정", "계정 로그인 claude 계정 바꾸기 전환"),
    ("usage.read", "usage", "사용량", "사용량 한도 읽기 잔액 크레딧 돈"),
    ("mac.workdir", "mac", "기본 작업 폴더", "기본 폴더 작업 폴더 work 폴더"),
    ("mac.awake", "mac", "Mac 깨어 있기", "잠자기 깨어 있기 절전 sleep"),
    ("mac.devices", "mac", "연결된 기기", "기기 폰 연결 짝 끊기 아이폰"),
    ("mac.proxy", "mac", "프록시", "프록시 proxy 회사 망 네트워크"),
    ("keys", "keys", "키 보관소", "키 api 키 열쇠 보관소 비밀"),
    ("addons", "addons", "내 기능", "내 기능 애드온 에이전트 기능 붙이기"),
    ("addons.skills", "addons", "AI 기술", "기술 스킬 skill 플러그인 꾸러미"),
    ("signals", "signals", "지켜보기", "지켜보기 바깥 신호 서버 멈춤 웹훅 github 깃허브 알림 받기"),
    ("schedule", "schedule", "자동화", "자동화 예약 되풀이 반복"),
    ("memory", "memory", "기억", "기억 메모리 나에 대해"),
    ("backup", "backup", "백업", "백업 되살리기 복원"),
    ("diag", "diag", "문제 알리기", "진단 문제 알리기 오류 보고 로그"),
    ("lang", "lang", "언어", "언어 영어 한국어 language"),
    ("connectors", "connectors", "바깥 서비스 연결", "서비스 연결 커넥터 캘린더 메일 드라이브"),
    ("update", "update", "새 판", "업데이트 새 판 버전"),
]
_ASK = re.compile(r"(바꿔|바꾸|켜|꺼(?!내)|열어|보여|어디|설정|끄고|켜고)")   # 돌려(되돌려)·꺼내 는 설정 열기가 아니다(12-17 점검 높음 22)
_NOT = re.compile(r"(만들|코드|에이전트|추가해|짜 줘|구현|앱에|화면에)")   # 무엇을 만들어 달라는 부탁은 일로


@oops.give(dict)
def conf():
    return config.part("prefs")


def _norm(s):
    return " ".join(re.sub(r"[^\w가-힣 ]", " ", str(s or "").lower()).split())


def find(q, limit=5):
    t = _norm(q)
    if not t:
        return []
    words = set(t.split())
    out = []
    for sid, page, label, said in SETTINGS:
        lab = _norm(label)
        score = 3 if lab in t else 0
        score += len(words & set(_norm(said).split()))
        if score:
            out.append({"id": sid, "page": page, "label": label, "score": score})
    out.sort(key=lambda x: -x["score"])
    return out[:limit]


_WAY = r"바꿔|바꾸|켜|꺼|끄|열어|열|보여|고쳐|어디서|어디|어떻게|설정|화면|창|페이지|있어|있지|들어가"


def plainly(text, h):
    """글이 그 설정을 열거나 바꾸자는 말뿐인가. "그 언어 어디서 배워?"는 아니다."""
    said = next((label + " " + words for sid, _, label, words in SETTINGS if sid == h["id"]), h["label"])
    words = sorted({w for w in said.split()} | {h["label"]}, key=len, reverse=True)
    return plain.only(text, "|".join(re.escape(w).replace("\\ ", r"\s*") for w in words), _WAY)


def intent(text):
    """작성칸 글이 설정을 열어 달라는 말이면 맞는 장 하나, 아니면 None."""
    t = " ".join(str(text or "").split())
    if not t or len(t) > 40 or "\n" in str(text) or not _ASK.search(t) or _NOT.search(t):
        return None
    hits = find(t, 1)
    if not hits:
        return None
    h = hits[0]
    named = _norm(h["label"]) in _norm(t)
    if named or ("설정" in t and h["score"] >= 1) or ("plop" in t.lower() and h["score"] >= 2):
        return h
    return None


# ------------------------------------------------------------ 814
def system_proxy(run=None):
    """Mac 시스템 프록시(HTTPS 먼저). 없으면 빈 글."""
    run = run or (lambda: subprocess.run(["/usr/sbin/scutil", "--proxy"], capture_output=True, text=True, timeout=5).stdout)
    try:
        out = run() or ""
    except Exception:
        return ""
    d = dict(re.findall(r"^\s*(\w+)\s*:\s*(\S+)\s*$", out, re.M))
    for k in ("HTTPS", "HTTP"):
        if d.get(k + "Enable") == "1" and d.get(k + "Proxy"):
            return "http://%s:%s" % (d[k + "Proxy"], d.get(k + "Port") or "80")
    return ""


def proxy_now(store):
    manual = (store.get(PROXY_KEY, None) or {}).get("proxy") if store else None
    return manual or system_proxy(), "manual" if manual else "system"


def apply_proxy(store, sysp=None):
    """AI 프로그램이 물려받게 HTTPS_PROXY 를 둔다. 사람이 이미 둔 것은 건드리지 않는다."""
    manual = (store.get(PROXY_KEY, None) or {}).get("proxy") if store else None
    p = manual or (sysp if sysp is not None else system_proxy())
    keys = ("HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy")
    if os.environ.get("HTTPS_PROXY") and not _S["proxy_set"]:
        return os.environ["HTTPS_PROXY"]   # 사람이 둔 것
    if p:
        for k in keys:
            os.environ[k] = p
        os.environ.setdefault("NO_PROXY", "localhost,127.0.0.1,::1")
        os.environ.setdefault("no_proxy", os.environ["NO_PROXY"])
        _S["proxy_set"] = True
    elif _S["proxy_set"]:
        for k in keys:
            os.environ.pop(k, None)
        _S["proxy_set"] = False
    return p


# ------------------------------------------------------------ 815
def workdir_set(path):
    p = os.path.realpath(os.path.expanduser(str(path or "").strip()))
    home = os.path.realpath(os.path.expanduser("~"))
    if not os.path.isdir(p):
        raise LookupError("그 폴더가 없어요.")
    if not (p == home or p.startswith(home + os.sep)):
        raise PermissionError("집 폴더 안의 폴더만 고를 수 있어요.")
    if os.path.realpath(config.DATA).startswith(p + os.sep) and p != home:
        pass   # plop 자료를 품은 폴더도 고를 수는 있음(작업실 안에 자료가 있는 옛 꼴)
    config.save({"work_dir": p})
    return {"work_dir": p, "restart": True, "say": "기본 작업 폴더를 바꿨어요. plop 을 다시 켜면 반영돼요."}


# ------------------------------------------------------------ 822
@oops.give(None, OSError)
def disk_free_gb():
    return shutil.disk_usage(os.path.expanduser("~")).free / 1e9


def disk_problems():
    """diag.EXTRA: 디스크가 거의 차면 한 줄. 6시간에 한 번 오래된 일자리만 치운다(가지는 남김)."""
    free = disk_free_gb()
    prefs = conf()
    low = float(prefs.get("disk_low_gb") or 30)
    cleanup = float(prefs.get("disk_low_gb") or 10)
    if free is None or free >= low:
        return []
    # 경고만 앞당긴다. 자동 정리 범위는 기존 설정(기본 10GB)을 유지한다.
    if free < cleanup and time.time() - _S["disk_at"] > 6 * 3600 and prefs.get("disk_clean", True) is not False:
        _S["disk_at"] = time.time()
        with oops.quiet():
            import worksite
            st = SRV.STORE if SRV else None
            _S["disk_freed"] = worksite.clean_old(3, busy=(lambda i: (st.job(i) or {}).get("status") in ("running", "planning", "queued")) if st else None)
    say = "Mac 디스크가 %.0fGB 남았어요." % free
    if free < cleanup and _S["disk_freed"]:
        say += " 오래된 일자리 %d개를 치웠어요(가지는 남김)." % _S["disk_freed"]
    else:
        say += " 큰 파일을 정리해 작업 결과를 저장할 공간을 확보해 주세요."
    return [{"id": "disk", "kind": "data", "name": "디스크", "say": say}]


# ------------------------------------------------------------ 붙이기
def install(srv):
    global SRV
    SRV = srv
    if conf().get("off"):
        return
    store, Bad = srv.STORE, srv.Bad
    with oops.quiet():
        apply_proxy(store)
    with oops.quiet():
        import diag
        if disk_problems not in diag.EXTRA:
            diag.EXTRA.append(disk_problems)
    with oops.quiet():   # 838

        def _connect(out, *a, **k):
            for it in (out or {}).get("items") or []:
                if it.get("state") not in ("on", "paused"):
                    it["connect_url"] = CONNECT_URL
            return out
        hooks.post(connectors, "status", _connect, by="prefs")

    w = getattr(srv, "WORKER", None)
    if w is not None:   # 766 작성칸에서 설정 열기
        inner = w.capture

        def capture(text, src, mode="auto", want=None, att="", **kw):
            h = intent(text) if mode in ("auto", None) and src == "hub" and not att and not kw.get("many") else None
            if h and not plainly(text, h) and plain.read_by_ai(w, text, src, mode, want):
                h = None
            if not h:
                return inner(text, src, mode, want, att=att, **kw)
            me = store.add_talk("me", str(text).strip())
            reply = store.add_talk("hub", "설정 > %s 열게요." % (h["label"] + ("을" if route._batchim(h["label"]) else "를")))
            store.changed()
            return {"parts": [], "talk": {"id": me, "reply_id": reply}, "open": "settings:%s" % h["page"], "setting": h}
        w.capture = capture

    def r_find(h, qs):
        q = (qs.get("q") or [""])[0][:100]
        return {"q": q, "items": find(q, 8)}

    def r_proxy(h, qs):
        if getattr(h, "command", "GET") == "POST":
            d = h.body()
            p = d.get("proxy")
            if p in (None, ""):
                store.set(PROXY_KEY, None)
            elif isinstance(p, str) and re.match(r"^https?://[A-Za-z0-9.\-]+(:\d{1,5})?/?$", p.strip()):
                store.set(PROXY_KEY, {"proxy": p.strip().rstrip("/"), "at": time.time()})
            else:
                raise Bad(400, "proxy 는 http://주소:포트 꼴이에요.")
            apply_proxy(store)
        p, via = proxy_now(store)
        return {"proxy": p, "via": via if p else "", "system": system_proxy(), "using": os.environ.get("HTTPS_PROXY") or ""}

    def r_workdir(h, qs):
        if getattr(h, "command", "GET") == "POST":
            try:
                return workdir_set(h.body().get("path"))
            except LookupError as e:
                raise Bad(404, str(e))
            except PermissionError as e:
                raise Bad(403, str(e))
        return {"work_dir": config.work_dir(), "short": config.home_short(config.work_dir())}

    srv.ROUTES += [(r"/settings/find", "GET", r_find), (r"/settings/proxy", "GET", r_proxy), (r"/settings/proxy", "POST", r_proxy),
                   (r"/settings/workdir", "GET", r_workdir), (r"/settings/workdir", "POST", r_workdir)]
    return True
