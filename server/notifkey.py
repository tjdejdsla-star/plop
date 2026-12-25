# -*- coding: utf-8 -*-
"""알림 한 줄에 열쇠 하나 (notif-1217). 칸 나누기·묶기·푸시 거르기가 모두 이 열쇠를 같이 쓴다.

열쇠: 줄(thread)이 있으면 "t:<줄>", 없으면 "s:<보낸 곳>|<제목 꼴>|<날짜>"(제목 꼴 = 첫 줄에서 숫자·시각을 # 로 지운 것).
같은 열쇠가 다시 오면 새 줄을 쌓지 않고 그 줄을 갈아 끼우고 횟수(n)만 올린다. 저장된 글은 지우거나 고치지 않는다(읽을 때 묶는다).

칸(place):
  me   누를 단추나 답할 말이 있는 것(확인 카드, 답을 기다리는 글, 내 차례 줄)
  new  맡긴 줄의 결과(줄 하나에 한 줄)
  news 할 일 없는 경고(단추·답 없는 alert). 푸시(그날 처음) + plop 대화에 한 줄(flow.talk_news)
  log  정해진 보고(Mac 정리·하루 정리 같은 글), 조용한 보고(quiet·등급 5), 뒤처리 일, 소식을 끈 때의 글.
       알리지 않고 기록만(그 기능 화면·에이전트 화면에서 본다)
  (12-17 사용자 결정: 알림 탭을 없앤다. 그래서 기본은 경고만 news 이고 보고 글은 log)
  none 내가 쓴 말, 되받음

기다림 알림(끝 시각 ttl 이 있는 alert): 기다림이 끝났다는 신호가 오면 거둔다(status "settled", 읽음, 칸 log. 지우지 않음).
  신호 = 보낸 쪽의 POST /agent/settle {agent, nid} · 같은 nid 의 새 기다림 알림 · 끝 시각이 지남(store.expire_msgs).

설정 notify.news_view: "alerts"(기본, 경고만 news) | "group"(보고 글도 news, 보낸 곳 × 날짜 한 줄) | "brief"(하루 정리 한 장) | "off"
설정 notify.ring: 소식 가운데 울릴 것 [{"agent": 보낸 곳(빈 값이면 아무나), "re": 제목 정규식}]. 없으면 mine/notify_ring.json.
설정 notify.fold: false 면 state.msgs 를 묶지 않는다(되돌리기용).
"""
from __future__ import annotations
import oops
from contextlib import suppress
import json, os, re, threading, time
from datetime import datetime
import config

NEWS_VIEWS = ("alerts", "group", "brief", "off")
REPEAT_SEC = 600            # 같은 열쇠의 푸시는 10분에 한 번
ASK_KV = "push.ask"         # 확인 카드를 울린 기록(Gate.asks)
OUTSIDE = ("claude-code", "codex")   # ai_hook 이 보내는 밖 AI 글
KIDS = 30                   # 묶인 것 가운데 내려 보낼 수
AFTERCARE = set()           # 뒤처리 일 종류. 그 일을 만드는 쪽이 aftercare(kind) 로 알린다
BRIEF_NID = "brief-"        # 하루 정리 한 장(daily.py)의 nid 머리
SETTLED = "settled"         # 거둔 기다림 알림의 status. 확인했어요를 누른 것과 같이 읽음, 칸은 log


def aftercare(kind):
    AFTERCARE.add(str(kind))
    return kind


_NUM = re.compile(r"\d+(?:[.,:]\d+)*")


def shape(text, n=50):
    s = str(text or "").strip().split("\n")[0]
    return " ".join(_NUM.sub("#", s).split())[:n]


def day_of(ts):
    return datetime.fromtimestamp(float(ts or time.time())).strftime("%Y-%m-%d")


def key(thread=None, src="", text="", at=None):
    if thread:
        return "t:%d" % int(thread)
    return "s:%s|%s|%s" % (src or "-", shape(text), day_of(at))


