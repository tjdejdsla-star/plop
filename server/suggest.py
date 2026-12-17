# -*- coding: utf-8 -*-
"""제안 (v1.16). 사용자가 원할 만한 새 자료를 plop 이 알아서 인터넷에서 찾아 '프로젝트 > 제안' 에 올린다.

- 무엇을 보고 고르나: 나를 기억하기(aboutme)에 적힌 것, 최근 2주에 보낸 말, 요즘 일의 주제,
  그리고 제안에 남긴 손짓(보관 = 이런 것 더, 관심 없음 = 이런 것 덜).
- 누가 찾나: 인터넷 조사를 잘하는 AI(route 의 research + web). 한도가 찬 AI 는 건너뛴다.
- 언제: 매일 한 번(기본 07:30, 설정 suggest.at 또는 POST /suggest/settings). "제안 찾아 줘"라고 하면 지금.
  예약 목록에는 줄을 만들지 않는다. 말은 예약 조각의 commands 에 붙여 AI 없이 알아듣는다.
- 알리기: 새 제안이 있으면 메신저 '플롭'으로 조용히(소리 없이) 한 줄. 화면은 GET /suggest 를 그린다.
- 지키는 것: 받은 글의 원문은 AI 에게 짧게(한 줄 80자)만 넘기고, 비밀번호·학번 같은 것이 보이는 줄은 빼고 넘긴다.
  검색어에 이름 같은 개인정보를 넣지 말라고 지시한다. 무엇을 열거나 설치하지 않는다(주소만 보여 준다).
- 적용 묻기(1.16.5): 찾을 때·더 알아볼 때 AI 가 "이 자료로 바로 해 볼 일" 한 줄(apply)을 같이 낸다. plop 은 그 가운데 하나를
  확인 칸의 카드로 "이렇게 적용해 볼까요?" 하고 묻고(찾을 때는 하루 ask_max 개, 기본 1개. 더 알아봐 달라고 한 것은 늘),
  "적용하기"를 누르면 그 줄을 자료 주소와 함께 일로 맡긴다. 답은 예약 조각의 reply_hooks 로 받는다(일반 부탁으로 새지 않게).
  화면에서 바로 POST /suggest/:id/apply {line} 해도 같다. 맡긴 일의 진행은 제안의 applied.state(하는 중|끝남|안 됨)로 보인다.
주소: GET /suggest(new·kept·hidden), GET /suggest/page(한 장짜리 화면), POST /suggest/run, POST /suggest/:id/(open|keep|unkeep|hide|unhide|more|later),
      POST /suggest/:id/apply {line?, note?}, POST /suggest/settings {on, at, n, ask_max}. state.suggest = {n, busy, on}.
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import html, json, os, re, threading, time
from datetime import datetime
from urllib.parse import urlsplit, urlunsplit, parse_qsl, urlencode

import config
import when

DEFAULT_AT = "07:30"
DEFAULT_N = 5
KEY = "suggest"
KINDS = ("글", "영상", "도구", "소식", "자료")
KEEP_NEW = 7 * 86400          # 새 제안은 일주일 지나면 목록에서 내린다
MAX_ITEMS = 150               # 저장해 두는 제안 수 (오래된 것·숨긴 것부터 지운다)
MAX_SEEN = 400                # 다시 내놓지 않을 주소 수
SHOW_NEW = 8                  # 화면의 "새로" 칸에 보이는 수 (끝없이 늘어나지 않게)
SHOW_KEPT = 30
MORE_STALE = 15 * 60          # 이만큼 지나도 '알아보는 중'이면 끊긴 것으로 본다 (서버를 다시 켰을 때 등)
MORE_MAX = 4000
ASK_TTL = 2 * 86400           # 적용 묻는 카드는 이틀 지나면 저절로 내려간다
APPLY_MAX = 160
_more_gate = threading.BoundedSemaphore(2)   # 더 알아보기는 한 번에 둘까지

_END = r"[\s.!~?？요]*$"
_C_RUN = re.compile(r"^(새\s*|오늘\s*)?(제안|읽을\s*거리|볼\s*거리)\s*(을|를|좀)?\s*(새로\s*|지금\s*|다시\s*)?(찾아|골라|가져와|구해)\s*(줘|주세요|봐|와)?" + _END)
_C_SHOW = re.compile(r"^(오늘\s*|새\s*)?(의\s*)?제안\s*(은|이)?\s*(목록|뭐\s*있어|뭐야|보여\s*(줘|주세요)|알려\s*(줘|주세요))?" + _END)
_C_OFF = re.compile(r"^제안\s*(는|은|을|를)?\s*(이제\s*)?(꺼|끄|그만|그만해|멈춰|보내지\s*마|찾지\s*마)\s*(줘|주세요)?" + _END)
_C_ON = re.compile(r"^제안\s*(는|은|을|를)?\s*(다시\s*)?(켜|시작해|보내|찾아\s*줘\s*매일)\s*(줘|주세요)?" + _END)
_C_AT = re.compile(r"^제안\s*(?:는|은|을|를)?\s*(?:시간\s*)?(?:을|를)?\s*(.{2,40}?)\s*(?:으로|로|에)\s*(?:바꿔|옮겨|해|맞춰|보내|받을래|받고\s*싶어)\s*(?:줘|주세요)?" + _END)

_lock = threading.RLock()
_busy = threading.Event()


_STORE = [None]


def conf():
    """config.json 의 suggest 에 화면에서 바꾼 것(kv suggest_conf)을 덮는다."""
    c = config.get().get("suggest")
    c = dict(c) if isinstance(c, dict) else {}
    try:
        if _STORE[0] is not None:
            c.update(_STORE[0].get(KEY + "_conf") or {})
    except Exception as _oops_e:
        oops.note(_oops_e)
    return c


def _one(s, n):
    s = " ".join(str(s or "").split())
    return s if len(s) <= n else s[:n - 1] + "…"


# ------------------------------------------------------------ 저장
def _load(store):
    d = store.get(KEY) or {}
    d.setdefault("items", [])
    d.setdefault("seen", [])
    d.setdefault("more", {})
    d.setdefault("less", {})
    d.setdefault("next_id", 1)
    for it in d["items"]:
        if it.get("status") == "asked":   # 예전(1.16.0)의 '더 알아보라고 맡김'은 이제 보관과 같다
            it["status"] = "kept"
    return d


def _save(store, d):
    now = time.time()
    for it in d["items"]:
        if it.get("status") == "new" and now - (it.get("at") or 0) > KEEP_NEW:
            it["status"] = "old"
    if len(d["items"]) > MAX_ITEMS:
        rank = {"hidden": 0, "old": 1, "asked": 2, "new": 3, "kept": 4}
        d["items"].sort(key=lambda i: (rank.get(i.get("status"), 1), i.get("at") or 0))
        d["items"] = d["items"][len(d["items"]) - MAX_ITEMS:]
        d["items"].sort(key=lambda i: i.get("at") or 0)
    d["seen"] = d["seen"][-MAX_SEEN:]
    store.set(KEY, d)
    store.changed()


def norm_url(u):
    """같은 글을 두 번 내놓지 않게 주소를 고르게 만든다 (utm 같은 꼬리, 끝의 /, # 뒤를 뺀다)."""
    try:
        p = urlsplit(str(u).strip())
    except ValueError:
        return ""
    if p.scheme not in ("http", "https") or not p.netloc:
        return ""
    q = [(k, v) for k, v in parse_qsl(p.query, keep_blank_values=True) if not re.match(r"^(utm_|fbclid|gclid|ref$|ref_src|si$|feature$)", k)]
    host = p.netloc.lower()
    if host.startswith("www."):
        host = host[4:]
    if host == "youtu.be":
        return "https://youtube.com/watch?v=" + p.path.strip("/")
    return urlunsplit(("https", host, p.path.rstrip("/") or "/", urlencode(q), ""))


def public(it):
    out = {k: it.get(k) for k in ("id", "title", "why", "url", "source", "kind", "topic", "status", "by")}
    out["seen"] = bool(it.get("seen"))
    out["at"] = it.get("at")
    out["day"] = time.strftime("%Y-%m-%d", time.localtime(it.get("at") or 0))
    m = it.get("more_res")
    if isinstance(m, dict):
        if m.get("state") == "busy" and time.time() - (m.get("at") or 0) > MORE_STALE:
            m = {"state": "failed", "fail": "답이 오지 않았어요. 다시 눌러 주세요.", "at": m.get("at")}
        out["more"] = {k: m.get(k) for k in ("state", "text", "by", "fail", "at", "apply")}
    if it.get("apply"):
        out["apply"] = it["apply"]
    off = it.get("offer")
    if isinstance(off, dict) and off.get("line"):
        out["offer"] = {"line": off["line"], "state": off.get("state") or "asked", "at": off.get("at")}
    ap = it.get("applied")
    if isinstance(ap, dict) and ap.get("line"):
        out["applied"] = dict(ap, **_job_state(ap.get("jobs") or []))
    return out


_JOBS = [None]   # store (public 이 맡긴 일의 상태를 읽을 때)


def _job_state(ids):
    """맡긴 일들의 지금 상태. → {state: running|done|failed|gone, summary?}"""
    st = _JOBS[0]
    if st is None or not ids:
        return {"state": "running" if ids else "sent"}
    try:
        rows = st.q("SELECT id,status,summary,error FROM jobs WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(int(i) for i in ids))
    except Exception:
        return {"state": "running"}
    if not rows:
        return {"state": "gone"}
    ss = [r["status"] for r in rows]
    if any(s == "failed" for s in ss):
        return {"state": "failed"}
    if all(s == "done" for s in ss):
        summ = next((r["summary"] for r in rows if r["summary"]), None)
        return {"state": "done", "summary": _one(summ, 140)} if summ else {"state": "done"}
    return {"state": "running"}


def _apply_line(v):
    """적용 한 줄을 다듬는다. 말이 안 되게 짧거나 '없음' 같은 것은 버린다."""
    t = _one(str(v or "").strip().strip('"“”'), APPLY_MAX)
    t = re.sub(r"^\s*(?:[-*•]|\d+[.)])\s*", "", t).strip()
    if len(t) < 6 or re.match(r"^(없음|없어요|해당\s*없음|n/?a|none|-)[.\s]*$", t, re.I):
        return ""
    return t


def lists(store):
    d = _load(store)
    now = time.time()
    fresh = [i for i in d["items"] if i.get("status") == "new" and now - (i.get("at") or 0) <= KEEP_NEW]
    fresh.sort(key=lambda i: (i.get("seen", False), -(i.get("at") or 0), i.get("id")))
    kept = sorted([i for i in d["items"] if i.get("status") in ("kept", "asked")], key=lambda i: -(i.get("kept_at") or i.get("at") or 0))
    return fresh, kept, d


# ------------------------------------------------------------ 관심사 모으기
def interests(store):
    """AI 에게 넘길 '이 사람에 대해 아는 것'. 원문 전체가 아니라 한 줄씩 짧게."""
    secret = None
    me = []
    try:
        import aboutme
        secret = aboutme._SECRET
        for i in aboutme.listing(store).get("items") or []:
            if i.get("kind") in ("tone", "place", "base"):
                continue    # 답하는 방식·자리·기준은 관심사가 아니다
            me.append(_one(i.get("text"), 100))
    except Exception as _oops_e:
        oops.note(_oops_e)
    since = time.time() - 14 * 86400
    recent, seen = [], set()
    try:
        rows = store.q("SELECT text, src FROM entries WHERE created>=? ORDER BY id DESC LIMIT 120", (since,))
    except Exception:
        rows = []
    for r in rows:
        if (r["src"] or "") in ("schedule", "suggest", "agent", "test"):
            continue
        t = str(r["text"] or "").split("\n\n[첨부]\n")[0]
        t = _one(re.sub(r"https?://\S+", "(주소)", t), 80)
        if len(t) < 4 or (secret and secret.search(t)) or t in seen:
            continue
        seen.add(t)
        recent.append(t)
        if len(recent) >= 30:
            break
    topics = []
    try:
        for r in store.q("SELECT cat FROM jobs WHERE created>=? ORDER BY id DESC LIMIT 200", (since,)):
            c = (r["cat"] or "").strip()
            if c and c not in topics:
                topics.append(c)
    except Exception as _oops_e:
        oops.note(_oops_e)
    d = _load(store)
    liked = [_one(i["title"], 60) + (" (" + i["topic"] + ")" if i.get("topic") else "")
             for i in sorted(d["items"], key=lambda i: -(i.get("kept_at") or 0)) if i.get("status") in ("kept", "asked")][:10]
    disliked = [_one(i["title"], 60) + (" (" + i["topic"] + ")" if i.get("topic") else "")
                for i in sorted(d["items"], key=lambda i: -(i.get("hid_at") or 0)) if i.get("status") == "hidden"][:10]
    more = [k for k, _ in sorted(d["more"].items(), key=lambda kv: -kv[1])][:8]
    less = [k for k, v in sorted(d["less"].items(), key=lambda kv: -kv[1]) if v >= 1][:8]
    return {"me": me[:25], "recent": recent, "topics": topics[:10], "liked": liked, "disliked": disliked, "more": more, "less": less}


def _lines(xs):
    return "\n".join("- " + x for x in xs) if xs else "- (없음)"


def build_prompt(store, n):
    info = interests(store)
    d = _load(store)
    owner = ((config.get().get("owner") or {}).get("name") or "사용자")
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "prompts", "suggest.md"), encoding="utf-8") as f:
        tmpl = f.read()
    seen = [u for u in d["seen"][-40:]]
    text = (tmpl.replace("{owner}", owner).replace("{n}", str(n)).replace("{today}", datetime.now().strftime("%Y-%m-%d (%a)"))
            .replace("{me}", _lines(info["me"])).replace("{recent}", _lines(info["recent"])).replace("{topics}", _lines(info["topics"]))
            .replace("{liked}", _lines(info["liked"] + ["주제: " + x for x in info["more"]]))
            .replace("{disliked}", _lines(info["disliked"] + ["주제: " + x for x in info["less"]]))
            .replace("{seen}", _lines(seen)))
    empty = not (info["me"] or info["recent"] or info["topics"])
    return text, empty


