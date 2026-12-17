# -*- coding: utf-8 -*-
"""여러 AI 에게 같이 묻기.

같은 물음을 여러 AI 가 서로의 답을 보지 않고 따로 답하고, 그 답들을 나란히 보인다.

함께 논의(v1.11, worker 의 council)와는 다른 길이다.
  함께 논의   큰 "일"에서 한 AI 가 만든 계획과 결과를 다른 큰 AI 가 고치고 검토한다. 결과는 하나.
  같이 묻기   "물음"에 여러 AI 가 저마다 답한다. 답은 여럿. 읽기 도구만 쓰고 파일을 만들거나 고치지 않는다.

언제: 글에 "둘 다한테 물어봐", "클로드랑 제미나이한테 물어봐", "AI 들한테 다 물어봐"처럼 적었을 때, 또는 /capture 에 many 를 넣었을 때.
누구에게: 짚어 말한 AI 들. 짚지 않았으면 이 물음을 가장 잘할 차례(route.rank)로 "둘 다"는 둘, "모두"는 설정 many.max(기본 3)까지.
  한도에 닿아 쉬는 AI, 구독 한도를 95% 넘게 쓴 AI(아끼기 설정이 "품질 먼저"면 넣는다), 이 물음에 꼭 필요한 것을 못 하는 AI 는 빼고 까닭을 적는다.
  내 컴퓨터에서 도는 AI 는 짚어 말했을 때만 넣는다(모델을 올리는 데 메모리가 많이 든다). Mac 메모리가 빠듯하면(램 문지기 warn) 그때도 빼고
  AI 를 한 번에 하나씩 차례로 띄우며, 거의 없으면(crit) 한 AI 만 답한다.
  남은 AI 가 하나뿐이면 그 AI 혼자 답하고 까닭을 적는다.
보이기: 대화(talk)에 답이 AI 마다 한 줄씩 올라가고, 줄마다 many {id, n, of} 가 붙는다. 화면은 같은 id 끼리 나란히 놓으면 된다.
  고치지 않은 화면에서는 AI 이름이 붙은 답이 차례로 보인다.
고르기: POST /talk/<답 번호>/pick 으로 더 나은 답을 고르면 그 AI 의 기록에 좋아요로 남고(route 가 배운다), 대화는 그 AI 와 이어진다.

설정(data/config.json 의 "many"): on(false 면 끔), max(한 번에 묻는 AI 수 2~4, 기본 3)
"""
from __future__ import annotations
import oops  # c1-1210
import json, os, re, threading, time

import config
import engines
import route
import model_harness as harness
import usage
from engines import Req

ATT = "\n\n[첨부]\n"
KEEP_GROUPS = 8
_run_lock = threading.Lock()   # 같이 묻기는 한 번에 한 묶음만 (여러 묶음이 겹쳐 AI 를 한꺼번에 많이 띄우지 않게)

# ---------------------------------------------------------------- 글에서 알아듣기
_R = r"(?:한테|에게|께|보고)"
_ASK = r"(?:물어\s*(?:봐|보자|보고|보면|볼래|볼까|줘|주세요|봐요)|여쭤\s*봐|질문해|묻자)"                       # 묻는 말 (물어볼 "질문"처럼 꾸미는 말은 빼고)
_ANS = r"(?:답(?:변|장)?(?:을|들)?\s*(?:받아|들어|비교|모아|보여)|답하게|의견(?:을|들)?\s*(?:물어|들어|받아|비교|모아)|생각(?:을|들)?\s*(?:물어|들어|비교))"
_V = r"(?:%s|%s)" % (_ASK, _ANS)
_GAP = r"[^\s.?!,]*?(?:\s+[^\s.?!,]+?){0,5}?\s*"   # 낱말 사이 빈칸을 꼭 요구: 빈칸 없는 긴 덩어리에서 되돌아가기가 폭발하지 않게(12-17 점검 치명 3)
_AI = r"(?:AI|에이아이|인공지능|모델)"
_BOTH_H = r"(?:둘\s*(?:다|모두)|양쪽(?:\s*(?:다|모두))?|두\s*%s(?:\s*(?:다|모두))?)" % _AI
_ALL_H = (r"(?:%(ai)s\s*(?:들)?\s*(?:모두|전부|다)\s*%(r)s?|(?:모든|여러|세|네|[3-4])\s*%(ai)s\s*(?:들)?\s*(?:모두|전부|다)?\s*%(r)s?|%(ai)s\s*들\s*%(r)s\s*(?:모두|전부|다)?)"
          % {"ai": _AI, "r": _R})
