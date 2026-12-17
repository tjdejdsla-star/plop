"""저장된 대화와 메모 찾기. 단어 일치 수와 시각으로 정렬한 뒤 보여 줄 줄만 꾸민다."""
import json
import sqlite3
from operator import itemgetter

from thread_read import select_ids


def score(text, words):
    if not words:
        return 0
    folded = text.lower()
    return sum(word in folded for word in words)


def _words(query):
    try:
        from find import parse
        words = parse(query)["words"]
    except Exception:
        words = query.split()
    return [word.lower() for word in words if word]


def _day(at):
    try:
        from find import day_text
        return day_text(at)
    except Exception:
        return ""


def _excerpt(text):
    return " ".join(text.split())[:160]


def find_talk(st, q, limit=12):
    words = _words(q)
    hits = []
    for row in st.q("SELECT id, role, text, at FROM talk ORDER BY id DESC LIMIT 4000"):
        matches = score(str(row["text"] or ""), words)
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
    for row in rows:
        try:
            notes = json.loads(row["notes"]) or []
        except ValueError:
            continue
        for note in notes:
            text = str(note.get("t") or "") if isinstance(note, dict) else str(note)
            matches = score(text, words)
            if matches or not words:
                at = note.get("at") if isinstance(note, dict) else None
                yield matches, float(at) if isinstance(at, (int, float)) else 0, "job", row["id"], row["title"], text


def _link_notes(store, words):
    try:
        rows = store.q("SELECT * FROM memos ORDER BY id DESC LIMIT 2000")
    except sqlite3.Error:
        return  # 링크 메모를 쓰지 않는 저장소도 있다.
    for row in rows:
        memo = dict(row)
        matches = 0
        if words:
            text = " ".join(str(memo.get(k) or "") for k in ("title", "summary", "intent", "url"))
            matches = score(text, words)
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
