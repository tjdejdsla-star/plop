"""저장된 대화와 메모 찾기. 단어 일치 수와 시각으로 정렬한 뒤 보여 줄 줄만 꾸민다."""
import oops
import json
import sqlite3
from operator import itemgetter

from thread_read import select_ids


def scorer(words):
    """글에 낱말이 몇 개 들었는지 세는 함수. 대소문자가 없는 말(한글, 숫자)만 찾으면 글을 소문자로 바꾸지 않는다."""
    if all(word == word.upper() for word in words):
        return lambda text: sum(word in text for word in words)

    def folded(text):
        text = text.lower()
        return sum(word in text for word in words)
    return folded


def _words(query):
    try:
        from find import parse
        words = parse(query)["words"]
    except Exception:
        words = query.split()
    return [word.lower() for word in words if word]


@oops.give('')
def _day(at):
    from find import day_text
    return day_text(at)


def _excerpt(text):
    return " ".join(text.split())[:160]


def find_talk(st, q, limit=12):
    words = _words(q)
    score = scorer(words)
    hits = []
    for row in st.q("SELECT id, role, text, at FROM talk ORDER BY id DESC LIMIT 4000"):
        matches = score(str(row["text"] or ""))
        if matches or not words:
            hits.append((matches, row["at"] or 0, row))
    hits.sort(key=itemgetter(0, 1), reverse=True)
    selected = hits[:limit]
    threads = {r["ref"]: r["thread"] for r in select_ids(
        st, "SELECT ref, thread FROM thread_items WHERE kind='talk' AND ref IN ({ids})",
        (row["id"] for _, _, row in selected))}
    items = []
    for _, at, row in selected:
        item = dict(id=row["id"], role=row["role"], text=_excerpt(str(row["text"])), at=int(at), day=_day(at))
        if threads.get(row["id"]):
            item["thread"] = threads[row["id"]]
        items.append(item)
    return {"items": items, "total": len(hits), "words": words}


def _job_notes(store, words):
    rows = store.q("""SELECT id, title, notes FROM jobs WHERE IFNULL(notes,'') NOT IN ('', '[]')
                      ORDER BY id DESC LIMIT 2000""")
    score = scorer(words)
    saved = [json.dumps(word, ensure_ascii=False)[1:-1] for word in words]   # 저장된 꼴로 적은 낱말
    in_saved = scorer(saved)
    for row in rows:
        raw = row["notes"]
        if saved and not any(word in raw for word in saved) and "\\u" not in raw and not in_saved(raw):
            continue   # 낱말이 하나도 없는 기록은 풀어 보지 않는다
        try:
            notes = json.loads(raw) or []
        except ValueError:
            continue
        for note in notes:
            text = str(note.get("t") or "") if isinstance(note, dict) else str(note)
            matches = score(text)
            if matches or not words:
                at = note.get("at") if isinstance(note, dict) else None
                yield matches, float(at) if isinstance(at, (int, float)) else 0, "job", row["id"], row["title"], text


def _link_notes(store, words):
    try:
        rows = store.q("SELECT * FROM memos ORDER BY id DESC LIMIT 2000")
    except sqlite3.Error:
        return  # 링크 메모를 쓰지 않는 저장소도 있다.
    score = scorer(words)
    for row in rows:
        memo = dict(row)
        matches = 0
        if words:
            text = " ".join(str(memo.get(k) or "") for k in ("title", "summary", "intent", "url"))
            matches = score(text)
            if not matches:
                continue
        at = float(memo.get("created") or memo.get("at") or 0)
        title = memo.get("title") or memo.get("url") or ""
        yield matches, at, "memo", memo["id"], title, str(memo.get("summary") or "")


def find_notes(st, q, limit=12):
    words = _words(q)
    hits = list(_job_notes(st, words))
    hits.extend(_link_notes(st, words))
    hits.sort(key=itemgetter(0, 1), reverse=True)
    items = []
    for _, at, kind, ref, title, text in hits[:limit]:
        item = {"kind": kind, "job" if kind == "job" else "id": ref, "title": title, "text": _excerpt(text)}
        if at:
            item.update(at=int(at), day=_day(at))
        items.append(item)
    return {"items": items, "total": len(hits), "words": words}