# ------------------------------------------------------------ AI 에게 맡기기
def _ask(worker, store, prompt, system=None, fake_env="HUB_SUGGEST_FAKE"):
    """인터넷 조사를 잘하는 AI 에게 묻는다. → (답 글, 맡은 AI 이름) 또는 (None, 못 한 까닭)."""
    fake = os.environ.get(fake_env)
    if fake:    # 시험용: AI 대신 파일의 글을 답으로 쓴다
        with open(fake, encoding="utf-8") as f:
            return f.read(), "시험"
    import route, usage
    import worker as W
    from engines.base import Req
    req = route.request("인터넷에서 새 자료를 찾아 추천", role="talk", need="research", uses=["web"])
    order, _, _ = worker._choose("talk", req=req)
    if not order:
        return None, "쓸 수 있는 AI 가 없어요"
    limit = int(conf().get("timeout") or 420)
    why = "답을 받지 못했어요"
    system = system or "너는 plop 의 '제안' 담당이다. 인터넷 찾기 도구로 지금 찾아 본 것만 내놓고, 답은 JSON 하나만 쓴다."
    for eng, model in order[:3]:
        started = time.time()
        try:
            run = eng.start(Req("talk", prompt, system=system, model=model, cwd=W.WORK_DIR, resume=None, tools="read",
                                stream=True, timeout=limit, hub_url=worker.hub_url, data_dir=W.DATA, here=W.HERE))
            text, result = "", None
            for ev in run.events():
                if ev["t"] == "delta":
                    text += ev["text"]
                elif ev["t"] == "limit":
                    usage.note_rate_limit(store, ev["raw"])
                elif ev["t"] == "result":
                    result = ev
        except Exception as e:
            why = "%s 에서 문제가 생겼어요 (%s)" % (eng.label, type(e).__name__)
            continue
        result = result or {"ok": False, "fail": "other"}
        u = dict(result.get("usage") or {})
        u["ok"] = bool(result.get("ok"))
        try:
            store.add_run(None, "talk", started, u, engine=eng.name, model=model)
        except Exception as _oops_e:
            oops.note(_oops_e)
        if u["ok"]:
            return (result.get("text") or text), eng.label
        if result.get("fail") == "limit":
            worker._cool(eng)
            why = "%s 사용 한도에 닿았어요" % eng.label
        elif result.get("fail") == "timeout":
            why = "%s 답이 너무 오래 걸렸어요" % eng.label
        else:
            why = "%s 답하지 못했어요" % eng.label
    return None, why