# ------------------------------------------------------------ 설정
@oops.give(dict)
def _notify_conf():
    return config.get().get("notify") or {}


def news_view(conf=None):
    v = (conf if conf is not None else _notify_conf()).get("news_view")
    return v if v in NEWS_VIEWS else "alerts"


def fold_on(conf=None):
    return (conf if conf is not None else _notify_conf()).get("fold") is not False


def ring_rules(conf=None):
    v = (conf if conf is not None else _notify_conf()).get("ring")
    if not isinstance(v, list):
        try:
            path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mine", "notify_ring.json")
            with open(path, encoding="utf-8") as f:
                v = json.load(f)
        except (OSError, ValueError):
            v = []
    out = []
    for r in v if isinstance(v, list) else []:
        if isinstance(r, dict) and isinstance(r.get("re"), str):
            with suppress(re.error):
                out.append((str(r.get("agent") or ""), re.compile(r["re"])))
    return out


def rings(agent, text, rules=None):
    for a, rx in (ring_rules() if rules is None else rules):
        if (not a or a == agent) and rx.search(str(text or "")):
            return True
    return False


# ------------------------------------------------------------ 밖 AI 기다림 글 (읽을 때만 바꿈. 저장된 글은 그대로)
_WAIT = re.compile(r"^(?P<head>.+? 가 답을 기다려요 · [^\n]+?)(?:: (?P<say>[^\n]+?))?(?P<tail> \(plop 터미널\))?$")
_ASK = (re.compile(r"^Claude needs your permission to use (.+)$"), re.compile(r"^(.+) 쓰기를 허락해 주세요$"))
_IDLE = ("Claude is waiting for your input", "입력을 기다려요")
_HAN = re.compile(r"[가-힣]")


def asking(tool):
    """도구 이름 → '명령을 실행해도 되는지 묻고 있어요'. 확인 카드 제목(worker.describe_ask)을 그대로 바꿔 쓴다."""
    try:
        import worker
        title = str(worker.describe_ask(str(tool), {})[1] or "")
    except Exception:
        title = ""
    t = re.sub(r"^이 ", "", title.strip())
    return t[:-3] + "되는지 묻고 있어요" if t.endswith("될까요") else "허락을 묻고 있어요"


def wait_text(text):
    """'Claude Code 가 답을 기다려요 · plop: Claude needs your permission to use Bash'
    → 'Claude Code 가 답을 기다려요 · plop' + 밑줄 '명령을 실행해도 되는지 묻고 있어요'. 모르는 영어는 '답을 기다리고 있어요' + 원문."""
    m = _WAIT.match(str(text or ""))
    if not m:
        return text
    head = m["head"] + (m["tail"] or "")
    say = (m["say"] or "").strip()
    hit = _ASK[0].match(say) or _ASK[1].match(say)
    if hit:
        return head + "\n" + asking(hit.group(1))
    if say in _IDLE:
        return head + "\n입력을 기다리고 있어요"
    if not say:
        return head
    if _HAN.search(say):
        return head + "\n" + say
    return head + "\n답을 기다리고 있어요\n\n원문: " + say


# ------------------------------------------------------------ 칸
def is_brief(m):
    return str(m.get("nid") or "").startswith(BRIEF_NID)


def msg_place(m, view=None):
    """msg_public 꼴 사전 하나의 칸."""
    if m.get("from") != "agent" or m.get("kind") == "reply":
        return "none"
    if m.get("waiting"):
        return "me"
    if m.get("quiet") or m.get("level") == 5 or m.get("kind") == "ask" or m.get("status") in (SETTLED, "closed"):
        return "log"
    view = view or news_view()
    if view == "off":
        return "log"
    if view == "brief" and m.get("kind") != "alert" and not is_brief(m):
        return "log"
    if view == "alerts" and m.get("kind") != "alert":
        return "log"
    return "news"


