# -*- coding: utf-8 -*-
"""아이폰 다이내믹 아일랜드(Live Activity)를 서버가 갱신한다 (12-03, 앱 약속: hub-ios/Shared/PlopLiveActivityAttributes.swift).

앱이 Live Activity 를 pushType .token 으로 띄우고 POST /push/live {token(hex), env("sandbox"|"production"), activity(id)} 로
토큰을 알리면, 하는 일·확인 카드가 바뀔 때마다 APNs(apns-push-type: liveactivity, topic <번들>.push-type.liveactivity)로
content-state 를 보낸다. 하는 일과 확인이 모두 없어지면 event "end" 와 20초 뒤 닫힘. 앱은 {"ok": true} 를 받으면
앱이 닫혀도 그대로 두고, 아니면(Apple 푸시 열쇠가 없을 때) 뒤로 갈 때 스스로 닫는다.

'하는 중' 기준: 일꾼이 실제로 돌리는 일(worker.active) 또는 status running. 줄에서 기다리는 일은 세지 않는다.
열쇠·팀 번호·curl 은 channels/apns.py 와 같은 것을 쓴다. 표준 라이브러리만.
"""
from __future__ import annotations
import safefile  # a1-1210
import json, os, re, subprocess, sys, threading, time

import config

TOPIC = "app.sungdong.hub.push-type.liveactivity"   # 기본값. 실제로는 config app_bundle + .push-type.liveactivity
FILE = os.path.join(config.DATA, "live-activities.json")
MIN_GAP = 4.0          # 같은 토큰에 이보다 자주 보내지 않는다 (Apple 갱신 예산)
IDLE_TICK = 30.0       # 바뀐 것이 없어도 이만큼마다 한 번 견줘 본다
KEEP_SEC = 12 * 3600   # Live Activity 는 길어야 8~12시간이라 그보다 오래된 토큰은 버린다
END_AFTER = 20         # 끝났을 때 이 초 뒤에 닫힌다
HEX = re.compile(r"^[0-9a-fA-F]{32,400}$")
FAMILIES = ("claude", "gemini", "codex", "local")


def family(engine):
    e = str(engine or "").lower()
    for k in FAMILIES:
        if k in e:
            return k
    if e in ("agy", "antigravity"):
        return "gemini"
    return e or None


def _clean(s, n=80):
    s = " ".join(str(s or "").split())
    return s[:n]


def _head(text, n=48):
    """말의 머리줄: 첫 줄, 괄호 덧말은 뗌."""
    first = next((x.strip() for x in str(text or "").splitlines() if x.strip()), "")
    cut = first.find("(")
    if cut >= 8:
        first = first[:cut]
    return _clean(first.rstrip(" .,"), n)


def _wait_items(state):
    """답을 기다리는 것: 확인 카드(pending)와 답을 기다리는 AI 말. 무엇을 묻는지·막힌 일만 고르고, 숫자는 세지 않는다(askCount 는 inbox.count).
    → [{"t": 무엇을 묻는지, "job": 막고 있는 일 번호 또는 None, "who": 갈래}]"""
    out = []
    for a in state.get("asks") or []:
        if (a.get("status") or "pending") != "pending":
            continue
        job = a.get("job") if isinstance(a.get("job"), dict) else {}
        who = a.get("src") if isinstance(a.get("src"), str) else a.get("frm")
        out.append({"t": _clean(a.get("title") or a.get("what") or a.get("say"), 60) or "내 차례예요",   # 확인 카드·알림과 같은 글
                    "job": job.get("id") or a.get("job_id"), "who": who})
    for m in state.get("msgs") or []:
        if m.get("from") == "agent" and m.get("waiting") is True and not m.get("status"):
            out.append({"t": _head(m.get("text")) or "답을 기다리는 말", "job": None, "who": None})
    return out