_ALL_H2 = r"(?:모두|전부|다들)\s*%s" % _R
_BOTH = re.compile(r"%s\s*(?:%s%s%s|%s)" % (_BOTH_H, _R, _GAP, _V, _ASK), re.I)
_ALL = re.compile(r"%s%s%s|(?:^|[.?!,\n]\s*)%s%s%s" % (_ALL_H, _GAP, _V, _ALL_H2, _GAP, _V), re.I)
_HEADS = re.compile(r"%s\s*%s?|%s|%s|%s" % (_BOTH_H, _R, _ALL_H, _ALL_H2, _V), re.I)   # 같이 물어 달라는 말의 조각들 (물음에 알맹이가 남는지 볼 때 지운다)
_JOIN = re.compile(r"^\s*(?:이?랑|와|과|하고|,|및|·|&|\+|그리고)\s*$")
_CUE = re.compile(r"둘\s*다|모두|전부|각각|각자|따로|같이|함께|동시에|비교")
_V_ANY = re.compile(r"물어|묻|여쭤|질문|답|의견|생각|비교")
_FILL = set("좀 한번 한 번 다시 또 똑같이 같이 함께 따로 각각 각자 이거 이걸 이것 이건 그거 그걸 그것 위 방금 아까 같은 질문 질문을 물음 물음을 답 답을 의견 의견을 생각 생각을 "
            "해 줘 해줘 해봐 봐 봐줘 비교해 비교해줘 비교 그리고 그럼 도 을 를 은 는 이 가 의 에게 한테 한테도 에게도 랑 이랑 와 과 하고 및".split())
_SENT = re.compile(r"[^.?!\n]+[.?!]*|\n+")


def settings():
    m = config.get().get("many")
    m = m if isinstance(m, dict) else {}
    try:
        top = max(2, min(4, int(m.get("max", 3))))
    except (TypeError, ValueError):
        top = 3
    return {"on": m.get("on") is not False, "max": top}


def _names(body, engs):
    """글에서 짚어 말한 AI 들: [(자리, 끝, 엔진 이름)] (나온 차례대로, 같은 AI 는 한 번)."""
    hits = []
    for e in engs:
        words = set(route._ALIAS.get(route._kind(e), []))
        words.add(e.name)
        if e.label and e.label not in ("AI", "로컬 모델"):
            words.add(e.label)
        best = None
        for w in words:
            m = re.search(re.escape(w), body, re.I)
            if m and (best is None or m.start() < best[0]):
                best = (m.start(), m.end(), e.name)
        if best:
            hits.append(best)
    return sorted(hits)