def msg_key(m):
    """열쇠(원칙) — 보낸 곳 + 제목 꼴 + 날짜. 소식 칸 묶음은 group_key."""
    if m.get("day") and not m.get("ts"):   # 날짜가 이미 적혀 있으면 시각으로 되돌렸다가 다시 날짜로 바꾸지 않는다
        return "s:%s|%s|%s" % (m.get("agent") or "-", shape(m.get("text")), m["day"])
    return key(src=m.get("agent"), text=m.get("text"), at=_ts(m))


def group_key(m, place, view):
    if place != "news":
        return None
    if m.get("kind") == "alert" or view != "group":
        return msg_key(m)
    return "g:%s|%s" % (m.get("agent") or "-", m.get("day") or day_of(_ts(m)))


def _ts(m):
    if m.get("ts"):
        return m["ts"]
    try:
        return datetime.strptime("%s %s" % (m["day"], m["at"]), "%Y-%m-%d %H:%M").timestamp()
    except (KeyError, ValueError, TypeError):
        return time.time()


def fold(msgs, view=None, keep=60, on=True):
    """msgs(오래된 것 → 새 것)에 place·key·n 을 달고, 소식 칸은 같은 묶음 열쇠끼리 가장 새 것 하나로 합친다.
    합친 줄: id·글·시각은 가장 새 것, unread 는 하나라도 안 읽었으면, kids 는 묶인 앞선 것 최근 30개(새 것 먼저)."""
    view = view or news_view()
    rows, by = [], {}
    for m in msgs:
        d = dict(m)
        d["place"] = msg_place(d, view)
        d["key"] = msg_key(d) if d["place"] != "none" else None
        d["n"] = 1
        g = group_key(d, d["place"], view) if on else None
        if g is None:
            rows.append(d)
            continue
        old = by.get(g)
        if old is None:
            by[g] = d
            rows.append(d)
            continue
        kid = {"id": old["id"], "day": old.get("day"), "at": old.get("at"), "text": str(old.get("text") or "").split("\n")[0][:80]}
        d["kids"] = ([kid] + (old.get("kids") or []))[:KIDS]
        d["n"] = old["n"] + 1
        if old.get("unread"):
            d["unread"] = True
        if view == "group" and d.get("kind") != "alert":
            d["key"] = g
        rows[rows.index(old)] = None
        rows.append(d)
        by[g] = d
    rows = [r for r in rows if r is not None]
    return rows[-keep:] if keep else rows


def folded(store, scan=400):
    """최근 scan 개를 묶은 줄 모두. 화면 상태(state.msgs)와 대화의 소식 줄(flow.talk_alerts)이 같은 것을 나눠 쓴다. 고치지 말 것."""
    make = lambda: fold(store.msg_list(n=scan), keep=0)
    kept = getattr(store, "kept", None)
    return kept("msgs.fold.%d" % scan, make, ttl=15) if kept else make()   # 15초: 끝 시각이 지난 기다림이 낡아 보이지 않게


def fold_store(store, keep=60, scan=400):
    """state.msgs: 최근 scan 개를 읽어 묶고 keep 줄을 돌려준다. notify.fold=false 면 예전처럼 최신 keep 개."""
    conf = _notify_conf()
    if not fold_on(conf):
        return [dict(m, place=msg_place(m, news_view(conf)), key=msg_key(m), n=1) for m in store.msg_list(n=keep)]
    rows = folded(store, scan)
    return [dict(m) for m in (rows[-keep:] if keep else rows)]


def is_aftercare(store, jid):
    if not (store and jid and AFTERCARE):
        return False
    try:
        r = store.q("SELECT kind FROM jobs WHERE id=?", (int(jid),))
        return bool(r) and r[0]["kind"] in AFTERCARE
    except Exception:
        return False


def done_place(store, d):
    """state.done 한 줄의 칸: 뒤처리 일 → log, 나머지 → new."""
    return "log" if is_aftercare(store, d.get("id")) else "new"