def parse(text):
    """AI 의 답에서 제안 목록을 꺼낸다. JSON 이 글 사이에 끼어 있어도 찾는다."""
    t = str(text or "")
    cands = re.findall(r"```(?:json)?\s*(\{.*?\})\s*```", t, re.S)
    if "{" in t and "}" in t:
        cands.append(t[t.index("{"):t.rindex("}") + 1])
    for c in cands:
        try:
            d = json.loads(c)
        except ValueError:
            continue
        items = d.get("items") if isinstance(d, dict) else None
        if isinstance(items, list):
            return items
    return []


def clean(items, seen, n):
    out, have, hosts = [], set(seen), {}
    for x in items:
        if not isinstance(x, dict):
            continue
        u = norm_url(x.get("url"))
        title = _one(x.get("title"), 80)
        if not u or len(title) < 2 or u in have:
            continue
        host = urlsplit(u).netloc
        if hosts.get(host, 0) >= 2:     # 한 사이트에서 둘까지 (GitHub 만 다섯 개 같은 일을 막는다)
            continue
        hosts[host] = hosts.get(host, 0) + 1
        have.add(u)
        kind = x.get("kind") if x.get("kind") in KINDS else "자료"
        if kind == "자료" and re.search(r"youtube\.com/watch|vimeo\.com", u):
            kind = "영상"
        g = {"title": title, "why": _one(x.get("why"), 90), "url": str(x.get("url")).strip()[:500], "key": u,
             "source": _one(x.get("source") or urlsplit(u).netloc, 30), "kind": kind, "topic": _one(x.get("topic"), 20)}
        ap = _apply_line(x.get("apply"))
        if ap:
            g["apply"] = ap
        out.append(g)
        if len(out) >= n:
            break
    return out


