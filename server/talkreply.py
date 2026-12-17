# -*- coding: utf-8 -*-
"""줄 안에서 이어 말하면 그 말 바로 아래에 답하고, 그 아래에 일의 진행을 단다 (talkreply-1204).

계기(2026-12-04 08:03 사용자, 아이폰 줄 화면 "가계북 금박 은은하게 빛나게 하기"):
  결과 아래에 "로고말고 카드 금박에 적용해줘 옆면도"라고 이어 말했는데 plop 이 그 아래에 아무 답도 하지 않고
  맨 위 걸음 줄에 일만 하나 더 붙였다. 바라는 것은 Claude 앱처럼: 말 → 바로 아래 짧은 답 한 줄
  ("~할게요") → 그 아래 맡은 일 이름이 진행 점(하는 중·기다림·끝남)과 함께.

까닭
  1. 대화 AI 지시(talk.md)가 "시키기만 한 말이면 다른 말 없이 `[일로 넘김]` 한 줄만" 이라, plop 의 답은
     "일로 맡겼어요 · 제목" 중계 말이 되고, 새 앱은 중계 말을 그리지 않는다(readable-1203 relay). 규칙으로 바로 일로 간 말도 같다.
  2. 끝난 일에 이어 시키면(followup) 같은 일이 다시 queued 가 되는데, 줄 화면의 경과 줄(flow.flow_items)은 일 하나에
     걸음 하나만, 그것도 지금 상태로만 그렸다. queued 는 아예 빼서 경과 줄이 사라지고, 앱은 맨 위 옛 일 카드(옛 요약 + 빈 고리)만 보였다.

고친 것(낱말 규칙 아님, 모든 말·모든 일에 같은 원칙)
  A. 답 한 줄: 대화 AI 는 일로 넘길 때도 먼저 무엇을 하겠다는지 받아 말하는 한 문장을 쓰고 끝 줄에 `[일로 넘김] 맡길 내용`
     (prompts/talk.md, talkabout·dispatch 줄 맥락 안내). 그 문장이 말풍선 답이 된다.
     - AI 가 답 한 줄 뒤에 내용 없는 `[일로 넘김]` 만 쓰면 받은 말 그대로를 맡길 내용으로 (cut_marks·_talk_split 감쌈).
     - AI 를 거치지 않고 일로 간 말(규칙·mode task·옛 습관대로 넘김 표시만 낸 답)은 뒤에서 가벼운 모델이 한 문장을 지어
       그 자리 말풍선 글로 바꾼다(extra.ack). 모델이 안 되면 짧은 기본 문장. 끝난 뒤 "끝났어요 · …" 로 덮이지 않게 지킨다.
     답 자리 채우기는 줄 화면에서 보낸(줄에 든) 말에만 한다. 첫 화면의 일로 간 말은 예전처럼(움직임이 꼬이지 않게).
  B. 진행 줄: GET /threads/:id 의 경과 줄(kind step)을 일의 "차례(round)" 마다 만든다. 차례 = 처음 맡김 + 끝난 뒤 이어 시킨 것.
     각 차례 걸음은 그 차례를 맡긴 자리(첫 차례는 그 일 카드 뒤, 이어 시킨 차례는 그때의 답 한 줄 뒤)에 붙고
     상태가 바뀌어도 그 자리에 머문다(Claude 앱의 갈래 줄처럼). s: d 끝남 · r 하는 중 · w 차례 기다림 · m 답을 기다림.
     w·m 은 그릴 줄 아는 앱만(GET /threads/:id?steps=2), 옛 앱은 예전처럼 뺀다(옛 앱은 w 를 체크로 그리기 때문).
     더 실린 것: round(차례 번호), sum(끝난 차례의 결과 한 줄), now(하는 중이면 지금 하는 것).
     이어 시킨 차례의 이름은 가벼운 모델이 짓는 짧은 이름(없으면 맡길 내용 앞부분).

기록: kv talkreply_rounds {"<일>": [{"at", "text", "title"?}]} (store.update_job 이 끝난 일을 다시 queued 로 이어 시킬 때).
     옛 이어 시키기는 일 기록의 "결과를 놓고 한 대화에서 이어서 시켰어요" 쪽지로도 찾는다.
끄기: config talkreply {"off": true}. 부분만: {"fill": false}(뒤에서 답 한 줄 짓기), {"rounds": false}(차례별 진행 줄).
남의 파일은 고치지 않고 install 에서 감싼다. server.py 맨 뒤(flow·guard·phone 뒤)에서 install 을 한 번 부른다.
"""
from __future__ import annotations