# ------------------------------------------------------------ 푸시 거르기
class Gate:
    """보낸 푸시의 열쇠를 기억해 되풀이를 거른다(메모리, 서버를 다시 켜면 비움)."""

    def __init__(self):
        self.lock = threading.Lock()
        self.sent = {}          # 열쇠 → (시각, 종류)

    def push_key(self, kind, extra, title, text, now):
        if extra.get("thread"):
            return key(thread=extra["thread"])
        if kind == "msg":
            return key(src=extra.get("agent"), text=text, at=now)
        return key(src=kind, text=title, at=now)

    def check(self, store, kind, level, extra, title, text, now, rules=None, news_always=False):
        """(보냄, 까닭, 열쇠). 등급 1·2 는 늘 보냄(끌 수 없음).
        rewrite(앞 알림을 소리 없이 바꿔 쓰기)는 새 알림이 아니라 거르지 않는다.
        news_always: 사용자가 설정에서 소식을 '늘'로 고른 경우만 소식도 울린다(기본 away 는 울리지 않음)."""
        k = self.push_key(kind, extra, title, text, now)
        if level <= 2 or kind in ("ask", "turn", "test") or extra.get("rewrite"):
            return True, "", k
        with self.lock:
            last = self.sent.get(k)
        if kind == "done":
            if extra.get("after") or is_aftercare(store, extra.get("id")):
                return False, "뒤처리 일", k
            if last and now - last[0] < REPEAT_SEC:
                return False, ("내 차례 뒤 끝남" if last[1] in ("ask", "turn", "msg1") else "10분 안 되풀이"), k
            return True, "", k
        if kind == "msg":
            mk = str(extra.get("kind") or "")
            if mk == "alert" or level == 3:
                if last:   # 열쇠에 날짜가 들어 있어 '그날 처음'만
                    return False, "오늘 이미 같은 경고", k
                return True, "", k
            outside_done = level == 4 and str(extra.get("agent") or "") in OUTSIDE   # 밖 Claude·Codex 의 끝남은 끝남처럼(10분 한 번)
            if not outside_done and not (news_always and level == 6) and not rings(extra.get("agent"), text, rules):
                return False, "소식은 울리지 않음", k
        if last and now - last[0] < REPEAT_SEC:
            return False, "10분 안 되풀이", k
        return True, "", k

    def mark(self, k, kind, level, now):
        tag = "msg1" if kind == "msg" and level <= 2 else kind
        with self.lock:
            self.sent[k] = (now, tag)
            if len(self.sent) > 2000:   # 하루 지난 것 버림
                self.sent = {a: b for a, b in self.sent.items() if now - b[0] < 86400}

    # ---- 확인 카드: 같은 일은 10분에 한 번만 울린다. 서버를 다시 켜도 셈이 이어지게 store 에 적는다
    def asks(self, store, now):
        """{"rang": {열쇠: 마지막에 울린 시각}, "again": [다시 울림을 마친 카드 번호]}"""
        d = store.get(ASK_KV)
        if d is None:   # 이 규칙이 처음 켜졌다: 그 전부터 오래 기다린 카드는 예전 규칙으로 이미 울렸다
            d = {"rang": {}, "again": [r["id"] for r in store.q("SELECT id FROM asks WHERE status='pending' AND created<=?", (now - REPEAT_SEC,))]}
            store.set(ASK_KV, d)
        return d

    @oops.give(False)   # 읽지 못하면 놓치지 않게 울린다
    def rang_lately(self, store, k, now):
        return 0 <= now - self.asks(store, now)["rang"].get(k, 0) < REPEAT_SEC

    def rang(self, store, k, now, again=()):
        """열쇠 k 가 방금 울렸다(None 이면 again 만). again: 다시 울림을 마친 카드 번호들."""
        with self.lock:
            d = self.asks(store, now)
            times = {a: t for a, t in d["rang"].items() if 0 <= now - t < REPEAT_SEC}
            if k:
                times[k] = now
            live = {r["id"] for r in store.q("SELECT id FROM asks WHERE status='pending'")}
            store.set(ASK_KV, {"rang": times, "again": sorted(live & {*d["again"], *again})})


GATE = Gate()
