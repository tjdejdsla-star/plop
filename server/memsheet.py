# -*- coding: utf-8 -*-
"""기억 한 장 (memsheet-1210, 2026-12-10 로드맵 3단계 "사람이 고칠 수 있는 기억").

plop 이 기억하는 것을 사람이 읽고 고칠 수 있는 마크다운 파일로 둔다. 파일이 원본이고, 앱·Mac 편집기 어디서 고쳐도 다음 대화부터 그대로 쓴다.

- 나   data/memory/나.md        '나를 기억하기'(aboutme.py)의 원본. "- " 로 시작하는 줄 하나 = 기억 하나.
                                  ## 칸(기준·답하는 방식·자리·나에 대해·그 밖)이 종류, 줄 끝 "(고정)" 은 늘 함께 건넨다.
                                  aboutme 의 넣기·고치기·잊기(말·설정 화면·AI 가 알아챈 것)는 그대로이고, 저장할 때마다 이 파일을 다시 쓴다.
                                  사람이 파일을 고치면 다음에 읽을 때 받아들인다: 같은 줄은 번호·만든 때를 잇고, 새 줄은 새 기억,
                                  지운 줄은 7일 동안 "기억 되돌려 줘"로 되살린다.
- 프로젝트 data/memory/프로젝트/<이름>.md  그 프로젝트의 일·대화에만 건네는 한 장(자유 글). 사람이 적거나,
                                  답하는 AI 가 `[기억 프로젝트] 문장` 으로 남긴다("## plop 이 알아챈 것" 칸 아래 한 줄).
- 비밀번호·열쇠·학번처럼 보이는 줄은 읽지 않는다(AI 에게 건네지 않고, 저장할 때 뺀 줄로 알린다).

주소  GET /memory                 한 장 목록 [{"id","title","kind","n","updated"}]  (id: "me" 또는 "p-<10자>")
      GET /memory/<id>            {"id","title","kind","text","n","updated","ver","hint"}
      POST /memory/<id>           {"text", "ver"?}  한 장을 통째로 저장. ver 가 지금 것과 다르면 409(다른 곳에서 먼저 바뀜)
                                  답은 GET 과 같고 "skipped": [{"line","why"}] 이 붙는다.
설정  data/config.json "memory": {"project_chars": 1500}
"""
from __future__ import annotations
import hashlib, os, re, threading, time

import config

ME_FILE = "나.md"
PROJ_DIR = "프로젝트"
SHEET_MAX = 12000                 # 한 장 글자 한도
LINE_MAX = 400                    # 손으로 적은 기억 한 줄 한도(말로 넣는 것은 aboutme.MAX_TEXT)
NOTICED = "plop 이 알아챈 것"
_lock = threading.RLock()

ME_HEAD = ("<!-- plop 이 기억하는 나에 대한 것이에요. 한 줄에 하나씩 \"- \" 로 적어요. 고치면 다음 대화부터 그대로 써요.\n"
           "     ## 칸이 종류예요. 줄 끝에 (고정)을 붙이면 늘 함께 건네요. 비밀번호·학번 같은 줄은 읽지 않고 빼요. -->")
PROJ_HEAD = ("<!-- '%s' 일과 대화에만 건네는 기억이에요. 정해 둔 것, 지킬 것, 자주 쓰는 이름처럼 이 프로젝트에서 계속 쓰일 것을 적어요.\n"
             "     자유롭게 적어도 되고, plop 이 알아챈 것은 아래 칸에 한 줄씩 붙어요. 비밀번호·학번 같은 줄은 읽지 않고 빼요. -->")


def conf():   # 설정 칸 읽기는 config.part 하나로
    import config
    return config.part("memory")


def root():
    return os.path.join(config.DATA, "memory")


def me_path():
    return os.path.join(root(), ME_FILE)


def _safe(name):
    n = re.sub(r"[\\/:*?\"<>|\x00-\x1f]+", "-", " ".join(str(name or "").split())).strip(" .-")
    return n[:60] or "이름없음"


