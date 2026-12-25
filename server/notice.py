# -*- coding: utf-8 -*-
"""알림 설정과 때맞춰 보내는 알림 (플롭-246, 설계 _AI작업실/drafts/플롭-242-알림-설계.md).

- 등급: 1 답 기다림 · 2 때 됨 · 3 문제 · 4 끝남 · 5 조용한 보고 · 6 소식 (store.msg_level, channels.KIND_LEVEL)
  828: 6 소식(아침 소식·안내처럼 등급 없이 온 말)은 끝남과 따로 울리고 따로 고른다(news). 고른 적 없으면 끝남 칸 값을 따른다.
- 조용한 시간(기본 23:00~07:00, Mac 시각): 1·2만 울린다. 3·4는 앱이 소리 없이 쌓고, 아이폰 푸시는 끝날 때 한 장으로 모은다.
- 일정(keep.py)과 예약한 알림은 schedule.py 가 때맞춰 보낸다(등급 2).
- 확인 카드(channels/apns.py): 같은 줄·같은 일은 10분에 한 번만 울리고, 그 안에 또 뜨면 소리 없이 바꿔 쓴다. 10분 답이 없으면 한 번만 더 울린다.
  닫히기 5분 전 알림도 그 한 번에 든다(이미 다시 울렸으면 소리 없이). 맥·아이폰 앱은 알림을 띄울 때 미리 예약해 둔다. 끄기: ask_once false.
주소: POST /push/register {token, env} · POST /push/test · POST /notify/settings {quiet: "23:00-07:00" | ""}
      GET /push/log?days=7 (notif-1217: 보낸·거른 푸시 기록, pushlog.py)
state.notice = {quiet: 지금 조용한 시간인가, span: "23:00-07:00" | "", push: {on, say, devices}}

알림 고르기 (notify1-1211, 대조 568·574·577·584·592). 값은 config notify, 없으면 예전 규칙 그대로.
- POST /notify/settings 는 아래 칸을 하나 이상(전부 골라 써도 됨): quiet · done · problem · hide
    done    : 끝난 일·보고(등급 4)를 폰으로 — "away"(Mac 을 안 쓸 때만, 기본) | "always" | "off"
    problem : 멈춘 일·문제(등급 3)를 폰으로 — 같은 세 값
    news    : 소식(등급 6)을 폰으로 — 같은 세 값. 없으면 done 값을 따른다(828)
    hide    : true 면 잠금 화면에 내용을 가림("끝났어요"·"내 차례예요"만)
- POST /notify/mute {"project": 이름 | "thread": 번호, "on": true|false} → 그 프로젝트·줄의 끝남·보고·문제는 폰으로 안 보냄
  (내 차례 = 등급 1·2 는 늘 보냄). 앱은 이 목록으로 앱 안 알림도 조용히 둘 수 있다.
- POST /push/device {"device": APNs 토큰 또는 폰 연결 기기 번호, "take": "all" | "me"} → 이 기기는 내 차례만 받기.
  GET /push/device?device= → {"device", "take"}
- state.notice 에 done·problem·hide·mute{projects,threads}·viewing(지금 누가 보고 있는 줄 번호들) 이 더해진다.

notif-1217: news_view "group"(기본)|"brief"|"off" — 소식 칸 묶는 방식(notifkey.py). fold false 면 state.msgs 를 묶지 않음.
  ring [{agent, re}] — 소식 가운데 폰으로 울릴 것(config 에만, 화면 고르기 없음). GET /push/log — 보낸·거른 푸시.

alert1-1211 (대조 567·571·577)
- POST /notify/settings 칸 더함: sound "all"(기본)|"ask"(내 차례만 소리)|"off" · outside true|false(밖에서 돌린 AI 끝남·기다림도 폰으로, 기본 true)
- state.notice.sound·outside·ai_hook{claude:{on,name},codex:{on,name}} — ai_hook 은 Claude Code·Codex 설정에 plop 훅이 걸렸나
- POST /notify/ai_hook {"app": "claude"|"codex"|"agy", "on": true|false} → 훅 걸기·빼기(그 AI 설정 파일, 옆에 사본) → state()
- 푸시 payload 에 threadID·project(아는 때), 끝남엔 jobID(멈춤은 원래 jobID). 앱이 보는 줄이면 배너를 거를 때 쓴다.
"""
from __future__ import annotations
from contextlib import suppress
import json, re, sys, threading, time
from datetime import datetime, timedelta