def asked(text, engs=()):
    """글이 "여러 AI 에게 같이 물어 달라"는 말인가. 아니면 None.
    → {"who": [엔진 이름] 또는 None(플롭이 고름), "all": 모두에게인가, "q": 물음만 남긴 글(없으면 "")}"""
    body = str(text or "").partition(ATT)[0]
    named = _names(body, engs)
    who = [n for _, _, n in named]
    both, every = _BOTH.search(body), _ALL.search(body)
    pair = None
    if len(named) >= 2 and _V_ANY.search(body):
        joined = all(_JOIN.match(body[named[i][1]:named[i + 1][0]]) for i in range(len(named) - 1))
        tail = body[named[-1][1]:named[-1][1] + 14]
        if (joined and re.match(r"\s*(?:%s|의\s*(?:답|의견|생각)|\s*(?:답|의견|생각))" % _R, tail)) or (joined and _CUE.search(body)):
            pair = True
    if not (both or every or pair):
        return None
    keep = []
    for s in _SENT.findall(body):   # 같이 물어 달라는 말만 있는 문장은 물음에서 뺀다
        if _BOTH.search(s) or _ALL.search(s) or (pair and len(_names(s, engs)) >= 2):
            rest = _HEADS.sub(" ", s)
            for a, b, _ in sorted(_names(rest, engs), reverse=True):
                rest = rest[:a] + " " + rest[b:]
            rest = "".join(w for w in re.sub(r"[.?!,:~·\"']+", " ", rest).split() if w not in _FILL)
            if len(rest) < 2:
                continue
        keep.append(s)
    q = "".join(keep).strip(" \n,:")
    return {"who": who if len(who) >= 2 else None, "all": bool(every) and not both, "q": q}


# ---------------------------------------------------------------- 누구에게 물을까
def ram(worker):
    """Mac 메모리가 빠듯한가: "ok" | "warn" | "crit". 플롭의 램 문지기(v1.11.4, worker._ram)에게 묻고,
    없으면 Mac 정리 도구가 1분마다 적는 pressure.json 을 읽는다. 알 수 없으면 ok."""
    try:
        if hasattr(worker, "_ram"):
            return worker._ram()[0]
    except Exception:
        return "ok"
    try:
        path = config.get().get("pressure_file") or os.path.join(config.work_dir(), config.workshop(), "projects", "mac-cleanup", "data", "pressure.json")
        with open(os.path.expanduser(path), encoding="utf-8") as f:
            d = json.load(f)
        if time.time() - float(d.get("ts") or 0) > 180:   # 3분 넘게 오래된 값은 믿지 않는다
            return "ok"
        return {"warn": "warn", "critical": "crit"}.get(d.get("level"), "ok")
    except (OSError, ValueError, TypeError):
        return "ok"


def _neun(label):
    return label + ("은" if route._batchim(label) else "는")


def pool():
    """같이 물을 수 있는 AI 들 (엔진, 모델): 바로 답하기(talk)에 적힌 것, 일하기(work)에 적힌 것, 그 밖에 켜 둔 것 순서로. 지금 쓸 수 있는 것만."""
    out, seen = [], set()
    for role in ("talk", "work"):
        for eng, model in engines.chain(role):
            if eng.name not in seen:
                seen.add(eng.name)
                out.append((eng, model if role == "talk" else ""))
    for name in engines.confs():
        eng = engines.get(name)
        if eng and name not in seen:
            seen.add(name)
            out.append((eng, ""))
    ok = []
    for eng, model in out:
        try:
            if eng.available():
                ok.append((eng, model))
        except Exception as _oops_e:
            oops.note(_oops_e)
    return ok