def proj_path(name):
    return os.path.join(root(), PROJ_DIR, _safe(name) + ".md")


def sid(name):
    return "p-" + hashlib.sha1(_safe(name).encode("utf-8")).hexdigest()[:10]


def ver(text):
    return hashlib.sha1(str(text or "").encode("utf-8")).hexdigest()[:12]


def _read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError:
        return None


def _write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(text)
    os.replace(tmp, path)


# ------------------------------------------------------------ 나: 읽기·쓰기 (aboutme 가 부른다)
_COMMENT = re.compile(r"<!--.*?-->", re.S)
_BULLET = re.compile(r"^\s*(?:[-*+•·]|\d{1,3}[.)])\s+")
_PIN = re.compile(r"\s*[(（]\s*고정\s*[)）]\s*$")


def _kinds():
    import aboutme
    return aboutme.KINDS


def parse_me(text):
    """나.md → ([{"text","kind","pin"}], [{"line","why"}]). 칸 제목이 종류, 제목 앞 줄은 글로 종류를 짐작한다."""
    import aboutme
    label_to = {v: k for k, v in aboutme.KINDS.items()}
    items, skipped, seen = [], [], set()
    kind = None
    for raw in _COMMENT.sub("", str(text or "")).splitlines():
        line = raw.strip()
        if not line or line.startswith(">") or re.match(r"^#\s", line) or re.match(r"^[-=_*]{3,}$", line):
            continue
        m = re.match(r"^#{2,6}\s*(.+?)\s*#*$", line)
        if m:
            h = m.group(1).strip()
            kind = label_to.get(h) or next((k for lab, k in label_to.items() if lab in h or h in lab), "etc")
            continue
        t = _BULLET.sub("", line)
        pin = bool(_PIN.search(t))
        t = aboutme.clean(_PIN.sub("", t))
        if len(t) < 2:
            continue
        if len(t) > LINE_MAX:
            skipped.append({"line": t[:60], "why": "%d자를 넘어서 읽지 않았어요. 두 줄로 나눠 주세요." % LINE_MAX})
            continue
        why = aboutme.refuse(t if len(t) <= aboutme.MAX_TEXT else t[:aboutme.MAX_TEXT])
        if why:
            skipped.append({"line": t[:60] if not aboutme._SECRET.search(t) else "(비밀처럼 보이는 줄)", "why": why})
            continue
        n = aboutme._norm(t)
        if n in seen:
            continue
        seen.add(n)
        items.append({"text": t, "kind": kind or aboutme.kind_of(t), "pin": pin})
    return items, skipped


def render_me(items):
    import aboutme
    out = ["# 나", "", ME_HEAD, ""]
    for k, label in aboutme.KINDS.items():
        out.append("## " + label)
        for it in sorted([i for i in items if (i.get("kind") or "etc") == k], key=lambda i: (not i.get("pin"), i.get("at") or 0)):
            out.append("- " + it["text"] + (" (고정)" if it.get("pin") else ""))
        out.append("")
    return "\n".join(out).rstrip() + "\n"


def write_me(d):
    """aboutme 의 저장 자료(d)로 나.md 를 다시 쓰고 그 판을 d["sheet"] 에 적는다."""
    text = render_me(d.get("items") or [])
    with _lock:
        _write(me_path(), text)
    d["sheet"] = ver(text)
    return text


def _close(a, b):
    import difflib
    return len(a) >= 4 and difflib.SequenceMatcher(None, a, b).ratio() >= 0.8