def snapshot(state, active_ids=(), now=None):
    """화면 상태(store.state())에서 content-state 와 '보일 것이 있는가'를 만든다.

    12-03 알림 점검: 보이는 것은 하는 일이 있을 때만(확인만 있을 때는 알림이 따로 감, 앱과 같은 기준).
    - 그 일을 막고 있는 확인이 있으면 phase waitingAsk, jobTitle = 무엇을 묻는지, stepTitle = 그 일 제목.
    - 막지 않는 다른 답할 것(다른 AI 말·Mac 허용 등)은 phase running 그대로, askCount 로만 센다
      (예전에는 아무 물음이나 하는 일 제목 밑에 '답을 기다려요'로 붙어 무엇을 기다리는지 몰랐음).
    """
    now = time.time() if now is None else now
    act = set(active_ids or ())
    jobs = [j for j in (state.get("jobs") or []) if j.get("status") == "running" or j.get("id") in act]
    waits = _wait_items(state)
    cs = {"phase": "running", "jobTitle": "", "stepTitle": "", "stepCurrent": 0,
          "stepTotal": 0, "activeCount": len(jobs), "askCount": int((state.get("inbox") or {}).get("count") or 0),
          "updatedAt": int(now)}   # notif-1217: 숫자는 배지·위젯과 같은 inbox.count(flow.me_count) 하나
    if waits:
        cs["askTitle"] = waits[0]["t"]
    if not jobs:
        if waits:
            cs["phase"] = "waitingAsk"
        return cs, False
    ids = {w["job"] for w in waits if w["job"]}
    j = next((x for x in jobs if x.get("id") in ids), None) or jobs[0]
    block = next((w for w in waits if w["job"] and w["job"] == j.get("id")), None)
    plan = [p for p in (j.get("plan") or []) if isinstance(p, dict)]
    cur = next((i for i, p in enumerate(plan) if p.get("s") == "c"), None)
    title = _clean(j.get("title"), 60)
    fam = family(j.get("engine") or (plan[cur].get("engine") if cur is not None else None))
    if fam:
        cs["agentName"] = fam
    if block:
        cs["phase"] = "waitingAsk"
        cs["jobTitle"] = block["t"]
        cs["stepTitle"] = title
        cs["askTitle"] = block["t"]
        return cs, True
    cs["jobTitle"] = title
    step = j.get("now") or (plan[cur].get("t") if cur is not None else "")
    cs["stepTitle"] = _clean(step, 60)
    if len(plan) >= 2 and cur is not None:
        cs["stepCurrent"], cs["stepTotal"] = cur + 1, len(plan)
    return cs, True

def me_count(store):
    """내 차례 숫자: 배지·/state inbox.count 와 같은 곳(flow.inbox → flow.me_count)에서 읽는다."""
    try:
        import flow
        return int(flow.inbox(store, full=False)["count"])
    except Exception as e:
        sys.stderr.write("[hub] live count %s\n" % type(e).__name__)
        return 0


def signature(cs):
    return json.dumps({k: v for k, v in cs.items() if k != "updatedAt"}, ensure_ascii=False, sort_keys=True)