import oops  # c1-1210
import codex_display
from timeline_read import History, history_for
import json
import re
import sys
import threading
import time

V = 1
ROUNDS = "talkreply_rounds"
ROUND_NOTE = "결과를 놓고 한 대화에서 이어서 시켰어요"
BARE = "⁣talkreply-bare⁣"     # 내용 없는 넘김 표시 자리(받은 말로 바꿈)
FILL_WINDOW = 15 * 60                   # 이만큼 안의 말만 뒤에서 답 한 줄을 짓는다
FILL_MODEL = "haiku"
FILL_TIMEOUT = 40
ACK_MAX = 90
_PROJ_TAG = re.compile(r"\s*\(프로젝트:\s*[^)\n]{1,40}\)\s*$")
_LEAD_NO = re.compile(r"^\s*(?:플롭|plop|Plop|PLOP)\s*[-#]?\s*\d+\s*[:·]?\s*")
_BAD_ACK = re.compile(r"맡겼어요|일 목록|일로 넘|\[|\]|#|\*\*|`|https?://")


def _conf():   # 설정 칸 읽기는 config.part 하나로
    import config
    return config.part("talkreply")


def on(part=None):
    import config
    return config.switch(_conf(), part)


def _err(where, e):
    sys.stderr.write("[hub] talkreply %s: %s %s\n" % (where, type(e).__name__, str(e)[:160]))


def _plain(s, n=None):
    try:
        import flow
        return flow.plain(s, n)
    except Exception:
        t = " ".join(str(s or "").split())
        return t if not n or len(t) <= n else t[:n - 1] + "…"


def _extra(raw):
    if isinstance(raw, dict):
        return dict(raw)
    try:
        v = json.loads(raw or "{}")
    except (TypeError, ValueError):
        v = {}
    return v if isinstance(v, dict) else {}


def talk_jobs(extra):
    """중계 말이 가리키는 일 번호들(moved·trace)."""
    out = []
    for k in ("moved", "trace"):
        tr = extra.get(k)
        if not isinstance(tr, dict):
            continue
        for x in tr.get("jobs") or []:
            try:
                jid = int(x.get("id") if isinstance(x, dict) else x)
            except (TypeError, ValueError, AttributeError):
                continue
            if jid not in out:
                out.append(jid)
    return out


def is_relay(text):
    try:
        import readable
        return readable.is_relay(text)
    except Exception:
        return bool(re.match(r"^\s*(일로 맡겼어요|끝났어요|plop 을 고치는 일로)", str(text or "")))


def short_title(text, n=26):
    """맡길 내용 → 진행 줄 이름(모델 이름이 없을 때). 앞의 일 번호 표시와 붙은 자료를 떼고 첫 문장 앞부분."""
    t = str(text or "").split("\n\n[")[0]
    t = _PROJ_TAG.sub("", t.strip())
    t = _LEAD_NO.sub("", t)
    t = re.split(r"(?<=[.!?])\s|\n", t.strip())[0].rstrip(" .")
    return _plain(t, n)


def clean_ack(s):
    """모델이 지은 답 한 줄을 다듬고, 쓸 수 없으면 None."""
    t = " ".join(str(s or "").split()).strip().strip("\"'“”‘’").strip()
    if not t or len(t) > ACK_MAX or _BAD_ACK.search(t) or not re.search(r"[가-힣]", t):
        return None
    if not re.search(r"[.!?…]$", t):
        t += "."
    return t