def sync_me(store, d):
    """나.md 가 사람 손으로 바뀌었으면 d 에 받아들인다(→ True). 파일이 없으면 지금 자료로 만든다.
    바로 다시 쓰지 않는다(편집기가 열어 둔 파일을 덮지 않게). 다음 저장 때 고른 모양으로 쓴다."""
    import aboutme
    with _lock:
        text = _read(me_path())
        if text is None:
            if "sheet" not in d:   # 처음 옮길 때: 말·대화에서 온 기억은 종류를 다시 짐작한다(옛 판의 "목표로"→표로 같은 잘못 분류)
                for it in d["items"]:
                    if it.get("src") in ("said", "noticed"):
                        it["kind"] = aboutme.kind_of(it["text"])
            write_me(d)
            store.set(aboutme.KEY, d)
            return False
        v = ver(text)
        if v == d.get("sheet"):
            return False
        parsed, skipped = parse_me(text)
        first = "sheet" not in d   # 한 번도 맞춰 본 적 없는 자료(옛 판·되살린 DB)면 파일에 없는 기억도 지우지 않고 합친다
        old = list(d["items"])
        by_norm = {aboutme._norm(i["text"]): i for i in old}
        used, new_items, now = set(), [], time.time()
        fresh = []
        for p in parsed:
            it = by_norm.get(aboutme._norm(p["text"]))
            if it is not None and it["id"] not in used:
                it = dict(it, kind=p["kind"])
                it.pop("pin", None)
                if p["pin"]:
                    it["pin"] = True
                used.add(it["id"])
                new_items.append(it)
            else:
                fresh.append(p)
        for p in fresh:   # 고쳐 쓴 줄(글이 80% 넘게 같음)은 번호·만든 때를 잇는다
            np_ = aboutme._norm(p["text"])
            twin = next((i for i in old if i["id"] not in used and _close(aboutme._norm(i["text"]), np_)), None)
            if twin is not None:
                it = dict(twin, text=p["text"], kind=p["kind"])
                used.add(twin["id"])
            else:
                d["seq"] += 1
                it = {"id": d["seq"], "text": p["text"], "kind": p["kind"], "src": "sheet", "at": now}
            it.pop("pin", None)
            if p["pin"]:
                it["pin"] = True
            new_items.append(it)
        gone = [i for i in old if i["id"] not in used]
        if first:
            new_items += gone
            gone = []
        if gone:
            d["seq"] += 1
            for it in gone:
                d["trash"].append(dict(it, gone=now, by="forget", batch=d["seq"]))
        d["items"] = new_items
        d["sheet"] = v
        d["sheet_skipped"] = skipped[:10]
        store.set(aboutme.KEY, d)
        try:
            store.changed()
        except Exception:
            pass
        return True


# ------------------------------------------------------------ 프로젝트 한 장
def _projects(store):
    try:
        return [r["name"] for r in store.q("SELECT name FROM projects WHERE state='on' ORDER BY updated DESC")]
    except Exception:
        return []


def _title_of(text, fallback):
    m = re.search(r"^#\s+(.+?)\s*$", str(text or ""), re.M)
    return m.group(1).strip() if m else fallback


def _body(text):
    """AI 에게 건넬 글: 설명 주석과 첫 제목 줄을 뺀 나머지(빈 칸 제목도 뺌)."""
    lines = []
    for raw in _COMMENT.sub("", str(text or "")).splitlines():
        s = raw.rstrip()
        if re.match(r"^#\s", s.strip()):
            continue
        lines.append(s)
    # 내용 없는 칸 제목은 뺀다
    out = []
    for i, s in enumerate(lines):
        if re.match(r"^\s*#{2,6}\s", s):
            rest = [x for x in lines[i + 1:] if x.strip()]
            if not rest or re.match(r"^\s*#{2,6}\s", rest[0]):
                continue
        out.append(s)
    return re.sub(r"\n{3,}", "\n\n", "\n".join(out)).strip()


def clean_project(text):
    """사람이 적은 한 장에서 비밀처럼 보이는 줄을 뺀다 → (글, 뺀 줄)."""
    import aboutme
    keep, skipped, inside = [], [], False
    for raw in str(text or "").replace("\r\n", "\n").splitlines():
        s = raw.strip()
        was = inside or "<!--" in s   # 설명 주석 안의 줄은 AI 에게 가지 않으니 그대로 둔다
        if "<!--" in s:
            inside = True
        if "-->" in s:
            inside = False
        if s and not was and aboutme._SECRET.search(s):
            skipped.append({"line": "(비밀처럼 보이는 줄)", "why": "비밀번호나 개인정보처럼 보이는 것은 기억하지 않아요."})
            continue
        keep.append(raw.rstrip())
    return "\n".join(keep).strip() + "\n", skipped


