# -*- coding: utf-8 -*-
"""한 판의 대화를 가볍게 잇는다 (fast5-1223).

AI 와 이어 하는 대화에는 앞에서 보낸 글이 그대로 남아 있다. 그런데 차례마다 지시문(글 앞에 붙이는 AI), 현황 전체, 같은 기억과 안내를
통째로 다시 보내서 한 번 물을 때마다 5천~1만 토큰씩 불어났고, 열 번쯤이면 10만 토큰을 넘어 느리고 비쌌다. 낡은 현황도 여러 장 쌓였다.
반대로 30분 쉬었다가 다시 말하면 아무것도 건네지 않아 "그거"를 알아듣지 못했다. 그래서

- 지시문은 대화를 열 때 한 번. (지시문을 따로 받는 AI 는 늘 같은 것을 받는다: 그래야 캐시에 남는다)
- 현황은 앞 차례와 달라진 줄만. 기억·안내도 아직 보내지 않은 줄만.
- 문맥이 크게 불어났으면 다음 말은 새 대화로 열고, 방금까지 나눈 말을 그대로 건넨다. 답은 끊기지 않고 문맥만 가벼워진다.
- 새 대화를 열 때는 언제나 앞서 나눈 말을 함께 건넨다.

설정 talk_ctx: {"grow": 대화를 연 뒤 더 불어나도 되는 토큰, "turns": 한 판의 차례 수, "off": true 면 줄이지 않고 예전처럼 모두 보냄}
"""
from __future__ import annotations
from contextlib import suppress
import hashlib
import json
import re
import time

import config
import oops

GROW = 24000
TURNS = 24
SEEN_MAX = 600
RECENT_AGE = 3 * 86400      # 이보다 오래된 말은 건네지 않는다


def conf():
    c = config.get().get("talk_ctx")
    return c if isinstance(c, dict) else {}


def _num(name, default):
    try:
        v = int(conf().get(name) or 0)
    except (TypeError, ValueError):
        v = 0
    return v if v > 0 else default


def mark(text):
    return hashlib.sha1(" ".join(str(text).split()).encode("utf-8")).hexdigest()[:8]


# ------------------------------------------------------------ 한 판
def full(rec):
    """이 판이 다 찼나: 처음 열었을 때보다 많이 불어났거나 차례가 많다."""
    if int(rec.get("turns") or 0) >= _num("turns", TURNS):
        return True
    return bool(rec.get("ctx0")) and int(rec.get("ctx") or 0) - int(rec["ctx0"]) >= _num("grow", GROW)


def _of(rec):
    return rec.get("engine", "claude")


def _live(rec, keep, now=None):
    """한 대화의 기록에 든 AI 마다의 판 가운데 아직 이어 갈 수 있는 것. 맨 앞이 마지막에 답한 AI 의 판이고 rest 는 그 앞에 답하던 AI 들의 판이다."""
    now = time.time() if now is None else now
    rec = rec if isinstance(rec, dict) else {}
    return [r for r in [{k: v for k, v in rec.items() if k not in ("rest", "chosen")}] + list(rec.get("rest") or ())
            if r.get("sid") and _of(r) and now - (r.get("at") or 0) < keep]


def begin(rec, engine, keep, now=None):
    """→ (이번 차례가 쓸 판의 기록, 이어 갈 대화 번호 또는 None). rec 는 지난번에 남긴 기록(없으면 빈 것).
    찾아볼 말처럼 다른 AI 가 한 번 답하고 돌아와도 이 AI 와 하던 판을 잇는다. 그 사이 나눈 말은 recent(after=판의 last) 로 건넨다."""
    mine = next((r for r in _live(rec, keep, now) if _of(r) == engine), None)
    if mine and not full(mine):
        return dict(mine, seen=list(mine.get("seen") or []), blocks=dict(mine.get("blocks") or {})), mine["sid"]
    return fresh(engine), None


def fresh(engine):
    return {"engine": engine, "seen": [], "turns": 0}


def put(rec, mine, keep, picked=None):
    """이 AI 의 판(mine)을 맨 앞에 둔 기록. 다른 AI 와 하던 판은 접어 둔다. picked 는 이 대화에서 사람이 고른 AI."""
    return dict(mine, chosen=picked, rest=[r for r in _live(rec, keep) if _of(r) != mine["engine"]])