def default_ack(follow):
    return "앞 결과에 이어서 할게요." if follow else "바로 시작할게요."


# ------------------------------------------------------------------ 차례(round)
def _recs(store, jid, history=None):
    d = history.records if history else store.get(ROUNDS) or {}
    v = d.get(str(jid)) if isinstance(d, dict) else None
    return [r for r in v if isinstance(r, dict) and r.get("at")] if isinstance(v, list) else []


def add_round(store, jid, text, at=None):
    """끝난 일에 이어 시킨 차례 하나를 적는다."""
    with _rlock:
        d = dict(store.get(ROUNDS) or {})
        lst = [r for r in (d.get(str(jid)) or []) if isinstance(r, dict)]
        lst.append({"at": float(at or time.time()), "text": str(text or "")[:600]})
        d[str(jid)] = lst[-20:]
        if len(d) > 300:
            for k in sorted(d, key=lambda k: max([r.get("at") or 0 for r in d[k]] or [0]))[:len(d) - 300]:
                d.pop(k, None)
        store.set(ROUNDS, d)
        return len(lst) - 1


def set_round_title(store, jid, idx, title):
    with _rlock:
        d = dict(store.get(ROUNDS) or {})
        lst = d.get(str(jid)) or []
        if 0 <= idx < len(lst) and isinstance(lst[idx], dict):
            lst[idx]["title"] = title
            d[str(jid)] = lst
            store.set(ROUNDS, d)
            return True
    return False


def _notes(j):
    n = j.get("notes")
    if isinstance(n, str):
        try:
            n = json.loads(n or "[]")
        except (TypeError, ValueError):
            n = []
    return n if isinstance(n, list) else []


def rounds(store, j, history=None):
    """일 하나의 차례들 [{"i", "start", "end"|None, "text", "title"?, "sum"?}] (오래된 것부터).
    차례 = 처음 맡김 + 끝난 뒤 이어 시킨 것. 끝 = 그 차례 뒤 첫 끝냄(done 표). 아직 안 끝난 차례에 덧붙인 말은 같은 차례."""
    starts = [{"at": float(j.get("created") or 0), "text": "", "first": True}]
    recs = _recs(store, j["id"], history)
    for k, r in enumerate(recs):
        starts.append({"at": float(r["at"]), "text": r.get("text") or "", "title": r.get("title"), "rec": k})
    for x in _notes(j):   # 옛 이어 시키기(기록 전)
        t = str((x or {}).get("t") or "")
        if t.startswith(ROUND_NOTE):
            at = float((x or {}).get("at") or 0)
            if at and not any(abs(at - s["at"]) < 30 for s in starts):
                starts.append({"at": at, "text": t.split(":", 1)[-1].strip()})
    starts.sort(key=lambda s: s["at"])
    rows = history.done[j["id"]] if history else store.q(
        "SELECT at, summary FROM done WHERE job_id=? ORDER BY at", (j["id"],))
    ends = [(float(r["at"]), r["summary"] or "") for r in rows]
    out = []
    for s in starts:
        if out:
            prev = out[-1]
            e = next(((a, sm) for a, sm in ends if prev["start"] <= a < s["at"]), None)
            if e is None:
                continue   # 앞 차례가 끝나기 전에 덧붙인 말: 같은 차례
            prev["end"], prev["sum"] = e
        out.append({"i": len(out) + 1, "start": s["at"], "end": None, "text": s.get("text") or "",
                    "title": s.get("title"), "rec": s.get("rec")})
    if out and j["status"] not in ("queued", "planning", "running", "waiting"):
        last = out[-1]
        e = next(((a, sm) for a, sm in ends if a >= last["start"]), None)
        if e is not None:
            last["end"], last["sum"] = e
    return out