@harness.decision
def choose(worker, info, req):
    """물을 AI 들을 정한다. → ([(엔진, 모델)], [뺀 까닭 한 줄씩])"""
    st, notes, now = settings(), [], time.time()
    cands = pool()
    if info.get("local_only"):
        cands = [c for c in cands if c[0].auth == "local"]
    cands, scores = harness.choose_models(cands, dict(req or {}, role="talk"), route, worker)
    by_name = {e.name: (e, m) for e, m in cands}
    used = worker._used()
    quality = route.settings().get("save") == "quality"
    mem = ram(worker)
    who = info.get("who")

    def out_of(eng, named):
        if worker.cool.get(eng.name, 0) > now:
            return "%s 한도에 닿아 쉬는 중이라 뺐어요." % _neun(eng.label)
        if eng.auth == "subscription" and not quality and used.get(eng.name, 0) >= 95:
            return "%s 사용량이 거의 차서 뺐어요." % _neun(eng.label)
        if eng.auth == "local" and mem != "ok":
            return "Mac 메모리가 빠듯해서 %s 뺐어요." % _neun(eng.label)
        if not named:
            miss = route.parts(eng, by_name[eng.name][1], req)[1]
            if miss:
                return "%s %s AI 가 아니라서 뺐어요." % (_neun(eng.label), route.CAN[miss[0]][1])
        return None

    if who:
        order = []
        for name in dict.fromkeys(who):
            if name in by_name:
                order.append(by_name[name])
            else:
                e = engines.get(name)
                notes.append("%s 지금 쓸 수 없어서 뺐어요." % _neun(e.label if e else name))
    else:
        base = [c for c in cands if c[0].auth != "local"]
        if len(base) < 2:   # 다른 AI 가 없으면 내 컴퓨터의 AI 도 넣는다
            base = cands
        order = route.rank(base, req, used=used, learned=worker._learned(), load=worker._load(), adjustments=scores)[0] if base else []
    picked = []
    for eng, model in order:
        why = out_of(eng, bool(who))
        if why:
            notes.append(why)
            continue
        picked.append((eng, model))
    n = st["max"] if (who or info.get("all")) else 2
    if mem == "crit" and len(picked) > 1:   # 메모리가 거의 없으면 AI 를 여럿 띄우지 않는다
        notes.append("Mac 메모리가 거의 없어서 %s 혼자 답해요." % route._ga(picked[0][0].label))
        n = 1
    return picked[:n], notes


def _list(labels):
    labels = list(labels)
    if len(labels) <= 1:
        return "".join(labels)
    last = labels[-2]
    return ", ".join(labels[:-2] + [last + ("과 " if route._batchim(last) else "와 ") + labels[-1]])


# ---------------------------------------------------------------- 저장소
def ensure(store):
    """대화 줄에 같이 묻기 표시를 적을 자리. 없으면 만든다 (여러 번 불러도 된다)."""
    with store.lock:
        if "many" not in [r[1] for r in store.db.execute("PRAGMA table_info(talk)").fetchall()]:
            store.db.execute("ALTER TABLE talk ADD COLUMN many TEXT")


def public(row):
    """화면용: 대화 한 줄의 many (없으면 None)."""
    try:
        d = json.loads(row["many"]) if row["many"] else None
    except (ValueError, TypeError, KeyError, IndexError):
        return None
    return d if isinstance(d, dict) else None


def _set(store, tid, many):
    store.x("UPDATE talk SET many=? WHERE id=?", (json.dumps(many, ensure_ascii=False), tid))


def _groups(store):
    g = store.get("many_groups") or {}
    return g if isinstance(g, dict) else {}


def _last_question(store, engs):
    """물음 없이 "둘 다한테 물어봐"만 왔을 때: 바로 앞에 내가 한 물음."""
    for r in store.q("SELECT text FROM talk WHERE role='me' ORDER BY id DESC LIMIT 6"):
        t = (r["text"] or "").strip()
        if not t:
            continue
        a = asked(t, engs)
        if a is None:
            return t
        if a["q"]:
            return a["q"] + (t[t.index(ATT):] if ATT in t else "")
    return ""


def _again(store, many):
    """auto3-1211(389) many \"again\"(바로 앞 묶음) 또는 {group: 물음 번호} → 그 묶음의 AI 이름들(둘 이상) 또는 True."""
    g = _groups(store)
    key = str(many.get("group")) if isinstance(many, dict) and many.get("group") is not None else (max(g, key=lambda k: g[k].get("at", 0)) if g else None)
    grp = g.get(key) if key else None
    names = []
    for rid in (grp or {}).get("rids") or []:
        r = store.q("SELECT engine FROM talk WHERE id=?", (int(rid),))
        if r and r[0]["engine"] and r[0]["engine"] not in names and engines.get(r[0]["engine"]):
            names.append(r[0]["engine"])
    return names if len(names) >= 2 else True