def find_now(store, worker, why="직접"):
    """지금 한 번 찾는다(이미 찾는 중이면 아무것도 안 함). 돌려주는 것: (적어 둘 말, 참고)."""
    if _busy.is_set():
        return "이미 찾는 중", {}
    _busy.set()
    store.changed()
    try:
        n = settings()["n"]
        try:
            import ramgate
            if os.environ.get("HUB_RAM_GATE", "1") != "0" and not ramgate.wait(timeout=600, quiet=True):
                return _note(store, 0, None, "Mac 메모리가 빠듯해 이번에는 건너뛰었어요"), {}
        except Exception as _oops_e:
            oops.note(_oops_e)
        prompt, empty = build_prompt(store, n)
        if empty:
            return _note(store, 0, None, "아직 관심사를 몰라 찾지 않았어요. \"기억해 줘: …\"로 관심사를 알려 주세요"), {}
        text, by = _ask(worker, store, prompt)
        if text is None:
            return _note(store, 0, None, by), {}
        with _lock:
            d = _load(store)
            got = clean(parse(text), d["seen"], n)
            now = time.time()
            for g in got:
                g.update({"id": d["next_id"], "at": now, "status": "new", "by": by})
                d["next_id"] += 1
                d["items"].append(g)
                d["seen"].append(g["key"])
            _save(store, d)
        if not got:
            return _note(store, 0, by, "새로 찾은 것이 없어요"), {}
        _note(store, len(got), by, "")
        if conf().get("tell", True):
            _tell(store, got)
        pick = next((g for g in got if g.get("apply")), None)
        if pick and conf().get("ask", True):
            offer(store, pick["id"], pick["apply"])
        return "", {"n": len(got)}
    finally:
        _busy.clear()
        store.changed()


def _note(store, n, by, fail):
    store.set(KEY + "_last", {"at": time.time(), "n": n, "by": by, "fail": fail or None})
    store.changed()
    return fail


def _tell(store, got):
    body = "자료 %d개를 새로 찾아 왔어요.\n" % len(got) + "\n".join("- " + g["title"] for g in got[:5])
    card = {"v": 1, "title": "찾아 온 것 %d개" % len(got), "sub": "찾아 온 것",
            "rows": [{"title": g["title"], "sub": g["why"] or None, "tag": g["kind"]} for g in got[:5]],
            "open": {"label": "보기", "path": "/suggest/page"}}
    try:
        import card as C
        card = C.clean_card(card) or card
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        store.msg_send("plop", body, kind="report", label="플롭", card=card, quiet=True)
    except Exception as _oops_e:
        oops.note(_oops_e)


def start(store, worker, why="직접"):
    """뒤에서 찾기 시작한다. 돌려주는 것: 사람에게 할 말."""
    if _busy.is_set():
        return "지금 찾고 있어요. 다 되면 메모의 '찾아 온 것'에 올려 둘게요."
    threading.Thread(target=find_now, args=(store, worker, why), daemon=True).start()
    return "원하실 만한 자료를 찾기 시작했어요. 다 되면 메모의 '찾아 온 것'에 올려 둘게요."


# ------------------------------------------------------------ 손짓
def act(store, worker, iid, what):
    """제안 하나에 손짓. → (바뀐 제안, 할 말)"""
    with _lock:
        d = _load(store)
        it = next((i for i in d["items"] if i.get("id") == iid), None)
        if not it:
            return None, "그 제안은 없어요."
        say = ""
        topic = it.get("topic") or ""
        if what == "open":
            it["seen"] = True
        elif what == "keep":
            it["status"], it["kept_at"], it["seen"] = "kept", time.time(), True
            if topic:
                d["more"][topic] = d["more"].get(topic, 0) + 1
                d["less"].pop(topic, None)
            say = "담았어요. 비슷한 것을 더 찾을게요."
        elif what == "unkeep":
            it["status"] = "new" if time.time() - (it.get("at") or 0) <= KEEP_NEW else "old"
            if topic and d["more"].get(topic):
                d["more"][topic] -= 1
                if d["more"][topic] <= 0:
                    d["more"].pop(topic)
            say = "담은 것에서 뺐어요."
        elif what == "unhide":      # 관심 없음 되돌리기: 다시 목록으로, 덜 찾기로 센 것도 물린다
            if it.get("status") != "hidden":
                return public(it), "관심 없음으로 넘긴 자료가 아니에요."
            it["status"] = "new" if time.time() - (it.get("at") or 0) <= KEEP_NEW else "old"
            if it["status"] == "old":      # 오래된 것은 목록에서 내려가 있으니 다시 보이게 새것으로 친다
                it["status"], it["at"] = "new", time.time()
            it.pop("hid_at", None)
            if topic and d["less"].get(topic):
                d["less"][topic] -= 1
                if d["less"][topic] <= 0:
                    d["less"].pop(topic)
            say = "관심 없음을 되돌렸어요."
        elif what == "hide":
            it["status"], it["hid_at"] = "hidden", time.time()
            if topic:
                d["less"][topic] = d["less"].get(topic, 0) + 1
            say = "이런 것은 덜 찾을게요."
        elif what == "later":
            say = "나중에 다시 볼게요."
        elif what == "more":
            cur = it.get("more_res") or {}
            if cur.get("state") == "busy" and time.time() - (cur.get("at") or 0) <= MORE_STALE:
                return public(it), "지금 알아보는 중이에요. 다 되면 이 자리에 보여 줄게요."
            if it.get("status") != "kept":
                it["kept_at"] = time.time()
                if topic:
                    d["more"][topic] = d["more"].get(topic, 0) + 1
            it["status"], it["seen"] = "kept", True    # 더 알아본 것은 보관 칸에 남는다
            it["more_res"] = {"state": "busy", "at": time.time()}
            say = "알아보기 시작했어요. 다 되면 보관 칸의 이 자료 아래에 알아본 것과 적용 제안을 붙여 두고 알릴게요."
        close = None
        off = it.get("offer") or {}
        if what in ("hide", "later") and off.get("state") == "asked":
            off["state"], close = "later", off.get("mid")
            it["offer"] = off
        _save(store, d)
        out = public(it)
    if close:
        try:   # 확인 칸에 남은 적용 카드도 내린다
            store.msg_reply("plop", "나중에", reply_to=int(close), option=1)
        except Exception as _oops_e:
            oops.note(_oops_e)
    if what == "more":
        threading.Thread(target=more_now, args=(store, worker, iid), daemon=True).start()
    return out, say


