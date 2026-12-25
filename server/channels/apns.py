# -*- coding: utf-8 -*-
"""아이폰 푸시(Apple APNs). Mac 의 플롭 서버가 아이폰으로 바로 보낸다 (플롭-246, 설계 플롭-242 4장).

켜는 법: developer.apple.com > Certificates, IDs & Profiles > Keys 에서 'Apple Push Notifications service' 열쇠를 만들고,
받은 AuthKey_<열쇠번호>.p8 를 data/secrets/ 에 둔다. 팀 번호는 config "apns": {"team_id": ...} 가 먼저, 없으면
plop-ios/Config/Local.xcconfig 의 DEVELOPMENT_TEAM. 아이폰 앱이 켜지면 기기 번호를 POST /push/register 로 알린다.

무엇을 보내나(notif-1217 열쇠 거르기는 notifkey.Gate): 끝남은 같은 열쇠로 10분에 한 번, 같은 줄이 10분 안에 내 차례를 받았으면 안 보냄,
할 일 없는 경고는 같은 열쇠가 그날 처음일 때만, 소식·보고 글은 notify.ring 에 맞는 것만, 뒤처리 일은 안 보냄.
확인 카드는 같은 일(줄, 없으면 일 번호)로 10분 안에 울렸으면 소리 없이 앞 알림을 바꿔 쓰고, 10분 답이 없으면 한 번만 더 울린다(warn_closing).
등급 1·2(답 기다림·때 됨)는 언제나. 3·4(문제·끝남)는 Mac 을 2분 넘게 안 만졌을 때만(맥 앞이면 맥이 울림).
5(조용한 보고)는 보내지 않는다(같은 알림을 바꿔 쓰는 '다시 켜짐'만 소리 없이). 조용한 시간에는 3·4를 모았다가 끝날 때 한 장.
넣는 것: 제목·부제·한 줄·갈 곳·번호. 확인 카드의 명령 원문은 넣지 않는다(쉬운 말 say 만).
표준 라이브러리와 macOS 의 curl(HTTP/2)·openssl 만 쓴다. 열쇠 내용은 어디에도 적지 않는다.
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210
import base64, glob, hashlib, json, os, re, subprocess, sys, threading, time

import config
import notice, notifkey

TOPIC = "app.sungdong.hub"   # 기본값. 실제로는 config app_bundle (topic())


def topic():
    try:
        return config.app_bundle()
    except Exception:
        return TOPIC
HOSTS = {"production": "https://api.push.apple.com", "sandbox": "https://api.sandbox.push.apple.com"}
DEVICES = os.path.join(config.DATA, "push-devices.json")
LOCAL_XC = os.path.join(config.app_src_path(), "Config", "Local.xcconfig")
SOUND = {1: "plop-n1.caf", 2: "plop-n2.caf", 3: "plop-n3.caf", 4: "plop-n4.caf", 6: "default"}   # 앱이 웹 소리(tick 두 번·ok·warn·pop)로 만들어 둔다. 6 소식은 끝남(pop)과 섞이지 않게 기본 소리(828)
LOUD = {1: "active", 2: "active", 3: "active", 4: "active", 5: "passive", 6: "active"}   # 12-03: time-sensitive 은 잠금화면에 "긴급"으로 떠서 뺌(사용자)
THREAD = {1: "ask", 2: "remind", 3: "trouble", 4: "done", 5: "report", 6: "news"}
PICK = {3: "problem", 4: "done", 6: "news"}   # 828: 등급 → 알림 고르기 칸(소식은 끝남 칸을 따르지 않는다)
AWAY_SEC = 120            # Mac 을 이만큼 안 만졌으면 자리에 없는 것으로 본다
BATCH_SEC, BATCH_N = 120, 3   # 끝남이 2분 안에 3개째가 되면 한 장으로 합친다
CLOSE_SEC = 300           # 확인 카드가 닫히기 이만큼 전에 한 번 더
SAME = ("t:", "j:")       # 같은 일로 묶는 열쇠(줄·일 번호)의 머리. 이 열쇠의 알림은 폰에서 앞 알림을 갈아 끼운다


def key_path():
    got = sorted(glob.glob(os.path.join(config.DATA, "secrets", "AuthKey_*.p8")))
    return got[0] if got else None


def team_id():
    t = str((config.get().get("apns") or {}).get("team_id") or "")
    if re.fullmatch(r"[A-Z0-9]{10}", t):
        return t
    try:
        with open(LOCAL_XC, encoding="utf-8") as f:
            m = re.search(r"^\s*DEVELOPMENT_TEAM\s*=\s*([A-Z0-9]{10})\s*$", f.read(), re.M)
        return m.group(1) if m else None
    except OSError:
        return None


def b64(raw):
    return base64.urlsafe_b64encode(raw).rstrip(b"=").decode("ascii")


def der_to_raw(der):
    """openssl 이 내는 ECDSA 서명(DER: SEQUENCE{INTEGER r, INTEGER s}) → JWT 가 쓰는 r||s 64바이트."""
    i = 2 if der[1] < 0x80 else 2 + (der[1] & 0x7F)
    out = b""
    for _ in range(2):
        if der[i] != 0x02:
            raise ValueError("서명 모양이 달라요")
        n = der[i + 1]
        out += der[i + 2:i + 2 + n].lstrip(b"\0").rjust(32, b"\0")
        i += 2 + n
    return out


@oops.give(1000000000.0)
def mac_idle():
    """Mac 을 마지막으로 만진 뒤 지난 초(키보드·마우스). 못 재면 아주 큰 값(= 자리에 없음)."""
    out = subprocess.run(["/usr/sbin/ioreg", "-c", "IOHIDSystem", "-d", "4"], capture_output=True, text=True, timeout=5).stdout
    m = re.search(r'"HIDIdleTime" = (\d+)', out)
    return int(m.group(1)) / 1e9 if m else 1e9


def line(s, n):
    s = " ".join(str(s or "").split("\n")[0].split())
    return s if len(s) <= n else s[:n - 1] + "…"


_NO_LINK = [0.0]


def _link():
    """폰 연결 조각. 암호 도구가 없는 Mac 에서는 읽을 수 없는데, 상태를 보낼 때마다 다시 읽다 실패하지 않게 5분에 한 번만 해 본다."""
    if "link" not in sys.modules and time.time() - _NO_LINK[0] < 300:
        return None
    try:
        import link
        return link
    except Exception:
        _NO_LINK[0] = time.time()
        return None


@oops.give(False)
def _link_push():
    return bool(_link() and _link().has_push())


@oops.give(0)
def _link_count():
    m = _link()
    return len(m.LINK.push_targets()) if m and m.LINK else 0


class Push:
    type = name = "apns"

    def __init__(self):
        self.store = None
        self.lock = threading.Lock()
        self.idle_fn = mac_idle
        self.post_fn = self._curl          # 시험에서 바꿔 끼운다
        self._jwt = (0.0, "")
        self._idle = (0.0, 0.0)
        self.recent_done = []              # (시각, 제목)
        self.held = {}                     # 조용한 시간에 모아 둔 것: 종류 → 수
        self.warned = set()                # '5분 뒤 닫혀요'를 보낸 카드 번호
        self.fresh = True                  # 켜진 뒤 기다리는 카드를 아직 한 번도 살피지 않음
        self.last = {"ok": None, "why": "", "at": 0}
        self._tl = threading.local()       # notif-1217: plan 이 거른 까닭(push-log)

    # ---- 열쇠와 기기
    def ready(self):
        return bool(key_path() and team_id()) or _link_push()

    @oops.give(list, OSError, ValueError, AttributeError)
    def devices(self):
        with open(DEVICES, encoding="utf-8") as f:
            d = json.load(f)
        return [x for x in d.get("devices", []) if isinstance(x, dict) and x.get("token")]

    def _save(self, devs):
        safefile.write_json(DEVICES, {"devices": devs}, indent=1, ensure_ascii=True)

    def register(self, token, env):
        token = str(token or "").lower()
        if not re.fullmatch(r"[0-9a-f]{64,200}", token):
            return False
        env = env if env in HOSTS else "production"
        with self.lock:
            devs = [x for x in self.devices() if x["token"] != token]
            devs.append({"token": token, "env": env, "at": int(time.time())})
            self._save(devs[-5:])
        return True

    def status(self):
        """화면의 '아이폰 푸시' 줄. can_test: 시험 알림을 보낼 수 있음(열쇠·팀 번호·기기가 다 있음)."""
        n = len(self.devices())
        if _link_push():
            return {"on": True, "say": "켜짐 · 새 연결 %d대" % _link_count(), "devices": n, "can_test": True}
        if not key_path():
            return {"on": False, "say": "Apple 푸시 키가 아직 없어요", "devices": n, "can_test": False}
        if not team_id():
            return {"on": False, "say": "팀 번호를 찾지 못했어요", "devices": n, "can_test": False}
        if not n:
            return {"on": False, "say": "아이폰 앱을 한 번 열면 켜져요", "devices": 0, "can_test": False}
        if self.last["ok"] is False:
            return {"on": False, "say": "보내지 못했어요 (%s)" % self.last["why"], "devices": n, "can_test": True}
        return {"on": True, "say": "켜짐 · 아이폰 %d대" % n, "devices": n, "can_test": True}

    # ---- 통로 (channels.Notifier 가 부른다)
    def wants(self, kind, extra=None):
        return True

    def send(self, kind, title, text, extra):
        extra = extra or {}
        self._tl.why, self._tl.meta = "", None
        now = time.time()
        note = self.plan(kind, title, text, extra, now)
        if note:
            meta = getattr(self._tl, "meta", None)
            if meta and meta.get("key"):   # notif-1217: 실제로 보낼 때만 열쇠에 적는다(plan 은 미리 보기로도 불림)
                notifkey.GATE.mark(meta["key"], kind, meta.get("level") or 0, now)
                if kind in ("ask", "turn") and not meta.get("hush") and meta["key"].startswith(SAME):
                    with oops.quiet():   # 적지 못해도 알림은 보낸다
                        notifkey.GATE.rang(self.store, meta["key"], now)
            return self.deliver(note, meta)
        if kind != "clear":   # notif-1217: 거른 것도 한 줄
            _log(kind, extra, title, text, False, getattr(self._tl, "why", "") or "-")
        return 0

    def _no(self, why):
        self._tl.why = why
        return None

    def away(self, now):
        with self.lock:
            at, idle = self._idle
            if now - at > 15:
                idle = self.idle_fn()
                self._idle = (now, idle)
        return idle >= AWAY_SEC

    @oops.give(False)   # b2-1210: 앱을 열어 보고 있나. 기척을 안 보내는 옛 앱이면 아니오
    def watched(self, now):
        import presence  # notify1-1211: Mac 앱 창만 열려 있고 Mac 을 안 쓰고 있으면 보고 있는 것으로 치지 않음
        return presence.watching(now, mac_away=self.away(now))

    @oops.give(None)
    def ask_key(self, aid, thread=None):
        """확인 카드의 열쇠: 딸린 줄, 없으면 일 번호. 둘 다 없으면(Mac 창 등) None — 늘 울린다."""
        if not thread:
            r = self.store.q("SELECT job_id FROM asks WHERE id=?", (int(aid),)) if self.store and aid is not None else None
            if not r or not r[0]["job_id"]:
                return None
            import flow
            thread = flow._thread_of_job(self.store, r[0]["job_id"])
            if not thread:
                return "j:%d" % r[0]["job_id"]
        return notifkey.key(thread=thread)

    @oops.give(False)
    def answered(self, aid):
        r = self.store.q("SELECT status FROM asks WHERE id=?", (int(aid),)) if self.store and aid is not None else None
        return bool(r) and r[0]["status"] != "pending"

    @oops.give(None)   # notif-1217: 내 차례 숫자는 flow.me_count 한 곳(inbox.count)
    def badge(self):
        import flow
        return int(flow.inbox(self.store, full=False)["count"])

    def plan(self, kind, title, text, extra, now):
        """보낼지, 무엇을 보낼지. 보내지 않으면 None."""
        if kind == "clear":
            nids = [str(x)[:64] for x in (extra.get("nids") or [])][:20]
            return {"type": "background", "priority": 5, "payload": {"aps": {"content-available": 1}, "clear": nids}} if nids else None
        level = int(extra.get("level") or (6 if kind == "msg" else 4))
        p = notice.prefs()   # notify1-1211: 알림 고르기
        if kind != "test" and level >= 3 and notice.muted(self.store, kind, extra, p):
            return self._no("음소거")
        if kind == "ask" and self.answered(extra.get("id")):   # 저절로 허용됐거나 보내기 전에 답한 카드
            return self._no("이미 답한 카드")
        if kind != "test" and self.watched(now):   # b2-1210: 앱을 열어 보고 있으면 푸시하지 않는다(앱 안 알림만)
            return self._no("화면 보는 중")
        if extra.get("quick") or (level == 5 and not extra.get("rewrite")):
            return self._no("조용한 보고")
        if kind == "msg" and level >= 3 and not p.get("outside", True) and str(extra.get("agent") or "") in ("claude-code", "codex"):
            return self._no("밖 AI 알림 끔")   # alert1-1211(567) 밖에서 돌린 AI 알림 끔
        proj, tid = notice.where(self.store, kind, extra)   # alert1-1211(577) 어느 줄의 알림인가(보고 있으면 위 watching 이 이미 거름)
        ok, why, gkey = notifkey.GATE.check(self.store, kind, level, dict(extra, thread=extra.get("thread") or tid), title, text, now,
                                            news_always=p.get("news") == "always")
        if not ok:
            return self._no(why)
        hush, said = False, ""   # 소리 없이 보낼까, push-log 에 남길 까닭
        if kind == "ask" and p["ask_once"]:
            same = self.ask_key(extra.get("id"), extra.get("thread") or tid)
            if same:
                gkey = same
                hush = extra["hush"] if "hush" in extra else notifkey.GATE.rang_lately(self.store, same, now)
                said = "같은 일이라 소리 없이" if hush else "10분 답 없어 다시 울림" if extra.get("again") else ""
        if level in PICK:
            pick = p[PICK[level]]
            if pick == "off":
                return self._no("설정에서 끔")
            if pick == "away" and not self.away(now):
                return self._no("Mac 쓰는 중")
            if notice.quiet_now(now):
                with self.lock:
                    self.held[kind] = self.held.get(kind, 0) + 1
                return self._no("조용한 시간")
        head, sub, body = self.words(kind, title, text, extra)
        nid = str(extra.get("nid") or "")
        if kind == "done":
            with self.lock:
                self.recent_done = [x for x in self.recent_done if now - x[0] < BATCH_SEC] + [(now, line(title, 40))]
                names = [t for _, t in self.recent_done]
            if len(names) >= BATCH_N:
                head, sub, body, nid = "끝난 일 %d개" % len(names), "", " · ".join(names[-3:]), "done-batch"
                # 12-17 알림 탭 없앰: 묶음은 마지막 일의 줄(서랍에 다른 줄의 점이 함께 보임), 줄이 없으면 plop 대화
                extra = dict(extra or {}, open="thread:%d" % tid if tid else "talk")
        if p["hide"]:   # notify1-1211: 잠금 화면엔 내용 가리기
            head, sub, body = self.hidden_words(kind, head)
        aps = {"alert": {"title": head, "body": body}, "interruption-level": "passive" if hush else LOUD.get(level, "active"),
               "thread-id": ("agent-%s" % line(title, 40)) if kind == "msg" and level == 1
               else "news" if kind == "msg" and level in (4, 6) else THREAD.get(level, "report")}   # notif-1217: 소식 글은 news 묶음
        if sub:
            aps["alert"]["subtitle"] = sub
        snd = p.get("sound", "all")   # alert1-1211(571) 모두 · 내 차례만 · 끔
        if not hush and level in SOUND and (snd == "all" or (snd == "ask" and level <= 2)):
            aps["sound"] = SOUND[level]
        n = self.badge()
        if n is not None:
            aps["badge"] = n
        cat = self.category(kind, level, extra)
        if cat:
            aps["category"] = cat
        pay = {"aps": aps, "level": level, "nid": nid, "open": str(extra.get("open") or "")}
        if tid is not None and nid != "done-batch":   # alert1-1211(577)
            pay["threadID"] = tid
        if proj:
            pay["project"] = str(proj)[:60]
        if kind == "done" and extra.get("id") is not None and nid != "done-batch":
            pay["jobID"] = extra.get("id")
        if kind == "ask":
            pay["askID"] = extra.get("id")
            if cat and extra.get("two"):   # turn-1223 기억하지 않는 허용: 새 앱은 단추 둘(이번만 허용·거절)로 바꿔 그린다. 옛 앱은 category 그대로
                pay["category2"] = "PLOP_ASK_TWO"
        elif kind == "msg":
            pay["msgID"], pay["agent"] = extra.get("id"), extra.get("agent")
        elif kind == "failed":
            pay["jobID"] = extra.get("id")
        self._tl.meta = {"kind": kind, "level": level, "thread": extra.get("thread") or tid, "src": extra.get("agent") or kind,
                         "title": text if kind == "msg" else title, "key": gkey, "hush": hush, "why": said}   # notif-1217 push-log 에만(알림에 안 실음)
        # notif-1217: 같은 줄의 내 차례·끝남은 줄 열쇠로 갈아 끼운다(폰의 앞 알림을 바꿈). 지우기는 payload 의 nid 로 그대로
        collapse = gkey if gkey.startswith(SAME) and nid != "done-batch" else nid
        if not collapse.isascii() or len(collapse) > 64:   # 애플은 영문 64자까지만 받는다. 한글 이름이 든 것은 셈한 값으로
            collapse = hashlib.sha256(collapse.encode()).hexdigest()
        return {"type": "alert", "priority": 10 if level <= 3 else 5, "collapse": collapse, "payload": pay}

    @staticmethod
    def hidden_words(kind, head):
        """'잠금 화면엔 내용 가리기'일 때: 무엇이 왔는지만, 일 이름·내용은 빼고."""
        if kind == "ask":
            return "내 차례예요", "", "plop 에서 확인해 주세요"
        if kind == "done":
            return (head if head.startswith("끝난 일 ") else "끝났어요"), "", ""
        if kind == "failed":
            return "멈춘 일이 있어요", "", ""
        if kind == "test":
            return "시험 알림이에요", "", ""
        return "plop", "", "새 소식이 있어요"

    @staticmethod
    def words(kind, title, text, extra):
        """잠금화면에 보일 제목·부제·한 줄. 명령 원문·경로는 쓰지 않는다(설계 2-1)."""
        if kind == "ask":
            head = "5분 뒤 닫혀요" if extra.get("closing") else "내 차례예요"
            body = line(extra.get("say"), 160) or ("Mac 앞에서 직접 해야 하는 일이에요" if extra.get("mac") else "허용하거나 거절해 주세요")
            return head, line(title, 60), body
        if kind == "done":
            return "끝났어요", "", line(title, 60) + (" · " + line(text, 100) if text else "")
        if kind == "failed":
            return "멈춘 일이 있어요", "", line(title, 120)
        if kind == "test":
            return "시험 알림이에요", "", "아이폰 푸시가 제대로 와요"
        return line(title, 60) or "플롭", "", line(text, 180)

    @staticmethod
    def category(kind, level, extra):
        """앱(Notifier.swift)이 미리 알려 둔 알림 단추 묶음 이름."""
        if kind == "test":
            return None
        if kind == "ask":
            return None if extra.get("mac") or extra.get("kind") == "마지막 확인" else "HUB_ASK"   # 마지막 확인은 적힌 것을 다 보고 답한다(lastask)
        if kind == "failed":
            return "HUB_FAILED"
        if kind == "done":
            return "HUB_DONE"
        if kind == "msg" and extra.get("waiting"):
            return "HUB_MSG_TEXT_ONLY"   # 고르기 단추는 앱이 그 물음을 알아야 만들 수 있어, 푸시로는 글로 답하기만
        if level == 2:
            return "HUB_REMIND"
        return None

    # ---- 보내기
    def jwt(self):
        with self.lock:
            at, tok = self._jwt
            if tok and time.time() - at < 40 * 60:   # Apple 은 20분~1시간마다 새로 만들라고 한다
                return tok
        key = key_path()
        kid = re.search(r"AuthKey_([A-Za-z0-9]+)\.p8$", key).group(1)
        msg = b64(json.dumps({"alg": "ES256", "kid": kid}).encode()) + "." + b64(json.dumps({"iss": team_id(), "iat": int(time.time())}).encode())
        der = subprocess.run(["/usr/bin/openssl", "dgst", "-sha256", "-sign", key], input=msg.encode(),
                             capture_output=True, timeout=10, check=True).stdout
        tok = msg + "." + b64(der_to_raw(der))
        with self.lock:
            self._jwt = (time.time(), tok)
        return tok

    def _curl(self, token, env, note):
        heads = ["authorization: bearer " + self.jwt(), "apns-topic: " + topic(), "apns-push-type: " + note["type"],
                 "apns-priority: %d" % note["priority"], "apns-expiration: %d" % (int(time.time()) + 3600)]
        if note.get("collapse"):
            heads.append("apns-collapse-id: " + note["collapse"][:64])
        body = json.dumps(note["payload"], ensure_ascii=False, separators=(",", ":"))
        # 열쇠로 만든 표(authorization)는 명령 줄에 보이지 않게 표준 입력으로 넘긴다
        r = subprocess.run(["/usr/bin/curl", "-sS", "--http2", "--max-time", "15", "-H", "@-", "-w", "\n%{http_code}",
                            "--data-binary", body, "%s/3/device/%s" % (HOSTS[env], token)],
                           input="\n".join(heads) + "\n", capture_output=True, text=True, timeout=25)
        out, _, code = r.stdout.rpartition("\n")
        try:
            why = json.loads(out).get("reason", "") if out.strip() else ""
        except ValueError:
            why = out[:60]
        return int(code) if code.strip().isdigit() else 0, why or r.stderr.strip()[:60]

    def deliver(self, note, meta=None):
        sent = 0
        with self.lock:
            devs = self.devices()
        keep, changed = [], False
        skip = set()   # notify1-1211: '이 기기는 내 차례만'(take me) 이면 등급 3~ 은 건너뜀
        with oops.quiet():
            lv = int((note.get("payload") or {}).get("level") or 0)
            if note.get("type") == "alert" and lv >= 3:
                skip = {k for k, v in notice.prefs()["take"].items() if v == "me"}
        code, why, tried = 0, "", False
        for d in devs:
            if d["token"] in skip:
                keep.append(d)
                continue
            tried = True
            code, why = self.post_fn(d["token"], d["env"], note)
            if code == 400 and why == "BadDeviceToken":   # 개발용(시험판)과 정식판 기기 번호는 서로 다른 곳으로 간다
                other = "sandbox" if d["env"] == "production" else "production"
                code, why = self.post_fn(d["token"], other, note)
                if code == 200:
                    d, changed = dict(d, env=other), True
            if code == 410 or why in ("Unregistered", "BadDeviceToken"):
                changed = True
                continue
            keep.append(d)
            if code == 200:
                sent += 1
            else:
                sys.stderr.write("[plop] apns %s %s\n" % (code, why))
        try:   # 폰 연결(link.py)로 짝지은 폰: 같은 알림을 잠가서 중계로
            import link
            sent += link.from_note(note, skip=skip)
        except Exception as e:
            sys.stderr.write("[plop] link push %s\n" % type(e).__name__)
        meta = meta or {"kind": note.get("type"), "level": (note.get("payload") or {}).get("level"),
                                   "title": (((note.get("payload") or {}).get("aps") or {}).get("alert") or {}).get("title")}
        _log(meta.get("kind"), {"level": meta.get("level"), "thread": meta.get("thread"), "agent": meta.get("src"), "key": meta.get("key")},
             meta.get("title"), "", bool(sent), (meta.get("why") or "") if sent else ("기기 없음" if not tried else "보내지 못함"), sent)
        with self.lock:
            if changed:
                self._save(keep)
            if sent:
                self.last = {"ok": True, "why": "", "at": time.time()}
            elif tried and note["type"] == "alert":
                self.last = {"ok": False, "why": why or str(code), "at": time.time()}
        return sent

    # ---- 때맞춰 (notice.py 가 1분마다 부른다)
    def warn_closing(self, now):
        """기다리는 카드를 한 번 더 울린다: 뜬 지 10분이 지났거나 5분 뒤 닫힐 때. 같은 일의 카드는 합쳐서 한 번.
        그 뒤로는 울리지 않고, '5분 뒤 닫혀요'는 소리 없이 바꿔 쓴다. 줄도 일도 없는 카드는 예전처럼 닫히기 전에만."""
        if not (self.store and self.ready()):
            return
        rows = self.store.q("SELECT * FROM asks WHERE status='pending' ORDER BY id DESC")
        self.warned &= {r["id"] for r in rows}
        rows = [r for r in rows if '"src"' not in (r["more"] or "")]   # 플롭 밖 세션의 카드는 끝 시각이 늘 짧게 밀려 늘 '곧 닫힘'처럼 보인다
        if rows and self.watched(now):   # 보고 있으면 다음 분에 다시 살핀다
            return
        fresh, self.fresh, rung = self.fresh, False, False
        once, gate, groups = notice.prefs()["ask_once"], notifkey.GATE, {}
        for r in rows:
            groups.setdefault((once and self.ask_key(r["id"])) or r["id"], []).append(r)
        for k, group in groups.items():
            soon = [r for r in group if r["expires"] and now < r["expires"] <= now + CLOSE_SEC]
            unsaid = next((r for r in soon if r["id"] not in self.warned), None)
            closing = unsaid or (soon[0] if soon else None)
            if not isinstance(k, str):   # 줄도 일도 없음(또는 끔)
                if unsaid:
                    self._remind(closing, True)
                continue
            again, ids = gate.asks(self.store, now)["again"], [r["id"] for r in group]
            due = any(r["id"] not in again and (r in soon or now - r["created"] >= notifkey.REPEAT_SEC) for r in group)
            if due and not gate.rang_lately(self.store, k, now):
                if fresh and rung:   # 막 켜졌다: 그사이 밀린 카드가 한꺼번에 울리지 않게 하나만 울린다
                    _log("ask", {"level": 1, "key": k}, group[0]["title"], "", False, "다시 켠 뒤 하나로 합침")
                elif self._remind(closing or group[0], closing, hush=False, again=True):
                    rung = True
                else:
                    continue
                gate.rang(self.store, None, now, ids)
            elif unsaid:
                self._remind(closing, True, hush=True)

    def _remind(self, r, closing, **how):
        from store import ask_extra
        if closing:
            self.warned.add(r["id"])
        return self.send("ask", r["title"], "", dict(ask_extra(r, r["more"]), closing=bool(closing), **how))

    def flush_digest(self, now):
        """조용한 시간이 끝났다: 모아 둔 것을 한 장으로."""
        with self.lock:
            held, self.held = self.held, {}
        if not held or not self.ready() or not self.away(now):
            return 0
        parts = []
        if held.get("done"):
            parts.append("끝난 일 %d개" % held["done"])
        if held.get("failed"):
            parts.append("멈춘 일 %d개" % held["failed"])
        rest = sum(v for k, v in held.items() if k not in ("done", "failed"))
        if rest:
            parts.append("다른 소식 %d개" % rest)
        note = {"type": "alert", "priority": 5, "collapse": "night",
                "payload": {"aps": {"alert": {"title": "밤사이 소식", "body": "밤사이 " + " · ".join(parts)}, "sound": SOUND[4],
                                    "interruption-level": "active", "thread-id": "report"}, "level": 4, "nid": "night", "open": "talk"}}
        n = self.badge()
        if n is not None:
            note["payload"]["aps"]["badge"] = n
        return self.deliver(note)

    def test(self):
        return self.send("test", "", "", {"level": 2, "open": "set", "nid": "test"})


def _log(kind, extra, title, text, sent, why, devices=0):
    """notif-1217 push-log 한 줄. 실패해도 보내기는 그대로."""
    with oops.quiet():
        import pushlog
        pushlog.add(kind, level=extra.get("level"), key=extra.get("key"), thread=extra.get("thread"),
                    src=extra.get("agent") or kind, title=title or text, sent=sent, why=why, devices=devices)


PUSH = Push()