# ---------------------------------------------------------------- 받기
def capture(worker, text, src, many=None, att=""):
    """같이 묻기로 받을 글이면 대화에 올리고 AI 들을 띄운 뒤 /capture 의 답을 돌려준다. 아니면 None (예전 길로 간다).

    many: None(글을 보고 판단) | True(가장 잘할 둘) | "all"(모두) | [엔진 이름들]"""
    if not settings()["on"]:
        return None
    store = worker.store
    if many == "again" or isinstance(many, dict):   # auto3-1211(389) 같은 AI 들과 이어서(앞 답들은 [앞선 대화]로 함께 감)
        many = _again(store, many)
    engs = [e for e in (engines.get(n) for n in engines.confs()) if e]
    info = asked(text, engs)
    if many:
        names = [n for n in many if isinstance(n, str) and engines.get(n)] if isinstance(many, (list, tuple)) else None
        info = {"who": names if names and len(names) >= 2 else (info or {}).get("who"),
                "all": many == "all" or bool((info or {}).get("all")),
                "q": info["q"] if info else str(text or "").partition(ATT)[0].strip()}
    if info is None:
        return None
    ensure(store)
    q = info["q"] or _last_question(store, engs)
    shown = (str(text or "").partition(ATT)[0].strip() or q) + att
    me = store.add_talk("me", shown)
    if not q:
        rid = store.add_talk("hub", "무엇을 물어볼까요? 물음과 함께 보내 주세요. 예: \"둘 다한테 물어봐. 수채화 종이는 뭐가 좋아?\"")
        store.changed()
        return {"parts": [], "talk": {"id": me, "reply_id": rid}}
    q_full = q + (att if ATT not in q else "")
    web = False
    try:   # v1.12: 인터넷에서 찾아 달라는 물음이면 AI 마다 인터넷 찾기로 답하고 출처를 적게 한다
        import rules
        f = rules.find(q) if hasattr(rules, "find") else None
        web = bool(f and f.get("where") == "web")
    except Exception:
        web = False
    req = route.request(q_full, role="talk", need="research", uses=["web"]) if web else route.request(q_full, role="talk")
    import rules
    info["local_only"] = rules.cat(q) in (config.get().get("local_only_cats") or [])
    cands, notes = choose(worker, info, req)
    if not cands:
        rid = store.add_talk("hub", "지금 물어볼 수 있는 AI 가 없어요. " + " ".join(notes))
        store.x("UPDATE talk SET failed=1 WHERE id=?", (rid,))
        store.changed()
        return {"parts": [], "talk": {"id": me, "reply_id": rid}}
    labels = [e.label for e, _ in cands]
    if len(cands) == 1:
        head = "" if any(n.endswith("혼자 답해요.") for n in notes) else "같이 물을 다른 AI 가 지금 없어서 %s 혼자 답해요." % route._ga(labels[0])
    else:
        head = "%s 따로 답해요. AI 수만큼 한도를 더 써요." % route._ga(_list(labels))
    whys = [" ".join(x for x in [head] + notes if x)] + ["같은 물음에 %s 따로 답해요." % route._ga(l) for l in labels[1:]]
    rids = []
    for n, (eng, model) in enumerate(cands):
        rid = store.add_talk("hub", "", done=False)
        store.set_talk_engine(rid, eng.name, whys[n])
        if len(cands) > 1:
            _set(store, rid, {"id": me, "n": n + 1, "of": len(cands), "label": eng.label})
        rids.append(rid)
    store.changed()
    out = {"parts": [], "talk": {"id": me, "reply_id": rids[0], "reply_ids": rids}}
    if len(cands) > 1:
        out["talk"]["many"] = {"id": me, "engines": [e.name for e, _ in cands], "labels": labels, "q": q.partition(ATT)[0]}
        if notes:
            out["talk"]["many"]["notes"] = notes
    try:
        import estimate
        out["talk"]["estimate"] = estimate.for_talk(store, [e.name for e, _ in cands])
    except Exception as _oops_e:
        oops.note(_oops_e)
    threading.Thread(target=_run, args=(worker, me, rids, q_full, src, cands, req.get("kind"), web), daemon=True).start()
    return out