def more_prompt(store, it):
    info = interests(store)
    owner = ((config.get().get("owner") or {}).get("name") or "사용자")
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "prompts", "suggest_more.md"), encoding="utf-8") as f:
        tmpl = f.read()
    return (tmpl.replace("{owner}", owner).replace("{title}", it.get("title") or "").replace("{url}", it.get("url") or "")
            .replace("{why}", it.get("why") or "(없음)").replace("{source}", it.get("source") or "").replace("{kind}", it.get("kind") or "")
            .replace("{me}", _lines(info["me"][:12])).replace("{topics}", _lines(info["topics"][:8])).replace("{recent}", _lines(info["recent"][:12])))


def tidy_more(text):
    """AI 답을 말풍선처럼 읽기 좋게: 굵게·머리말 표시를 걷고, 빈 줄을 하나로."""
    t = str(text or "").strip()
    t = re.sub(r"^```\w*\s*|\s*```$", "", t)
    t = re.sub(r"\*\*(.+?)\*\*", r"\1", t)
    t = re.sub(r"(?m)^#{1,6}\s*", "", t)
    t = re.sub(r"(?m)^\s*[*-]\s+", "- ", t)
    t = re.sub(r"\n{3,}", "\n\n", t)
    return t[:MORE_MAX].strip()


def split_apply(text):
    """정리 글 끝의 '적용 제안:' 칸을 떼어 낸다. → (나머지 글, 제안 줄 목록 최대 3개)"""
    m = re.search(r"(?m)^\s*적용\s*제안\s*[:：]", text or "")
    if not m:
        return text, []
    body, tail = text[:m.start()].rstrip(), text[m.end():]
    # 다음 칸 이름(쌍점으로 끝나는 짧은 줄 머리)이 오면 거기까지만
    nxt = re.search(r"(?m)^(?!\s*-)[^\n:：]{1,12}[:：]", tail)
    if nxt:
        body = (body + "\n" + tail[nxt.start():]).strip()
        tail = tail[:nxt.start()]
    out = []
    for ln in tail.splitlines():
        ln = re.sub(r"^\s*(?:[-*•]|\d+[.)])\s*", "", ln).strip().strip('"“”')
        if len(ln) >= 4 and ln not in out:
            out.append(ln[:160])
    return body, out[:3]


def more_now(store, worker, iid):
    """보관한 자료 하나를 직접 열어 보고 더 찾아, 쉬운 말로 정리해 그 제안에 붙인다. 끝나면 플롭이 알린다."""
    with _more_gate:
        with _lock:
            d = _load(store)
            it = next((i for i in d["items"] if i.get("id") == iid), None)
            if not it:
                return
            prompt = more_prompt(store, it)
        system = ("너는 plop 의 '제안 더 알아보기' 담당이다. 주어진 주소를 직접 열어 읽고, 필요하면 인터넷 찾기로 더 찾아서, "
                  "읽은 것만 바탕으로 쉬운 한국어로 정리한다. 파일을 만들거나 고치지 않는다.")
        text, by = None, None
        try:
            text, by = _ask(worker, store, prompt, system=system, fake_env="HUB_SUGGEST_MORE_FAKE")
        except Exception as e:
            by = "문제가 생겼어요 (%s)" % type(e).__name__
        text, apply = split_apply(tidy_more(text)) if text else ("", [])
        with _lock:
            d = _load(store)
            it = next((i for i in d["items"] if i.get("id") == iid), None)
            if not it:
                return
            if text:
                it["more_res"] = {"state": "done", "text": text, "by": by, "at": time.time(), "apply": apply}
            else:
                it["more_res"] = {"state": "failed", "fail": (by or "답을 받지 못했어요") + ". 다시 눌러 주세요.", "at": time.time()}
            _save(store, d)
            title = it.get("title") or ""
        if text and apply and conf().get("ask", True):
            # 적용할 것이 있으면 '알아봤어요' 보고 대신 바로 묻는다 (하나의 카드로: 알아본 것 한 줄 + 적용할까요)
            first = next((ln for ln in text.splitlines() if ln.strip()), "")
            first = re.sub(r"^(요약|한 줄 요약)\s*[:：]\s*", "", first.strip())
            if offer(store, iid, apply[0], asked=True, found=_one(first, 120)):
                return
        if text and conf().get("tell", True):
            first = next((ln for ln in text.splitlines() if ln.strip()), "")
            first = re.sub(r"^(요약|한 줄 요약)\s*[:：]\s*", "", first.strip())
            if apply:
                first = "%s\n적용 제안 %d가지: %s" % (first, len(apply), apply[0])
            card = {"v": 1, "title": "알아봤어요", "sub": _one(title, 60), "note": _one(first, 160),
                    "open": {"label": "보기", "path": "/suggest/page#s%d" % iid}}
            try:
                import card as C
                card = C.clean_card(card) or card
            except Exception as _oops_e:
                oops.note(_oops_e)
            try:
                store.msg_send("plop", "\"%s\"을 더 알아봤어요. 메모의 담아 둠에서 볼 수 있어요.\n%s" % (_one(title, 60), _one(first, 160)),
                               kind="report", label="플롭", card=card)
            except Exception as _oops_e:
                oops.note(_oops_e)


# ------------------------------------------------------------ 적용 묻기
def _pending(store, d):
    """아직 답을 기다리는 적용 카드. → [(제안, 카드 id)] (답했거나 날짜가 지난 것은 뺀다)"""
    out = []
    for it in d["items"]:
        off = it.get("offer") or {}
        if off.get("state") != "asked" or not off.get("mid"):
            continue
        try:
            r = store.q("SELECT status, expires FROM msgs WHERE id=?", (int(off["mid"]),))
        except Exception:
            r = []
        if r and r[0]["status"] == "waiting" and (not r[0]["expires"] or r[0]["expires"] > time.time()):
            out.append((it, off["mid"]))
    return out