import config
import notifkey

DEFAULT_QUIET = "23:00-07:00"
QUIET_CHOICES = ("", "22:00-07:00", "23:00-07:00", "00:00-08:00")   # 화면의 고르기(웹·앱 같은 값)
_SPAN = re.compile(r"^([01]\d|2[0-3]):([0-5]\d)-([01]\d|2[0-3]):([0-5]\d)$")


def quiet_text():
    v = (config.get().get("notify") or {}).get("quiet", DEFAULT_QUIET)
    return v if isinstance(v, str) and _SPAN.match(v) else ""


def quiet_now(now=None):
    m = _SPAN.match(quiet_text())
    if not m:
        return False
    a, b = int(m.group(1)) * 60 + int(m.group(2)), int(m.group(3)) * 60 + int(m.group(4))
    t = datetime.fromtimestamp(now or time.time())
    x = t.hour * 60 + t.minute
    return (a <= x < b) if a < b else (x >= a or x < b)


PUSH_CHOICES = ("away", "always", "off")
SOUND_CHOICES = ("all", "ask", "off")   # alert1-1211(571) 알림 소리: 모두 · 내 차례만 · 끔


def prefs():
    """알림 고르기(notify1-1211). 모르는 값은 기본(예전 규칙)으로 읽는다."""
    n = config.get().get("notify") or {}

    def pick(k):
        v = n.get(k)
        return v if v in PUSH_CHOICES else "away"
    m = n.get("mute") if isinstance(n.get("mute"), dict) else {}
    projects = [str(x) for x in (m.get("projects") or []) if str(x).strip()][:100]
    threads = []
    for x in m.get("threads") or []:
        with suppress(TypeError, ValueError):
            threads.append(int(x))
    take = n.get("take") if isinstance(n.get("take"), dict) else {}
    return {"news_view": notifkey.news_view(n), "fold": notifkey.fold_on(n),"done": pick("done"), "problem": pick("problem"), "news": n["news"] if n.get("news") in PUSH_CHOICES else pick("done"),
            "hide": bool(n.get("hide")),
            "sound": n.get("sound") if n.get("sound") in SOUND_CHOICES else "all", "outside": n.get("outside") is not False,
            "ask_once": n.get("ask_once") is not False,
            "mute": {"projects": projects, "threads": threads[:200]},
            "take": {str(k): v for k, v in take.items() if v in ("all", "me")}}


def rename_project(old, new):
    with _pref_lock:
        m = prefs()["mute"]
        if old in m["projects"]:
            m["projects"] = [x for x in m["projects"] if x not in (old, new)] + [new]
            config.save({"notify": dict(config.get().get("notify") or {}, mute=m)})


def where(store, kind, extra):
    """알림이 어느 프로젝트·줄의 것인지(모르면 None, None). 끝남·멈춤은 일 번호, 물음은 물음 번호로 찾는다."""
    if store is None:
        return None, None
    try:
        jid = extra.get("id")
        if kind == "ask" and jid is not None:
            r = store.q("SELECT job_id FROM asks WHERE id=?", (int(jid),))
            jid = r[0]["job_id"] if r else None
        elif kind not in ("done", "failed"):
            jid = extra.get("job")
        if jid is None:
            return None, None
        jid = int(jid)
        r = store.q("SELECT t.id, t.project, t.cand FROM thread_items i JOIN threads t ON t.id=i.thread "
                    "WHERE i.kind='job' AND i.ref=?", (jid,))
        if r:
            return (r[0]["project"] or r[0]["cand"] or None), r[0]["id"]
        r = store.q("SELECT topic FROM jobs WHERE id=?", (jid,))
        return ((r[0]["topic"] or None) if r else None), None
    except Exception:
        return None, None


def muted(store, kind, extra, p=None):
    """조용히 둔 프로젝트·줄의 끝남·보고·문제인가. 내 차례(등급 1·2)는 조용히 두지 않는다."""
    if int(extra.get("level") or 4) <= 2:
        return False
    p = p or prefs()
    if not (p["mute"]["projects"] or p["mute"]["threads"]):
        return False
    proj, tid = where(store, kind, extra)
    return (tid is not None and tid in p["mute"]["threads"]) or (proj is not None and proj in p["mute"]["projects"])