# ---------------------------------------------------------------- 묻기
def _run(worker, grp, rids, q, src, cands, kind, web=False):
    store = worker.store
    with _run_lock:
        sids, threads = {}, []
        recent = _recent(store, grp)
        for (eng, model), rid in zip(cands, rids):
            t = threading.Thread(target=_safe, args=(worker, rid, q, eng, model, recent, sids, len(cands), web), daemon=True)
            threads.append(t)
            t.start()
            if ram(worker) != "ok":   # 메모리가 빠듯하면 한 AI 씩 차례로
                t.join()
        for t in threads:
            t.join()
    if len(cands) > 1:
        g = _groups(store)
        g[str(grp)] = {"sids": sids, "kind": kind, "at": time.time(), "rids": rids}
        for k in sorted(g, key=lambda k: g[k].get("at", 0))[:-KEEP_GROUPS]:
            g.pop(k, None)
        store.set("many_groups", g)
        # 다음 물음은 어느 한 AI 의 대화를 잇지 않고, 앞선 대화 몇 줄(답 여럿 포함)을 건네받아 새로 시작한다
        store.set("talk_session", {"sid": "many-%s" % grp, "at": time.time(), "engine": ""})
    elif sids:
        store.set("talk_session", {"sid": next(iter(sids.values())), "at": time.time(), "engine": cands[0][0].name})
    store.changed()


def _recent(store, grp, n=6):
    """이 물음보다 앞선 대화 몇 줄 (어느 AI 의 대화도 잇지 않으므로 모든 AI 에게 똑같이 건넨다)."""
    rows = [t for t in store.talk_list(n + 6) if t["id"] < grp and t.get("text") and t.get("done")]
    lines = ["%s: %s" % ("사용자" if t["role"] == "me" else "플롭", " ".join(t["text"].split())[:300]) for t in rows[-n:]]
    return ("[앞선 대화]\n" + "\n".join(lines) + "\n\n") if lines else ""


def _safe(worker, rid, q, eng, model, recent, sids, total, web=False):
    try:
        _one(worker, rid, q, eng, model, recent, sids, total, web)
    except Exception as e:
        worker.store.set_talk(rid, "답하다가 문제가 생겼어요 (%s)." % type(e).__name__, done=True, failed=True)