def round_steps(store, j, want_wait=False, history=None):
    """일 하나의 차례별 경과 줄 [(자리 잡을 때, 걸음)]."""
    import dispatch
    title = _plain(j.get("title"), 30) or "일"
    history = history or History(store, [j], ROUNDS)
    rs = rounds(store, j, history)
    out = []
    for k, r in enumerate(rs):
        last = k == len(rs) - 1
        name = title if r["i"] == 1 else (r.get("title") or short_title(r.get("text")) or title)
        st = {"kind": "step", "t": name, "job": j["id"], "round": r["i"]}
        s = j["status"]
        if r["end"] is not None:
            st["s"], st["at"] = "d", r["end"]
            st["took"] = history.took(j["id"], r["start"], r["end"])
            if r.get("sum") and not last:
                st["sum"] = _plain(r["sum"].split(" · ")[0], 90)
        elif not last:
            continue
        elif s in ("running", "planning"):
            st["s"], st["at"] = "r", float(j.get("started") or r["start"]) if r["i"] == 1 else r["start"]
            try:
                proc = dispatch.job_process(j)
                if proc:
                    st["now"] = proc[-1]
            except Exception as _oops_e:
                oops.note(_oops_e)
        elif s == "failed" or (s == "canceled" and (j.get("summary") or j.get("path"))):
            st["s"], st["at"] = "d", float(j.get("finished") or r["start"])
            if s == "failed":
                st["failed"] = True
        elif s == "queued" and want_wait:
            st["s"], st["at"] = "w", r["start"]
        elif s == "waiting" and want_wait:
            st["s"], st["at"] = "m", r["start"]
        else:
            continue
        try:
            f = dispatch.ai_family(j.get("engine"), j.get("model"))
            if f and f != "tool":
                st["ai"] = f
            if last:
                codex_display.annotate(st, j, detail=True)
                meta = dispatch.job_model_meta(j)
                for k in ("ai", "model", "effort"):
                    if meta.get(k) and not st.get(k):
                        st[k] = meta[k]
            else:
                run = history.model(j["id"], r["start"], r["end"])
                if run:
                    rd = {"engine": run["engine"], "model": run["model"]}
                    if dispatch.ai_family(rd.get("engine"), rd.get("model")) == "codex":
                        codex_display.annotate(st, rd, detail=True)
                    meta = dispatch.job_model_meta(rd)
                    for k in ("ai", "model", "effort"):
                        if meta.get(k) and not st.get(k):
                            st[k] = meta[k]
            if st.get("s") in ("r", "w", "m"):
                plan = dispatch.job_plan_steps(store, j)
                if plan:
                    st["plan"] = plan
        except Exception as _oops_e:
            oops.note(_oops_e)
        out.append((r["start"], st))
    return out


def _norm(t):
    return re.sub(r"\s+", "", _PROJ_TAG.sub("", str(t or "").split("\n\n[")[0]))[:200]