def _asked_today(d):
    today = time.strftime("%Y-%m-%d")
    return sum(1 for it in d["items"] if (it.get("offer") or {}).get("day") == today and not (it.get("offer") or {}).get("asked"))


def offer(store, iid, line, asked=False, found=None):
    """확인 칸에 "이렇게 적용해 볼까요?" 카드를 낸다. asked: 사람이 더 알아봐 달라고 한 자료(하루 수에 세지 않음).
    이미 기다리는 카드가 있으면(찾을 때) 또는 하루 수를 넘으면 내지 않는다. → 카드 id 또는 None"""
    line = _apply_line(line)
    if not line:
        return None
    with _lock:
        d = _load(store)
        it = next((i for i in d["items"] if i.get("id") == iid), None)
        if not it or it.get("status") == "hidden":
            return None
        if (it.get("applied") or {}).get("line") == line:
            return None
        pend = _pending(store, d)
        if any(p[0].get("id") == iid for p in pend):
            return None
        if not asked:
            cap = _ask_max(conf())
            if pend or _asked_today(d) >= cap:
                return None
        title = it.get("title") or ""
        note = ("알아본 것: %s\n\n" % found if found else "") + "적용: " + line
        card = {"v": 1, "title": "이렇게 적용해 볼까요?", "sub": _one(title, 60), "note": _one(note, 300),
                "open": {"label": "자료 보기", "path": "/suggest/page#s%d" % iid}}
        try:
            import card as C
            card = C.clean_card(card) or card
        except Exception as _oops_e:
            oops.note(_oops_e)
        body = "%s\"%s\"로 이렇게 해 볼까요?\n%s\n'적용하기'를 누르면 바로 일로 맡길게요." % ("더 알아봤어요. " if found else "", _one(title, 60), line)
        try:
            mid = store.msg_send("plop", body, kind="ask", options=["적용하기", "나중에"], wait=True, ttl=ASK_TTL, label="플롭",
                                 card=card)
        except Exception:
            return None
        it["offer"] = {"line": line, "mid": mid, "state": "asked", "at": time.time(), "day": time.strftime("%Y-%m-%d"), "asked": bool(asked)}
        _save(store, d)
        return mid


_YES = re.compile(r"^\s*(적용|네|넵|예|응|그래|좋아|해\s*줘|해\s*주세요|부탁|ㅇㅇ|ok|okay|yes)", re.I)
_NO = re.compile(r"^\s*(나중|아니|아뇨|괜찮|됐어|그만|싫|패스|넘어|no\b)", re.I)


def on_reply(store, worker, m):
    """예약 조각의 _inbox 가 플롭에게 온 답마다 부른다. 적용 카드의 답이면 처리하고 True."""
    rid = m["reply_to"] if "reply_to" in m.keys() else None
    if not rid:
        return False
    with _lock:
        d = _load(store)
        it = next((i for i in d["items"] if (i.get("offer") or {}).get("mid") == rid), None)
        if not it:
            return False
        off = it["offer"]
        if off.get("state") != "asked":     # 화면에서 이미 적용했거나 미룬 것: 조용히 넘긴다
            return True
        text = (m["text"] or "").strip()
        iid = it["id"]
        if _NO.match(text):
            off["state"] = "later"
            _save(store, d)
            store.msg_send("plop", "알겠어요. 찾아 온 것에 그대로 둘게요.", label="플롭", level=5, quiet=True)
            return True
        line, note = off["line"], (None if (not text or _YES.match(text)) else _one(text, 300))   # 글로 답하면 덧붙인 의견으로
    _, say = apply_now(store, worker, iid, line, via="card", note=note)
    store.msg_send("plop", say, label="플롭", level=5, quiet=True)
    return True


def apply_now(store, worker, iid, line=None, via="screen", note=None):
    """적용 한 줄을 그 자료와 함께 일로 맡긴다. note: 사람이 덧붙인 의견(일 지시에 함께 들어감). → (바뀐 제안, 할 말)"""
    note = _one(str(note or "").strip(), 300) or None
    with _lock:
        d = _load(store)
        it = next((i for i in d["items"] if i.get("id") == iid), None)
        if not it:
            return None, "그 제안은 없어요."
        off = it.get("offer") or {}
        line = _one((str(line or "").strip() or off.get("line") or it.get("apply") or "").strip(), 400)
        if len(line) < 2:
            return public(it), "무엇을 할지 적어 주세요."
        title, url = it.get("title") or "", it.get("url") or ""
        mid = off.get("mid") if off.get("state") == "asked" else None
        if off:
            off["state"] = "applied"
            it["offer"] = off
        if it.get("status") == "new":       # 적용한 자료는 보관 칸에 남긴다
            it["status"], it["kept_at"] = "kept", time.time()
        it["seen"] = True
        it["applied"] = {"line": line, "jobs": [], "at": time.time()}
        if note:
            it["applied"]["note"] = note
        _save(store, d)
    if mid and via != "card":
        try:   # 화면에서 바로 적용했으면 확인 칸의 같은 카드를 내린다 (on_reply 는 state 가 applied 라 넘긴다)
            store.msg_reply("plop", "적용하기", reply_to=int(mid), option=0)
        except Exception as _oops_e:
            oops.note(_oops_e)
    text = "%s%s (참고 자료: %s %s · plop 제안에서 적용하기로 한 일)" % (line, " (%s 의견: %s)" % (config.owner_name() if hasattr(config, "owner_name") else "사용자", note) if note else "", _one(title, 60), url)
    jobs, sched = [], False
    try:
        out = worker.capture(text, "hub", "task")
        if isinstance(out, dict):
            jobs = [p["id"] for p in out.get("parts") or [] if isinstance(p, dict) and isinstance(p.get("id"), int)]
            sched = bool(out.get("schedule"))
            try:   # brief-514 제안에서 '적용하기'로 고른 일이라 시작 전 카드를 다시 내지 않는다
                import brief as _brief
                _brief.skip(store, jobs)
            except Exception as _oops_e:
                oops.note(_oops_e)
    except Exception as e:
        import sys
        sys.stderr.write("[hub] 제안 적용: %s\n" % type(e).__name__)
        with _lock:
            d = _load(store)
            it = next((i for i in d["items"] if i.get("id") == iid), None)
            if it:
                it["applied"] = None
                if it.get("offer"):
                    it["offer"]["state"] = "later"
                _save(store, d)
                return public(it), "맡기지 못했어요. 잠시 뒤 다시 눌러 주세요."
        return None, "맡기지 못했어요."
    with _lock:
        d = _load(store)
        it = next((i for i in d["items"] if i.get("id") == iid), None)
        if it and it.get("applied"):
            it["applied"]["jobs"] = jobs
            if sched:
                it["applied"]["sched"] = True
            _save(store, d)
        res = public(it) if it else None
    if sched and not jobs:
        return res, "예약해 뒀어요: %s" % _one(line, 60)
    return res, "맡겼어요. 진행은 프로젝트에서, 결과는 이 자료 아래에도 보여 줄게요."