def _one(worker, rid, q, eng, model, recent, sids, total, web=False):
    """AI 하나에게 묻는다. worker._talk_one 과 같은 길이되, 하던 대화를 잇지 않고 다른 AI 로 넘기지도 않는다."""
    import worker as W
    st = worker.store
    system = W.read_prompt("talk.md").replace("{status}", worker._status_text())
    system += "\n(이번 말은 사용자가 '물어보기'로 정해서 보냈다. `[일로 넘김]` 이나 `[플롭 피드백]` 을 쓰지 말고 답한다.)"
    if web:
        system += ("\n(이번 말은 인터넷에서 찾아 달라는 부탁이다. 인터넷 찾기 도구로 지금 찾아서 답한다. "
                   "찾은 것 서너 가지를 한두 줄씩 적고, 끝에 '출처:' 로 사이트 이름과 주소를 적는다. 찾지 못했으면 못 찾았다고 한다.)")
    if total > 1:
        system += "\n(같은 물음을 다른 AI 도 따로 받았고, 사용자는 답들을 나란히 놓고 본다. 다른 AI 에게 묻거나 미루지 말고 네 답을 한다. 받은 말에 여러 AI 의 이름이 있어도 너에게 한 물음으로 읽는다.)"
    limit = W.timeout("talk")
    started = time.time()
    question = W.extbox.question(rid, q, eng) if W.extbox else q
    req = Req("talk", recent + "[받은 말]\n" + question, system=system, model=model, cwd=W.WORK_DIR, resume=None, tools="read",
              stream=True, timeout=limit, hub_url=worker.hub_url, data_dir=W.DATA, here=W.HERE)
    req.web = web or question != q  # 긴 글은 자료함을 읽는 도구가 필요하다.
    run = eng.start(req)
    text, last_push, result, sid = "", 0.0, None, None
    for ev in run.events():
        t = ev["t"]
        if t == "session":
            sid = ev["id"]
        elif t == "limit":
            usage.note_rate_limit(st, ev["raw"])
        elif t in ("delta", "gap"):
            if t == "delta":
                text += ev["text"]
            elif text and not text.endswith("\n"):
                text += "\n\n"
            if time.time() - last_push > 0.2:
                last_push = time.time()
                st.set_talk(rid, _clean(text), done=False)
        elif t == "result":
            result = ev
    result = result or {"ok": False, "text": "", "usage": {}, "fail": "other", "stderr": ""}
    u = dict(result.get("usage") or {})
    u["ok"] = bool(result.get("ok"))
    st.add_run(None, "talk", started, u, engine=eng.name, model=model)
    final = _clean(result.get("text") or text or "")
    if u["ok"]:
        if sid:
            sids[eng.name] = sid
        st.set_talk(rid, final or "(빈 답)", done=True)
        return
    fail = result.get("fail")
    if fail == "limit":
        worker._cool(eng)
        msg = "%s 사용 한도에 닿아서 지금은 답할 수 없어요." % eng.label + (worker._limit_hint() if eng.type == "claude_code" else "")
    elif fail == "login":
        msg = worker._login_text(eng)
    elif fail == "down":
        msg = "%s 에 닿지 못했어요. 켜져 있는지 확인해 주세요." % eng.label
    elif fail == "timeout" or time.time() - started >= limit - 2:
        msg = (text.strip() + "\n\n" if text.strip() else "") + "답이 너무 오래 걸려 멈췄어요."
    else:
        msg = "%s 답하지 못했어요." % route._ga(eng.label)
    st.set_talk(rid, msg, done=True, failed=True)


def _clean(text):
    t = (text or "").strip()
    for m in ("[일로 넘김]", "[플롭 피드백]"):
        if t.startswith(m):
            t = t[len(m):].strip()
    return t


# ---------------------------------------------------------------- 더 나은 답 고르기
def pick(worker, tid):
    """나란히 온 답 가운데 하나를 고른다. 그 AI 의 기록에 좋아요로 남고, 대화는 그 AI 와 이어진다. → {"ok", "engine", "label"} 또는 None"""
    store = worker.store
    ensure(store)
    r = store.q("SELECT * FROM talk WHERE id=?", (int(tid),))
    many = public(r[0]) if r else None
    if not many or not r[0]["engine"] or r[0]["failed"] or not r[0]["done"]:
        return None
    grp, name = many["id"], r[0]["engine"]
    g = _groups(store).get(str(grp)) or {}
    with store.lock:
        for o in store.q("SELECT id, many FROM talk WHERE many IS NOT NULL AND id BETWEEN ? AND ?", (grp, grp + 40)):
            m = public(o)
            if m and m.get("id") == grp:
                m.pop("picked", None)
                if o["id"] == int(tid):
                    m["picked"] = True
                _set(store, o["id"], m)
        store.x("DELETE FROM marks WHERE job_id=? AND what='up'", (-int(grp),))   # 한 묶음에 좋아요는 하나 (다시 고르면 옮긴다)
        store.mark(name, g.get("kind"), "up", job_id=-int(grp))
    worker.forget_learned()
    sid = (g.get("sids") or {}).get(name)
    if sid:
        store.set("talk_session", {"sid": sid, "at": time.time(), "engine": name})
    store.changed()
    eng = engines.get(name)
    return {"ok": True, "engine": name, "label": eng.label if eng else name}