def state():
    from channels import apns
    p = prefs()
    try:
        import presence
        viewing = presence.viewing()
    except Exception:
        viewing = []
    return {"quiet": quiet_now(), "span": quiet_text(), "push": apns.PUSH.status(),
            "done": p["done"], "problem": p["problem"], "news": p["news"], "hide": p["hide"], "news_view": p["news_view"], "fold": p["fold"], "mute": p["mute"], "viewing": viewing,
            "sound": p["sound"], "outside": p["outside"], "ask_once": p["ask_once"],
            "ai_hook": {} if config.get().get("ai_hook_fixed") else ai_hook()}   # ai_hook_fixed: 이미 걸어 둔 대신 답하기를 늘 켜진 기능으로 두고 스위치를 숨긴다 (12-23 사용자)


_HOOK_LOCK = threading.RLock()
_HOOK = {"at": 0, "v": None}


def _hook_tool():
    import importlib.util, os
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools", "ai_hook.py")
    spec = importlib.util.spec_from_file_location("plop_ai_hook", path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def ai_hook(fresh=False):
    with _HOOK_LOCK:
        return _hook_status(fresh)


def _hook_status(fresh):
    if not fresh and _HOOK["v"] is not None and time.time() - _HOOK["at"] < 30:
        return _HOOK["v"]
    try:
        m = _hook_tool()
        v = {a: {"on": bool(m.is_on(a)), "name": m.NAMES.get(a, a)} for a in m.NAMES}
    except Exception:
        v = {}
    _HOOK.update(at=time.time(), v=v)
    return v


def set_ai_hook(app, on):
    if app not in ("claude", "codex", "agy"):
        raise ValueError("지원하지 않는 CLI예요.")
    with _HOOK_LOCK:
        m = _hook_tool()
        (m.install if on else m.uninstall)(app, quiet=True)
        return _hook_status(True)


# 설정·프로젝트 음소거·기기별 수신은 한 notify 사전을 공유한다.
# HTTP 본문을 다 읽은 뒤, 읽기부터 저장까지를 한 번에 처리한다.
_pref_lock = threading.Lock()


def install(store, routes, bad):
    from channels import apns
    apns.PUSH.store = store
    store.notice_fn = state

    def r_register(h, qs):
        d = h.body()
        if not apns.PUSH.register(d.get("token"), d.get("env")):
            raise bad(400, "기기 번호 모양이 맞지 않아요.")
        store.changed()
        return {"ok": True, "push": apns.PUSH.status()}

    def r_test(h, qs):
        if not apns.PUSH.ready():
            raise bad(409, "Apple 푸시 키가 아직 없어요.")
        return {"ok": True, "sent": apns.PUSH.test()}

    def r_settings(h, qs):
        d = h.body() or {}
        with _pref_lock:
            cur = dict(config.get().get("notify") or {})
            if not any(k in d for k in ("quiet", "done", "problem", "news", "hide", "sound", "outside", "news_view", "fold", "ask_once")):
                raise bad(400, "quiet·done·problem·news·hide·sound·outside·news_view·fold·ask_once 가운데 하나는 있어야 해요.")
            if "news_view" in d:   # notif-1217 소식 칸: 묶기 · 하루 한 장 · 끄기
                if d["news_view"] not in notifkey.NEWS_VIEWS:
                    raise bad(400, "news_view 는 group·brief·off 가운데 하나여야 해요.")
                cur["news_view"] = d["news_view"]
            if "fold" in d:
                if not isinstance(d["fold"], bool):
                    raise bad(400, "fold 는 true 나 false 여야 해요.")
                cur["fold"] = d["fold"]
            if "ask_once" in d:   # 확인 카드: 같은 일은 10분에 한 번만 울리기
                if not isinstance(d["ask_once"], bool):
                    raise bad(400, "ask_once 는 true 나 false 여야 해요.")
                cur["ask_once"] = d["ask_once"]
            if "sound" in d:   # alert1-1211(571)
                if d["sound"] not in SOUND_CHOICES:
                    raise bad(400, "sound 는 all·ask·off 가운데 하나여야 해요.")
                cur["sound"] = d["sound"]
            if "outside" in d:   # alert1-1211(567)
                if not isinstance(d["outside"], bool):
                    raise bad(400, "outside 는 true 나 false 여야 해요.")
                cur["outside"] = d["outside"]
            if "quiet" in d:
                if d["quiet"] not in QUIET_CHOICES:
                    raise bad(400, "quiet 은 %s 가운데 하나여야 해요." % ", ".join(repr(x) for x in QUIET_CHOICES))
                cur["quiet"] = d["quiet"]
            for k in ("done", "problem", "news"):
                if k in d:
                    if d[k] not in PUSH_CHOICES:
                        raise bad(400, "%s 는 away·always·off 가운데 하나여야 해요." % k)
                    cur[k] = d[k]
            if "hide" in d:
                if not isinstance(d["hide"], bool):
                    raise bad(400, "hide 는 true 나 false 여야 해요.")
                cur["hide"] = d["hide"]
            config.save({"notify": cur})
        store.changed()
        return state()

    def r_mute(h, qs):
        d = h.body() or {}
        on = d.get("on", True)
        if not isinstance(on, bool):
            raise bad(400, "on 은 true 나 false 여야 해요.")
        with _pref_lock:
            cur = dict(config.get().get("notify") or {})
            m = prefs()["mute"]
            if d.get("project") not in (None, ""):
                name = " ".join(str(d["project"]).split())[:60]
                m["projects"] = [x for x in m["projects"] if x != name] + ([name] if on else [])
            elif d.get("thread") not in (None, ""):
                try:
                    tid = int(d["thread"])
                except (TypeError, ValueError):
                    raise bad(400, "thread 는 줄 번호여야 해요.")
                m["threads"] = [x for x in m["threads"] if x != tid] + ([tid] if on else [])
            else:
                raise bad(400, "project 나 thread 가 있어야 해요.")
            cur["mute"] = m
            config.save({"notify": cur})
        store.changed()
        return state()

    def r_device(h, qs):
        d = h.body() or {}
        dev = str(d.get("device") or d.get("token") or "").strip()[:200]
        if not dev:
            raise bad(400, "device 가 없어요.")
        if d.get("take") not in ("all", "me"):
            raise bad(400, "take 는 all 이나 me 여야 해요.")
        with _pref_lock:
            cur = dict(config.get().get("notify") or {})
            take = dict(prefs()["take"])
            take.pop(dev, None)
            if d["take"] == "me":
                take[dev] = "me"
            cur["take"] = dict(list(take.items())[-20:])
            config.save({"notify": cur})
        return {"ok": True, "device": dev, "take": d["take"]}

    def r_device_get(h, qs):
        dev = str((qs.get("device") or [""])[0]).strip()[:200]
        if not dev:
            raise bad(400, "device 가 없어요.")
        return {"device": dev, "take": prefs()["take"].get(dev, "all")}

    def r_ai_hook(h, qs):   # alert1-1211(567)
        d = h.body() or {}
        if not isinstance(d.get("on"), bool):
            raise bad(400, "on 은 true 나 false 여야 해요.")
        try:
            set_ai_hook(d.get("app"), d["on"])
        except ValueError as e:
            raise bad(400, str(e))
        except Exception:
            raise bad(500, "그 AI 의 설정 파일을 고치지 못했어요.")
        store.changed()
        return state()

    routes += [(r"/notify/ai_hook", "POST", r_ai_hook)]
    import pushlog  # notif-1217 GET /push/log
    pushlog.install(routes, bad)
    routes += [(r"/push/register", "POST", r_register), (r"/push/test", "POST", r_test),
               (r"/notify/settings", "POST", r_settings), (r"/notify/mute", "POST", r_mute),
               (r"/push/device", "POST", r_device), (r"/push/device", "GET", r_device_get)]

    def loop():
        was_quiet = quiet_now()
        while True:
            time.sleep(60)
            now = time.time()
            try:
                apns.PUSH.warn_closing(now)
                q = quiet_now(now)
                if was_quiet and not q:
                    apns.PUSH.flush_digest(now)
                was_quiet = q
            except Exception as e:
                sys.stderr.write("[plop] notice tick %s\n" % type(e).__name__)
    threading.Thread(target=loop, daemon=True).start()