def place_steps(items, steps):
    """경과 줄을 그 차례를 맡긴 자리 뒤에 끼운다. 첫 차례는 그 일 카드 뒤(없으면 때 자리),
    이어 시킨 차례는 그때까지의 마지막 말(이어 말한 말에 붙은 답 한 줄) 뒤."""
    base = [it for it in items if it.get("kind") != "step"]
    after = {}     # base 의 몇 번째 뒤 → [걸음]
    tail = []

    def at_of(it):
        try:
            return float(it.get("at")) if it.get("at") is not None else None
        except (TypeError, ValueError):
            return None
    for start, st in sorted(steps, key=lambda x: x[0]):
        idx = None
        if st.get("round") == 1:
            idx = next((k for k, it in enumerate(base) if it.get("kind") == "job" and it.get("id") == st["job"]), None)
            if idx is not None:
                # 그 일을 맡긴 내 말(글이 같거나, 일이 생기기 3분 전부터 직후까지 한 말)이 카드 뒤에 있으면 그 말과 답 뒤로
                card = base[idx]
                ask = _norm(card.get("ask"))
                ca = at_of(card) or start
                own = [k for k, it in enumerate(base) if it.get("kind") == "talk" and it.get("who") == "me"
                       and ((ask and _norm(it.get("text")) == ask) or (at_of(it) is not None and ca - 180 <= at_of(it) <= ca + 5))]
                if own:
                    k = min(own, key=lambda k: abs((at_of(base[k]) or 0) - ca))
                    if k > idx:
                        idx, mine_at = k, at_of(base[k]) or ca
                        while idx + 1 < len(base) and base[idx + 1].get("kind") == "talk" and base[idx + 1].get("who") != "me" \
                                and abs((at_of(base[idx + 1]) or 0) - mine_at) <= 5:
                            idx += 1
        if idx is None:
            for k, it in enumerate(base):
                a = at_of(it)
                if a is not None and a <= start + 2:
                    idx = k
            # 맡긴 자리에 붙은 plop 답 한 줄들(같은 때 생긴 것)까지 넘어간다
            while idx is not None and idx + 1 < len(base) and base[idx + 1].get("kind") == "talk" \
                    and base[idx + 1].get("who") != "me" and (at_of(base[idx + 1]) or 0) <= start + 2:
                idx += 1
        if idx is None:
            tail.append(st)
        else:
            after.setdefault(idx, []).append(st)
    out = []
    for k, it in enumerate(base):
        out.append(it)
        out.extend(after.get(k, []))
    out.extend(tail)
    return out


_rlock = threading.RLock()
FILLER = None


# ------------------------------------------------------------------ 뒤에서 답 한 줄·차례 이름 짓기
FILL_PROMPT = """너는 plop(사용자의 AI 비서 앱)이다. 사용자가 한 말을 plop 이 일로 맡았다. 대화 화면에서 그 말 바로 아래에 붙일 짧은 대답과, 그 아래 진행 줄에 보일 짧은 이름을 쓴다.
- ack: 해요체 한 문장, 45자 안팎. 사용자의 말에서 대상과 바라는 결과를 받아 무엇을 하겠다는지 말한다('~할게요', '~해 볼게요', '~넣을게요' 같은 꼴). 앞서 한 일에 이어서 하는 일이면 그 흐름에 맞게.
  '맡겼어요', '일 목록' 같은 처리 안내, 앱 이름, 일 번호, 방법 설명, 되묻기, 이모지, 따옴표, 마크다운은 쓰지 않는다.
- title: 진행 줄 이름. 무엇을 하는 일인지 20자 안팎 '~하기' 꼴. 앞 일 이름을 되풀이하지 않고 이번에 하는 것만.
사용자가 한 말: {said}
plop 이 맡은 일: {task}
{prev}JSON 하나만 출력한다: {{"ack": "...", "title": "..."}}"""


def parse_fill(text):
    t = str(text or "").strip()
    m = re.search(r"\{.*\}", t, re.S)
    if not m:
        return {}
    try:
        v = json.loads(m.group(0))
    except ValueError:
        return {}
    return v if isinstance(v, dict) else {}