# ------------------------------------------------------------ 한 장짜리 화면
def page(store):
    from daily import CSS, FONT
    e = html.escape
    fresh, kept, _ = lists(store)
    out = ['<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">',
           '<title>제안</title><link rel="stylesheet" href="%s"><style>%s a{color:inherit} .why{color:#777} .kind{font-size:12px;color:#888}</style></head><body><main>' % (FONT, CSS),
           '<span class="k">제안</span><h1>원하실 만한 자료</h1>']

    def rows(xs):
        for x in xs:
            m = x.get("more") or {}
            more = ""
            if m.get("state") == "done" and m.get("text"):
                more = '<span class="s more" style="grid-column:1;white-space:pre-wrap;color:inherit;margin-top:6px">%s</span>' % e(m["text"])
                if m.get("apply"):
                    more += '<span class="s apply" style="grid-column:1;color:inherit;margin-top:8px;padding:10px 12px;border:1.5px solid currentColor;border-radius:12px"><b>이렇게 적용해 볼까요</b><br>%s</span>' % "<br>".join("- " + e(x) for x in m["apply"])
            elif m.get("state") == "busy":
                more = '<span class="s why" style="grid-column:1">알아보는 중이에요</span>'
            ap = x.get("applied") or {}
            if ap.get("line"):
                word = {"done": "끝남", "failed": "안 됨", "gone": "취소됨"}.get(ap.get("state"), "하는 중")
                more += '<span class="s applied" style="grid-column:1;color:inherit;margin-top:8px"><b>맡김 · %s</b> %s%s</span>' % (
                    word, e(ap["line"]), ("<br>" + e(ap["summary"])) if ap.get("summary") else "")
            elif x.get("apply") and not m.get("apply"):
                more += '<span class="s apply" style="grid-column:1;color:inherit;margin-top:8px;padding:10px 12px;border:1.5px solid currentColor;border-radius:12px"><b>이렇게 적용해 볼까요</b><br>%s</span>' % e(x["apply"])
            out.append('<div class="row wide" id="s%d" style="grid-template-columns:1fr"><span><span class="kind">%s · %s</span><br><a href="%s" target="_blank" rel="noopener noreferrer">%s</a></span>%s%s</div>'
                       % (int(x.get("id") or 0), e(x.get("kind") or ""), e(x.get("source") or ""), e(x.get("url") or ""), e(x.get("title") or ""),
                          '<span class="s why" style="grid-column:1">%s</span>' % e(x["why"]) if x.get("why") else "", more))

    out.append("<section><h2>새로</h2>")
    if fresh:
        rows([public(x) for x in fresh[:SHOW_NEW]])
    else:
        out.append('<p class="none">새 제안이 없어요.</p>')
    out.append('<div style="height:6px"></div></section>')
    if kept:
        out.append("<section><h2>보관</h2>")
        rows([public(x) for x in kept[:SHOW_KEPT]])
        out.append('<div style="height:6px"></div></section>')
    out.append("<footer>plop 이 찾아 온 것</footer></main></body></html>")
    return "".join(out)


# ------------------------------------------------------------ 붙이기
def _good_at(v):
    return isinstance(v, str) and bool(re.match(r"^([01]\d|2[0-3]):[0-5]\d$", v))


def settings():
    c = conf()
    return {"on": c.get("on", not c.get("off", False)) is not False, "at": c.get("at") if _good_at(c.get("at")) else DEFAULT_AT,
            "n": max(1, min(8, int(c.get("n") or DEFAULT_N))), "ask_max": _ask_max(c)}


def _ask_max(c):
    try:
        return max(0, min(5, int(c.get("ask_max", 1))))
    except (TypeError, ValueError):
        return 1


def _set(store, **kw):
    sc = store.get(KEY + "_conf") or {}
    sc.update(kw)
    store.set(KEY + "_conf", sc)
    _plan(store)
    store.changed()


def _plan(store, now=None):
    """다음에 찾을 때를 적는다."""
    s = settings()
    nxt = when.next_after({"type": "daily", "at": s["at"]}, now or datetime.now())
    store.set(KEY + "_next", nxt.timestamp() if nxt else None)
    return nxt


def info(store):
    s = settings()
    out = {"on": s["on"], "at": s["at"], "n_pick": s["n"], "ask_max": s["ask_max"], "busy": _busy.is_set(), "next": store.get(KEY + "_next") if s["on"] else None}
    last = store.get(KEY + "_last")
    if isinstance(last, dict):
        out["last"] = last
    return out


def _clock(store, worker, tick):
    """매일 정한 때에 한 번 찾는다. Mac 이 꺼져 있어 3시간 넘게 놓쳤으면 그날은 건너뛴다."""
    while True:
        time.sleep(tick)
        try:
            s = settings()
            nxt = store.get(KEY + "_next")
            now = time.time()
            if not nxt:
                _plan(store)
                continue
            if now < nxt:
                continue
            _plan(store, datetime.fromtimestamp(now + 61))
            if s["on"] and now - nxt <= 3 * 3600:
                threading.Thread(target=find_now, args=(store, worker, "매일"), daemon=True).start()
        except Exception as e:
            import sys
            sys.stderr.write("[hub] 제안 시계: %s\n" % type(e).__name__)