def project_text(name):
    return _read(proj_path(name)) or ""


def project_note(name, chars=None):
    """일·대화 지시문에 붙일 덩어리(없으면 빈 글)."""
    if not name:
        return ""
    body = _body(project_text(name))
    if not body:
        return ""
    lim = int(chars or conf().get("project_chars") or 1500)
    if len(body) > lim:
        body = body[:lim].rsplit("\n", 1)[0] + "\n…"
    return ("[프로젝트 '%s' 기억] 이 프로젝트에서 정해 둔 것과 사정이다. 받은 말과 다르면 받은 말이 먼저다. "
            "관계없는 줄은 무시하고, 기억하고 있다고 굳이 말하지 않는다.\n%s" % (name, body))


def project_add(name, fact):
    """AI 가 알아챈 프로젝트 사정 한 줄을 붙인다 → "added" | "same" | 까닭(글)."""
    import aboutme
    t = aboutme.clean(fact)
    why = aboutme.refuse(t)
    if why:
        return why
    with _lock:
        path = proj_path(name)
        text = _read(path)
        if text is None:
            text = "# %s\n\n%s\n" % (name, PROJ_HEAD % name)
        if aboutme._norm(t) in aboutme._norm(_COMMENT.sub("", text)):
            return "same"
        lines = text.rstrip("\n").split("\n")
        head = next((i for i, s in enumerate(lines) if re.match(r"^\s*##\s*" + re.escape(NOTICED), s)), None)
        if head is None:
            lines += ["", "## " + NOTICED, "- " + t]
        else:
            end = next((i for i in range(head + 1, len(lines)) if re.match(r"^\s*#{1,6}\s", lines[i])), len(lines))
            while end > head + 1 and not lines[end - 1].strip():
                end -= 1
            lines.insert(end, "- " + t)
        new = "\n".join(lines) + "\n"
        if len(new) > SHEET_MAX:
            return "프로젝트 기억이 가득 찼어요."
        _write(path, new)
    return "added"


# ------------------------------------------------------------ 목록·읽기·저장
def _count_proj(text):
    body = _body(text)
    return len([s for s in body.splitlines() if s.strip() and not re.match(r"^\s*#", s)])


def _when(path):
    try:
        return int(os.path.getmtime(path))
    except OSError:
        return None


def _sheet_files():
    d = os.path.join(root(), PROJ_DIR)
    try:
        return [os.path.join(d, f) for f in sorted(os.listdir(d)) if f.endswith(".md") and not f.startswith(".")]
    except OSError:
        return []


def find(store, id_):
    """id → ("me", None, 경로) 또는 ("project", 이름, 경로). 없으면 None."""
    if id_ == "me":
        return "me", None, me_path()
    for name in _projects(store):
        if sid(name) == id_:
            return "project", name, proj_path(name)
    for p in _sheet_files():   # 이름이 바뀌었거나 꺼진 프로젝트의 한 장
        name = _title_of(_read(p), os.path.basename(p)[:-3])
        if sid(os.path.basename(p)[:-3]) == id_ or sid(name) == id_:
            return "project", name, p
    return None


def listing(store):
    import aboutme
    me = aboutme.listing(store)   # 나.md 가 바뀌었으면 여기서 받아들인다
    out = [{"id": "me", "title": "나", "kind": "me", "n": len(me["items"]), "updated": _when(me_path())}]
    seen = set()
    for name in _projects(store):
        p = proj_path(name)
        seen.add(os.path.realpath(p))
        out.append({"id": sid(name), "title": name, "kind": "project", "n": _count_proj(_read(p) or ""), "updated": _when(p)})
    for p in _sheet_files():
        if os.path.realpath(p) in seen:
            continue
        text = _read(p) or ""
        out.append({"id": sid(os.path.basename(p)[:-3]), "title": _title_of(text, os.path.basename(p)[:-3]), "kind": "project",
                    "n": _count_proj(text), "updated": _when(p), "old": True})
    return {"sheets": out, "dir": config.home_short(root()) if hasattr(config, "home_short") else root()}