def drop(rec, engine):
    """이 AI 와 하던 판만 놓은 기록."""
    left = [r for r in _live(rec, float("inf")) if _of(r) != engine]
    return dict(left[0], rest=left[1:]) if left else {}


def chosen(rec, keep, now=None):
    """이 대화에서 사람이 고른 AI. 고르지 않았거나 그 뒤로 오래 쉬었으면 None."""
    now = time.time() if now is None else now
    return rec.get("chosen") if rec and now - (rec.get("at") or 0) < keep else None


def lately(rec, keep, now=None):
    """이 대화에서 방금 답한 AI. 그 뒤로 keep 초가 지났으면 None."""
    now = time.time() if now is None else now
    return _of(rec) if rec and rec.get("sid") and now - (rec.get("at") or 0) < keep else None


_MEMORY = re.compile(r"^- \((\d+)\) ", re.M)


def told(rec, know):
    """이 판에 건넨 기억의 번호를 적어 둔다."""
    rec["me"] = sorted(set(rec.get("me") or ()) | {int(n) for n in _MEMORY.findall(know or "")})


def must_forget(rec, alive):
    """건넨 기억 가운데 그 사이 지워진 것이 있나(기억하기를 끈 것도). 잊어 달라고 한 것을 대화가 계속 들고 있지 않게, 다음 말은 새 대화로 연다."""
    return bool(set(rec.get("me") or ()) - set(alive))


def end(rec, sid, usage, calls=1, now=None, last=None):
    """답이 온 뒤 판의 기록. usage 는 이 차례 몫, last 는 이 판이 마지막으로 본 답의 번호."""
    out = dict(rec, sid=sid, at=time.time() if now is None else now, turns=int(rec.get("turns") or 0) + 1, last=last)
    out["seen"] = list(rec.get("seen") or [])[-SEEN_MAX:]
    ctx = usage.get("ctx")
    if not ctx:   # 마지막 부름의 크기를 모르면 이 차례에 읽은 것을 부른 횟수로 나눈다
        ctx = sum(int(usage.get(k) or 0) for k in ("input_tokens", "cache_read", "cache_write")) // max(1, calls)
    out["ctx"] = int(ctx or 0)
    if not out.get("ctx0"):
        out["ctx0"] = out["ctx"]
    return out


def forget(store, engine):
    """그 AI 의 계정이 바뀌는 등 이어 갈 수 없게 된 대화를 모두 놓는다. 다음 말은 새 대화로 시작한다."""
    for r in store.q("SELECT k FROM kv WHERE k='talk_session' OR k LIKE 'talk_session:%'"):
        rec = store.get(r["k"])
        if any(_of(x) == engine for x in _live(rec, float("inf"))):
            store.set(r["k"], drop(rec, engine))


def tidy(store, keep):
    """시간이 지나 더는 이어 갈 수 없는 스레드·대화방의 판 기록을 치운다."""
    for r in store.q("SELECT k FROM kv WHERE k LIKE 'talk_session:%'"):
        if time.time() - ((store.get(r["k"]) or {}).get("at") or 0) > keep:
            store.x("DELETE FROM kv WHERE k=?", (r["k"],))


# ------------------------------------------------------------ 아직 보내지 않은 것만
_HEAD = re.compile(r"^\s*\[[^\]\n]{2,120}\]\s*$")


def _blocks(text):
    """[제목] 줄마다 한 덩이. 제목은 다음 제목이 나올 때까지 그 아래 글을 모두 거느린다. → [(제목 또는 None, [줄 또는 빈 줄])]"""
    out = [(None, [])]
    for line in str(text or "").split("\n"):
        if _HEAD.match(line):
            out.append((line.strip(), []))
        else:
            out[-1][1].append(line)
    return [(h, ls) for h, ls in out if h or any(l.strip() for l in ls)]