class Filler:
    """중계 말만 남은 답 자리를 한 문장 답으로 바꾸고, 이어 시킨 차례에 이름을 붙인다(하나씩, 뒤에서)."""

    def __init__(self, store, ask):
        self.store, self.ask = store, ask
        self.q, self.cv, self.busy, self.tried = [], threading.Condition(), set(), set()
        threading.Thread(target=self._loop, daemon=True, name="talkreply-fill").start()

    def push(self, item, delay=0):
        if delay:
            threading.Timer(delay, self.push, args=(item,)).start()
            return
        with self.cv:
            if item in self.tried or item in self.q or item in self.busy:
                return
            self.q.append(item)
            self.cv.notify()

    def _loop(self):
        while True:
            with self.cv:
                while not self.q:
                    self.cv.wait()
                item = self.q.pop(0)
                self.busy.add(item)
                self.tried.add(item)
                if len(self.tried) > 2000:
                    self.tried = set(list(self.tried)[-500:])
            try:
                if item[0] == "ack":
                    self.fill_ack(item[1])
                elif item[0] == "title":
                    self.fill_title(item[1], item[2])
            except Exception as e:
                _err("fill", e)
            finally:
                with self.cv:
                    self.busy.discard(item)

    # -- 무엇을 맡았는지·누가 말했는지
    def _said_before(self, tid, at):
        r = self.store.q("SELECT id, role, text, at FROM talk WHERE id<? ORDER BY id DESC LIMIT 1", (int(tid),))
        if not r or r[0]["role"] != "me" or abs(float(at) - float(r[0]["at"] or 0)) > 15:
            return None
        return _PROJ_TAG.sub("", str(r[0]["text"] or "").split("\n\n[")[0].strip()).strip()

    def _task_line(self, jid, at=None):
        """(일, 이어 시킨 차례|None, 모델에게 줄 '맡은 일' 글). 이 말 무렵 시작된 둘째 이후 차례가 있으면 이어 하는 일."""
        j = self.store.job(int(jid)) or {}
        follow = None
        if j:
            at = float(at or time.time())
            for r in rounds(self.store, j):
                if r["i"] > 1 and at - 5 <= r["start"] <= at + 600:
                    follow = r
        if follow:
            return j, follow, "앞서 한 일 '%s'에 이어서: %s" % (_plain(j.get("title"), 40), _plain(follow.get("text"), 300))
        return j, None, "%s (%s)" % (_plain(j.get("title"), 60), _plain(_PROJ_TAG.sub("", str(j.get("raw") or "")), 300))

    def _model(self, jid, said, task, prev=""):
        if not self.ask:
            return {}
        p = FILL_PROMPT.format(said=_plain(said, 400) or "(말 없음)", task=task, prev=prev)
        try:
            return parse_fill(self.ask(int(jid), p))
        except Exception as e:
            _err("model", e)
            return {}

    def fill_ack(self, tid):
        st = self.store
        r = st.q("SELECT id, role, text, at, done, extra FROM talk WHERE id=?", (int(tid),))
        if not r or r[0]["role"] == "me" or not r[0]["done"]:
            return
        r = r[0]
        ex = _extra(r["extra"])
        if ex.get("ack") or not is_relay(r["text"]):
            return
        jobs = talk_jobs(ex)
        said = self._said_before(r["id"], r["at"])
        if not jobs or said is None:
            return
        j, follow, task = self._task_line(jobs[0], r["at"])
        got = self._model(jobs[0], said, task)
        ack = clean_ack(got.get("ack")) or default_ack(bool(follow))
        if follow and not follow.get("title"):
            t = _plain(got.get("title"), 26)
            if t and not _BAD_ACK.search(t):
                if follow.get("rec") is not None:
                    set_round_title(st, jobs[0], follow["rec"], t)
                else:   # 옛 쪽지로 찾은 차례: 기록으로 옮겨 이름을 붙인다
                    idx = add_round(st, jobs[0], follow.get("text"), at=follow["start"])
                    set_round_title(st, jobs[0], idx, t)
        # 다시 읽어 그사이 바뀐 것(사람이 옮김 등)이 없을 때만
        r2 = st.q("SELECT text, extra FROM talk WHERE id=?", (int(tid),))
        if not r2:
            return
        ex2 = _extra(r2[0]["extra"])
        if ex2.get("ack") or not is_relay(r2[0]["text"]):
            return
        ex2["ack"] = {"text": ack, "by": "model" if clean_ack(got.get("ack")) else "default", "v": V}
        st.set_talk(int(tid), ack, done=True, extra=ex2)

    def fill_title(self, jid, idx):
        st = self.store
        rs = _recs(st, jid)
        if not (0 <= idx < len(rs)) or rs[idx].get("title"):
            return
        j = st.job(int(jid)) or {}
        got = self._model(jid, rs[idx].get("text") or "", "앞서 한 일 '%s'에 이어서: %s" % (_plain(j.get("title"), 40), _plain(rs[idx].get("text"), 300)))
        t = _plain(got.get("title"), 26)
        if not t or _BAD_ACK.search(t):
            t = short_title(rs[idx].get("text"))
        if t:
            set_round_title(st, jid, idx, t)
            st.changed()

    def scan(self, window=FILL_WINDOW, in_thread=True, limit=15):
        """최근 중계 말 가운데 바로 앞이 사람 말인 것(= 그 말의 답 자리)을 찾아 줄에 넣는다.
        줄에 든 말만 본다: 첫 화면(물방울)은 일로 간 말을 제 움직임으로 보여 주므로 글을 늦게 바꾸면 움직임이 꼬일 수 있다.
        줄에 아직 안 든 말은 건너뛰고(표시 안 함) 다음에 다시 본다."""
        st = self.store
        rows = st.q("SELECT id, role, text, at, done, extra FROM talk WHERE role!='me' AND done=1 AND at>? ORDER BY id DESC LIMIT ?",
                    (time.time() - window, int(limit)))
        if in_thread and rows:
            got = {r["ref"] for r in st.q("SELECT ref FROM thread_items WHERE kind='talk' AND ref IN (%s)" % ",".join("?" * len(rows)),
                                          tuple(r["id"] for r in rows))}
            rows = [r for r in rows if r["id"] in got]
        for r in rows:
            if ("ack", r["id"]) in self.tried or not r["extra"] or not is_relay(r["text"]):
                continue
            ex = _extra(r["extra"])
            if ex.get("ack") or not talk_jobs(ex):
                continue
            if self._said_before(r["id"], r["at"]) is None:
                self.tried.add(("ack", r["id"]))
                continue
            self.push(("ack", r["id"]))