def read(store, id_):
    import aboutme
    hit = find(store, id_)
    if not hit:
        return None
    kind, name, path = hit
    if kind == "me":
        info = aboutme.listing(store)
        text = _read(path)
        if text is None:
            with aboutme._lock:
                write_me(aboutme._load(store))
            text = _read(path) or ""
        return {"id": "me", "title": "나", "kind": "me", "text": text, "ver": ver(text), "n": len(info["items"]),
                "updated": _when(path), "hint": "한 줄에 하나씩 \"- \" 로 적어요. ## 칸이 종류, 줄 끝 (고정)은 늘 함께 건네요."}
    text = _read(path)
    if text is None:
        text = "# %s\n\n%s\n" % (name, PROJ_HEAD % name)
    return {"id": id_, "title": name, "kind": "project", "text": text, "ver": ver(_read(path) or ""), "n": _count_proj(text),
            "updated": _when(path), "hint": "'%s' 일과 대화에만 건네요. 자유롭게 적어요." % name}


class Stale(Exception):
    pass


def save(store, id_, text, base_ver=None):
    import aboutme
    hit = find(store, id_)
    if not hit:
        raise LookupError("그런 기억 한 장은 없어요.")
    kind, name, path = hit
    text = str(text or "").replace("\r\n", "\n")
    if len(text) > SHEET_MAX:
        raise ValueError("한 장은 %d자까지예요." % SHEET_MAX)
    if kind == "me":
        with aboutme._lock, _lock:   # 잠그는 차례는 늘 aboutme → memsheet
            cur = _read(path)
            if base_ver and cur is not None and ver(cur) != base_ver:
                raise Stale("다른 곳에서 먼저 바뀌었어요. 다시 열어 주세요.")
            parsed, skipped = parse_me(text)
            _write(path, text)
            d = aboutme._load(store)          # 받아들이기(sync_me)
            aboutme._save(store, d)           # 고른 모양으로 다시 씀(뺀 줄은 사라짐)
        out = read(store, id_)
        out["skipped"] = skipped
        return out
    with _lock:
        cur = _read(path)
        if base_ver and cur is not None and ver(cur) != base_ver:
            raise Stale("다른 곳에서 먼저 바뀌었어요. 다시 열어 주세요.")
        body, skipped = clean_project(text)
        if not re.search(r"^#\s", body, re.M):
            body = "# %s\n\n" % name + body
        _write(path, body)
    out = read(store, id_)
    out["skipped"] = skipped
    return out


# ------------------------------------------------------------ 서버
def install(srv):
    store = srv.STORE
    Bad = srv.Bad

    def r_list(h, qs):
        return listing(store)

    def r_one(h, qs, id_):
        out = read(store, id_)
        if out is None:
            raise Bad(404, "그런 기억 한 장은 없어요.")
        return out

    def r_save(h, qs, id_):
        d = h.body() or {}
        if not isinstance(d.get("text"), str):
            raise Bad(400, "text 가 필요해요.")
        try:
            return save(store, id_, d["text"], d.get("ver") if isinstance(d.get("ver"), str) else None)
        except LookupError as e:
            raise Bad(404, str(e))
        except Stale as e:
            raise Bad(409, str(e))
        except ValueError as e:
            raise Bad(400, str(e))

    srv.ROUTES += [(r"/memory", "GET", r_list), (r"/memory/(me|p-[0-9a-f]{10})", "GET", r_one),
                   (r"/memory/(me|p-[0-9a-f]{10})", "POST", r_save)]