def unsent(rec, text):
    """이 판에서 아직 보내지 않은 줄만 남긴다. 남은 줄이 있으면 그 줄이 든 덩이의 제목도 함께 둔다.
    같은 제목 아래의 내용이 앞 차례와 달라졌으면(다른 결과를 놓고 이야기한다든지) 무엇에 대한 것인지 알 수 있게 첫 항목을 다시 적는다."""
    if conf().get("off"):
        return str(text or "").strip()
    seen = rec.setdefault("seen", [])
    have, now = set(seen), rec.setdefault("blocks", {})
    out = []
    for head, lines in _blocks(text):
        keep, gap = [], False
        for l in lines:
            if not l.strip():
                gap = bool(keep)
                continue
            h = mark(l)
            if h in have:
                continue
            have.add(h)
            seen.append(h)
            if gap:
                keep.append("")
                gap = False
            keep.append(l)
        if head:
            body = [mark(l) for l in lines if l.strip()]
            moved, now[mark(head)] = bool(set(now.get(mark(head)) or ()) - set(body)), body   # 있던 줄이 빠졌으면 다른 것을 놓고 말하는 것이다
            about = next((l for l in lines if l.lstrip().startswith("- ")), None)
            if moved and about and about not in keep:
                keep.insert(0, about + ("" if keep else " (자세한 것은 앞에서 받은 그대로)"))
        if keep:
            out.append("\n".join(([head] if head else []) + keep))
    return "\n\n".join(out)


def said(rec, q, answer):
    """방금 오간 말은 이 판에 이미 있다. 스레드의 앞선 흐름으로 다시 보내지 않게 적어 둔다(dispatch.thread_context 의 꼴)."""
    for who, t in (("사용자", q), ("플롭", answer)):
        rec.setdefault("seen", []).append(mark("%s: %s" % (who, " ".join(str(t or "").split())[:260])))


_LOOSE = re.compile(r"\d+")
_JOB = re.compile(r"^- (?:하는 중|차례를 기다림|사용자 답을 기다림|멈춤|확인 기다리는 카드): (.+?)(?: \[| / |$)")


def _same(line, in_sessions):
    """세션 줄의 'n분 전'처럼 저절로 흐르는 수는 달라진 것으로 치지 않는다."""
    return _LOOSE.sub("#", line) if in_sessions else line


def _status_rows(text):
    rows, inside = [], False
    for line in str(text or "").split("\n"):
        if not line.strip():
            continue
        if line.startswith("["):
            inside = True
        rows.append((line, _same(line, inside)))
    return rows


STATUS_HEAD = "[지금 plop 현황 - 앞 대화 내용과 다르면 이것이 맞다]"
STATUS_DIFF = "[plop 현황에서 달라진 것 - 나머지는 앞에서 받은 현황 그대로다]"