# ------------------------------------------------------------------ 붙이기
def install(srv):
    store, worker = srv.STORE, srv.WORKER
    import worker as worker_mod
    tl = threading.local()

    # A-1. 끝난 일에 이어 시킬 때 차례를 적는다 (서버 /jobs/:id followup, 결과로 대화, carryon 모두 store.update_job 을 지난다)
    raw_update = store.update_job

    def update_job(jid, quiet=False, **f):
        rec = None
        try:
            if f.get("status") == "queued" and isinstance(f.get("followup"), str) and f["followup"].strip():
                j = store.job(int(jid))
                if j and (j["status"] == "done" or (j["status"] in ("canceled", "failed") and (j.get("summary") or j.get("path")))):
                    rec = (int(jid), f["followup"])
        except Exception as e:
            _err("round", e)
        out = raw_update(jid, quiet=quiet, **f)
        if rec:
            try:
                idx = add_round(store, rec[0], rec[1])
                if on("fill") and filler:
                    filler.push(("title", rec[0], idx), delay=6)   # 답 한 줄을 지을 때 함께 지으면 그쪽이 먼저 채운다
            except Exception as e:
                _err("round add", e)
        return out
    store.update_job = update_job

    # A-2. 답 한 줄 뒤에 내용 없는 넘김 표시만 있으면 받은 말 그대로를 맡길 내용으로
    raw_cut = worker_mod.cut_marks

    def cut_marks(text):
        t = str(text or "")
        if on():
            lines = t.split("\n")
            marks = getattr(worker_mod, "MARKS", ("[일로 넘김]", "[플롭 피드백]"))
            # `[일로 넘김] [따로]` 처럼 [따로] 만 붙은 줄도 내용 없는 표시다. 못 알아보면 일이 안 생기고 표시가 남는다(12-17 점검 높음 20)
            bare = lambda ln: " ".join(ln.replace("[따로]", " ").split()) in marks
            body = [ln for ln in lines if ln.strip() and not bare(ln)]
            if body and any(bare(ln) for ln in lines):
                t = "\n".join((ln.strip() + " " + BARE) if bare(ln) else ln for ln in lines)
        return raw_cut(t)
    worker_mod.cut_marks = cut_marks

    raw_split = worker._talk_split

    def _talk_split(reply, q, src, ans, cuts, routed):
        if any(p == BARE or p.endswith(BARE) for _, p in cuts or []):
            att_mark = getattr(worker_mod, "ATT_MARK", "\n\n[첨부]\n")
            body = _PROJ_TAG.sub("", str(q).split(att_mark)[0].strip()).strip() or str(q).split(att_mark)[0].strip()
            cuts = [(m, body if (p == BARE or p.endswith(BARE)) else p) for m, p in cuts]
        return raw_split(reply, q, src, ans, cuts, routed)
    worker._talk_split = _talk_split

    # A-3. 뒤에서 답 한 줄 짓기
    filler = None
    if on("fill"):
        rw = getattr(worker, "_gate_rewrite", None)

        def ask(jid, prompt):
            if not rw:
                return None
            cat = (store.job(jid) or {}).get("cat")
            c = {"engine": _conf().get("engine") or "claude", "model": _conf().get("model") or FILL_MODEL, "timeout": FILL_TIMEOUT}
            return rw(jid, c, cat=cat)(prompt)
        filler = Filler(store, ask)
        global FILLER
        FILLER = filler

        def backfill():   # 켜기 전에 남은 줄 안 답 자리(3시간 안)를 한 번 채운다
            time.sleep(25)
            try:
                filler.scan(window=3 * 3600, in_thread=True, limit=40)
            except Exception as e:
                _err("backfill", e)
        threading.Thread(target=backfill, daemon=True, name="talkreply-backfill").start()
        later = [None]
        slock = threading.Lock()

        def run_scan():
            with slock:
                later[0] = None
            try:
                if on("fill"):
                    filler.scan()
            except Exception as e:
                _err("scan", e)

        def poke():   # 바뀔 때마다 부르지만, 몰리면 0.6초 뒤 한 번만 본다
            with slock:
                if later[0] is not None:
                    return
                later[0] = threading.Timer(0.6, run_scan)
                later[0].daemon = True
                later[0].start()
        store.listeners.append(poke)

    # A-4. 답 한 줄이 끝난 뒤 "끝났어요 · …" 로 덮이지 않게 (talkroute._settle 은 일이 끝나면 그 줄 글을 바꾼다)
    raw_set_talk = store.set_talk

    def set_talk(tid, text, done=False, failed=False, quiet=False, extra=None):
        try:
            if done and isinstance(extra, dict) and isinstance(extra.get("ack"), dict) and extra["ack"].get("text") \
                    and is_relay(text) and not failed:
                text = extra["ack"]["text"]
        except Exception as _oops_e:
            oops.note(_oops_e)
        return raw_set_talk(tid, text, done=done, failed=failed, quiet=quiet, extra=extra)
    store.set_talk = set_talk

    # B. 줄 화면: 차례별 진행 줄
    try:
        import flow
        raw_items = flow.flow_items

        def flow_items(st, tid, items):
            out = raw_items(st, tid, items)
            if not on("rounds"):
                return out
            try:
                steps = []
                want = bool(getattr(tl, "steps2", False))
                jobs = flow._jobs(st, tid)
                history = history_for(st, tid, jobs, ROUNDS)
                for j in jobs:
                    steps.extend(round_steps(st, j, want_wait=want, history=history))
                return place_steps(out, steps)
            except Exception as e:
                _err("rounds", e)
                return out
        flow.flow_items = flow_items
    except Exception as e:
        _err("flow", e)

    def wrap_one(raw):
        def r_one(h, qs, tid):
            v = (qs.get("steps") or [""])[0] if isinstance(qs, dict) else ""
            tl.steps2 = str(v) in ("2", "3")   # COMPAT(steps=2 를 안 보내는 옛 앱엔 w·m 을 뺌)
            try:
                return raw(h, qs, tid)
            finally:
                tl.steps2 = False
        return r_one

    for i, r in enumerate(srv.ROUTES):
        if r[0] == r"/threads/(\d+)" and r[1] == "GET":
            srv.ROUTES[i] = (r[0], r[1], wrap_one(r[2])) + tuple(r[3:])
    return True