def install(store, worker, sch, routes, bad, tick=None):
    """제안을 붙인다: 매일 한 번 찾는 시계, 알아듣는 말(예약 조각의 commands), state.suggest, 주소.
    예약 목록(sched)에는 줄을 만들지 않는다(사람이 적은 예약과 섞이지 않게)."""
    _STORE[0] = store
    _JOBS[0] = store
    if not store.get(KEY + "_next"):
        _plan(store)
    if os.environ.get("HUB_SUGGEST_CLOCK", "1") != "0":
        threading.Thread(target=_clock, args=(store, worker, float(tick or os.environ.get("HUB_SUGGEST_TICK") or 60)), daemon=True).start()

    def say_list():
        fresh, kept, _ = lists(store)
        if not fresh:
            return "새로 찾아 온 것이 없어요. \"제안 찾아 줘\"라고 하면 지금 찾아볼게요."
        return "새로 찾아 온 것이에요. 메모의 '찾아 온 것'에서 열어 볼 수 있어요.\n" + "\n".join("- %s (%s)" % (x["title"], x.get("source") or x["kind"]) for x in fresh[:SHOW_NEW])

    def command(t):
        t = t.strip()
        if _C_RUN.match(t):
            return start(store, worker)
        if _C_SHOW.match(t):
            return say_list()
        if _C_OFF.match(t):
            _set(store, on=False)
            return "매일 제안 찾기를 멈출게요. \"제안 켜 줘\"라고 하면 다시 찾아요."
        if _C_ON.match(t):
            _set(store, on=True)
            return "제안을 %s에 찾을게요." % when.say_rule({"type": "daily", "at": settings()["at"]})
        m = _C_AT.match(t)
        if m:
            got = when.read(m.group(1), datetime.now())
            if not got or got["rule"].get("type") not in ("once", "daily"):
                return "제안을 찾을 때를 알아듣지 못했어요. \"제안 아침 8시로 바꿔 줘\"처럼 말해 주세요."
            at = got["rule"]["at"] if got["rule"]["type"] == "daily" else got["next"].strftime("%H:%M")
            _set(store, at=at, on=True)
            return "제안을 이제 %s에 찾을게요." % when.say_rule({"type": "daily", "at": at})
        return None

    if sch is not None:
        sch.commands.append(command)
        if not isinstance(getattr(sch, "reply_hooks", None), list):
            sch.reply_hooks = []
        sch.reply_hooks.append(lambda m: on_reply(store, worker, m))

    def extra():
        fresh, _, _ = lists(store)
        s = settings()
        return {"suggest": {"n": len([x for x in fresh[:SHOW_NEW] if not x.get("seen")]), "busy": _busy.is_set(), "on": s["on"]}}

    if hasattr(store, "state_fns"):
        store.state_fns.append(extra)
    else:
        def state_plus(out):
            try:
                out.update(extra())
            except Exception as _oops_e:
                oops.note(_oops_e)
        hooks.post(store, "state", state_plus, by="suggest")

    def r_list(h, qs):
        fresh, kept, _d = lists(store)
        out = info(store)
        out["new"] = [public(x) for x in fresh[:SHOW_NEW]]
        out["kept"] = [public(x) for x in kept[:SHOW_KEPT]]
        out["hidden"] = [public(x) for x in sorted((i for i in _d["items"] if i.get("status") == "hidden"), key=lambda i: -(i.get("hid_at") or 0))[:20]]   # 관심 없음으로 넘긴 것(되돌리기용)
        out["more_busy"] = any((x.get("more") or {}).get("state") == "busy" for x in out["new"] + out["kept"])
        return out

    def r_page(h, qs):
        from daily import CSP
        raw = page(store).encode("utf-8")
        h.send_response(200)
        h.send_header("Content-Type", "text/html; charset=utf-8")
        h.send_header("Content-Length", str(len(raw)))
        h.send_header("Cache-Control", "no-store")
        h.send_header("Content-Security-Policy", CSP)
        h.send_header("X-Content-Type-Options", "nosniff")
        h.send_header("Referrer-Policy", "no-referrer")
        h.end_headers()
        h.wfile.write(raw)

    def r_run(h, qs):
        h.body()
        busy = _busy.is_set()
        return {"ok": True, "say": start(store, worker), "busy": True, "already": busy}

    def r_act(h, qs, iid, what):
        h.body()
        it, say = act(store, worker, int(iid), what)
        if not it:
            raise bad(404, say)
        return {"ok": True, "item": it, "say": say}

    def r_apply(h, qs, iid):
        d = h.body() or {}
        line = d.get("line") if isinstance(d.get("line"), str) else None
        note = d.get("note") if isinstance(d.get("note"), str) else None
        it, say = apply_now(store, worker, int(iid), line, note=note)
        if not it:
            raise bad(404, say)
        return {"ok": True, "item": it, "say": say}

    def r_settings(h, qs):
        d = h.body()
        kw = {}
        if "on" in d:
            kw["on"] = bool(d["on"])
        if "at" in d:
            if not _good_at(d["at"]):
                raise bad(400, "때는 07:30 같은 모양이어야 해요.")
            kw["at"] = d["at"]
        if "n" in d:
            try:
                kw["n"] = max(1, min(8, int(d["n"])))
            except (TypeError, ValueError):
                raise bad(400, "개수는 1~8 이에요.")
        if "ask_max" in d:
            try:
                kw["ask_max"] = max(0, min(5, int(d["ask_max"])))
            except (TypeError, ValueError):
                raise bad(400, "묻는 수는 0~5 예요.")
        if kw:
            _set(store, **kw)
        return info(store)

    routes += [(r"/suggest", "GET", r_list), (r"/suggest/page", "GET", r_page), (r"/suggest/run", "POST", r_run),
               (r"/suggest/(\d+)/(open|keep|unkeep|hide|unhide|more|later)", "POST", r_act),
               (r"/suggest/(\d+)/apply", "POST", r_apply), (r"/suggest/settings", "POST", r_settings)]
    return command