def status(rec, text):
    """처음에는 현황 전체, 그다음부터는 앞 차례와 달라진 줄만."""
    rows = _status_rows(text)
    old, before = rec.get("status"), rec.get("jobs") or []
    rec["status"] = [mark(k) for _, k in rows]
    rec["jobs"] = [m.group(1)[:60] for m in (_JOB.match(l) for l, _ in rows) if m]
    if not isinstance(old, list) or conf().get("off"):
        return "%s\n%s\n\n" % (STATUS_HEAD, str(text or "").strip())
    old_set = set(old)
    new = [l for l, k in rows if mark(k) not in old_set and not l.startswith("[")]
    now = next((l for l, _ in rows if l.startswith("- 지금 시각")), "")
    changed = [l for l in new if not l.startswith("- 지금 시각")]
    whole = "\n".join(l for l, _ in rows)
    gone = [t for t in before if t not in whole]
    if not changed and not gone:
        return ("[plop 현황은 앞과 같다] %s\n\n" % now.lstrip("- ")) if now else ""
    if len(changed) > max(6, len(rows) // 2):
        return "%s\n%s\n\n" % (STATUS_HEAD, str(text or "").strip())
    lines = changed + ["- 이제 목록에 없는 것: " + ", ".join(gone)] * bool(gone) + [now] * bool(now)
    return "%s\n%s\n\n" % (STATUS_DIFF, "\n".join(lines))


# ------------------------------------------------------------ 앞서 나눈 말
RECENT_HEAD = "[앞서 나눈 대화 - 오래된 것부터. 이번 말이 여기에 이어질 때만 쓴다]"
MISSED_HEAD = "[그 사이 다른 자리에서 나눈 대화 - 오래된 것부터]"


def _when(at, now):
    if now - at < 3600:
        return ""
    t, n = time.localtime(at), time.localtime(now)
    if t[:3] == n[:3]:
        return time.strftime("(%H:%M) ", t)
    if time.localtime(now - 86400)[:3] == t[:3]:
        return time.strftime("(어제 %H:%M) ", t)
    return time.strftime("(%m-%d %H:%M) ", t)


def _cut(s, n):
    s = re.sub(r"[ \t]+", " ", re.sub(r"\n\s*\n+", "\n", str(s or "").strip()))
    return s if len(s) <= n else s[:n * 2 // 3].rstrip() + " … " + s[-(n // 3):].lstrip()


def recent(store, reply, n=10, total=3600, now=None, inside=(), after=None):
    """이번 말 바로 앞까지 나눈 말. 가까운 말일수록 길게, 바로 앞 답은 거의 그대로 건넨다('그거', '1번'은 대개 이것을 가리킨다).
    after 는 이어 하는 판이 마지막으로 본 답의 번호: 그 뒤에 오간 말만 건넨다(대개 없다).
    inside 는 스레드 안에서 한 말의 번호: 한 시간이 지났으면 빼고, 방금 한 말이면 어디서 한 말인지 적는다."""
    now = time.time() if now is None else now
    me = None
    with suppress(TypeError, ValueError):
        r = store.q("SELECT extra FROM talk WHERE id=?", (reply,))
        me = json.loads((r[0]["extra"] if r else None) or "{}").get("reply_to")
    since = max(now - RECENT_AGE, float(store.get("talk_new_at") or 0))
    rows = store.q("SELECT id, role, text, at, done, failed, att FROM talk WHERE id<? AND id>? AND at>=? AND text!='' ORDER BY id DESC LIMIT ?",
                   (me or reply, after or 0, since, n * 3))
    inside = set(inside)
    lines, left, first = [], total, True
    for r in rows:
        if r["failed"] or not r["done"] or not str(r["text"] or "").strip():
            continue
        mine = r["role"] == "me"
        away = r["id"] in inside
        if away and now - r["at"] > 3600:
            continue
        room = (300 if mine else 1400) if first else (260 if mine else 380)
        if not mine:
            first = False
        text = _cut(r["text"], room) + (" (%s)" % r["att"] if r["att"] else "")
        line = "%s%s%s: %s" % (_when(r["at"], now), "사용자" if mine else "plop", "(다른 스레드 안에서)" if away else "", text)
        if left - len(line) < 0 or len(lines) >= n:
            break
        left -= len(line)
        lines.append(line)
    if not lines:
        return ""
    return (MISSED_HEAD if after else RECENT_HEAD) + "\n" + "\n".join(reversed(lines)) + "\n\n"


# ------------------------------------------------------------ 이 차례 몫
SUMS = "usage_sums"     # {대화 번호: {in, out, read, cost, at}} 대화 전체를 더해 알려 주는 AI 의 앞 차례까지의 합
_KEYS = (("input_tokens", "in"), ("output_tokens", "out"), ("cache_read", "read"), ("cache_write", "write"), ("cost", "cost"))


def own_usage(store, sid, usage, resumed):
    """이어 한 대화의 사용량이 처음부터 더한 값으로 오면 이 차례 몫만 남긴다.
    usage["sums"] 는 더한 값으로 오는 칸 이름들이다 (Gemini·Codex 는 토큰, Claude 는 값(cost)). 엔진이 결과에 적어 준다."""
    out = dict(usage or {})
    keys = tuple(out.pop("sums", ()) or ())
    if not keys or not sid:
        return out
    with oops.quiet():
        book = store.get(SUMS) or {}
        last = (book.get(str(sid)) or {}) if resumed else {}
        now = {}
        for name, short in _KEYS:
            if name not in keys:
                continue
            v = float(usage.get(name) or 0)
            before = float(last.get(short) or 0)
            now[short] = v if name == "cost" else int(v)
            d = v - before if v >= before else v     # 줄었으면 새로 센 것
            out[name] = round(d, 6) if name == "cost" else int(d)
        book[str(sid)] = dict(now, at=int(time.time()))
        if len(book) > 300:
            book = dict(sorted(book.items(), key=lambda kv: kv[1].get("at") or 0)[-200:])
        store.set(SUMS, book)
    return out