class Live:
    def __init__(self, store=None, active_fn=None, path=FILE, post_fn=None, ready_fn=None):
        self.store = store
        self.active_fn = active_fn or (lambda: ())
        self.path = path
        self.lock = threading.Lock()
        self.wake = threading.Event()
        self.post_fn = post_fn or self._curl
        self.ready_fn = ready_fn or self._ready
        self.last_cs = None
        self.last_title = ""
        self.was_on = False

    # ---- 토큰
    def tokens(self):
        try:
            with open(self.path, encoding="utf-8") as f:
                d = json.load(f)
            return [t for t in d if isinstance(t, dict) and time.time() - float(t.get("at") or 0) < KEEP_SEC]
        except (OSError, ValueError):
            return []

    def _save(self, toks):
        safefile.write_json(self.path, toks, mode=0o600)

    def register(self, token, env, activity):
        token = str(token or "").strip()
        if not HEX.match(token):
            return False
        env = env if env in ("sandbox", "production") else "production"
        with self.lock:
            toks = [t for t in self.tokens() if t.get("token") != token]
            toks.append({"token": token.lower(), "env": env, "activity": _clean(activity, 80), "at": time.time(), "sig": None, "sent": 0})
            self._save(toks[-6:])
        self.wake.set()
        return True

    # ---- 보내기
    def _ready(self):
        try:
            from channels import apns
            return bool(apns.PUSH.ready())
        except Exception:
            return False

    def _curl(self, token, env, payload, priority):
        from channels import apns
        heads = ["authorization: bearer " + apns.PUSH.jwt(), "apns-topic: " + apns.topic() + ".push-type.liveactivity", "apns-push-type: liveactivity",
                 "apns-priority: %d" % priority, "apns-expiration: %d" % (int(time.time()) + 600)]
        body = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))
        r = subprocess.run(["/usr/bin/curl", "-sS", "--http2", "--max-time", "15", "-H", "@-", "-w", "\n%{http_code}",
                            "--data-binary", body, "%s/3/device/%s" % (apns.HOSTS[env], token)],
                           input="\n".join(heads) + "\n", capture_output=True, text=True, timeout=25)
        out, _, code = r.stdout.rpartition("\n")
        try:
            why = json.loads(out).get("reason", "") if out.strip() else ""
        except ValueError:
            why = out[:60]
        return (int(code) if code.strip().isdigit() else 0), (why or r.stderr.strip()[:60])

    def _send_all(self, payload, sig, priority, force=False):
        """토큰마다 보낸다. 같은 내용은 다시 보내지 않고, 너무 잦으면 다음 차례로 미룬다. → 아직 못 보낸 것이 있는가"""
        pending = False
        with self.lock:
            toks = self.tokens()
        keep, gone = [], set()
        for t in toks:
            if t.get("sig") == sig and not force:
                keep.append(t)
                continue
            if time.time() - float(t.get("sent") or 0) < MIN_GAP and not force:
                pending = True
                keep.append(t)
                continue
            env = t.get("env") or "production"
            code, why = self.post_fn(t["token"], env, payload, priority)
            if code == 400 and why == "BadDeviceToken":
                env = "sandbox" if env == "production" else "production"
                code, why = self.post_fn(t["token"], env, payload, priority)
                if code == 200:
                    t["env"] = env
            if code == 410 or why in ("Unregistered", "BadDeviceToken", "ExpiredToken"):
                gone.add(t["token"])
                continue
            if code == 200:
                t["sig"], t["sent"] = sig, time.time()
            else:
                sys.stderr.write("[hub] live %s %s\n" % (code, why))
                pending = True
            keep.append(t)
        with self.lock:
            # 보내는 동안 새로 들어온 토큰은 살린다
            now_toks = {t["token"]: t for t in self.tokens() if t["token"] not in gone}
            for t in keep:
                if t["token"] in now_toks:
                    now_toks[t["token"]] = t
            self._save(list(now_toks.values()))
        return pending

    def tick(self, state=None, now=None):
        """한 번 견주고 필요하면 보낸다. → 곧 다시 볼 것인가(미룬 것이 있음)"""
        now = time.time() if now is None else now
        if not self.tokens():   # 받을 Live Activity 가 없으면 전체 상태를 만들지 않는다(store.lock 을 쥔 snapshot, 12-17 점검 중간)
            self.was_on, self.last_cs = False, None
            return False
        if state is None:
            state = dict(self.store.state(), inbox={"count": me_count(self.store)})
        cs, on = snapshot(state, self.active_fn(), now)
        if not self.ready_fn():
            return False
        if on:
            if cs.get("jobTitle"):
                self.last_title = cs["jobTitle"]
            changed_phase = not self.last_cs or self.last_cs.get("phase") != cs["phase"] or self.last_cs.get("askCount") != cs["askCount"]
            self.was_on, self.last_cs = True, cs
            payload = {"aps": {"timestamp": int(now), "event": "update", "content-state": cs, "stale-date": int(now) + 900}}
            return self._send_all(payload, signature(cs), 10 if changed_phase else 5)
        if self.was_on:
            done = {"phase": "finished", "jobTitle": self.last_title or "일을 마쳤어요", "stepTitle": "끝났어요",
                    "stepCurrent": 1, "stepTotal": 1, "activeCount": 0, "askCount": 0, "updatedAt": int(now)}
            payload = {"aps": {"timestamp": int(now), "event": "end", "content-state": done, "dismissal-date": int(now) + END_AFTER}}
            pending = self._send_all(payload, "end", 10, force=True)
            if not pending:
                self.was_on, self.last_cs = False, cs
                with self.lock:
                    self._save([])   # 끝난 Live Activity 의 토큰은 다시 쓰지 않는다 (다음에 앱이 새로 띄우며 새 토큰을 알림)
            return pending
        self.last_cs = cs
        return False

    def loop(self):
        while True:
            self.wake.wait(IDLE_TICK)
            self.wake.clear()
            try:
                again = self.tick()
            except Exception as e:
                sys.stderr.write("[hub] live tick %s\n" % type(e).__name__)
                again = False
            time.sleep(MIN_GAP if again else 1.0)   # 몰려오는 바뀜은 1초씩 묶는다


LIVE = Live()


def install(store, worker, routes, bad):
    LIVE.store = store
    LIVE.active_fn = lambda: list(getattr(worker, "active", {}) or {})
    store.listeners.append(LIVE.wake.set)

    def r_live(h, qs):
        d = h.body()
        if not LIVE.register(d.get("token"), d.get("env"), d.get("activity")):
            raise bad(400, "Live Activity 토큰 모양이 맞지 않아요.")
        return {"ok": LIVE.ready_fn()}

    routes += [(r"/push/live", "POST", r_live)]
    threading.Thread(target=LIVE.loop, daemon=True).start()
