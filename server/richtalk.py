# -*- coding: utf-8 -*-
"""대화 답을 내용에 맞는 모양으로: 곳·작품 카드(사진·주소·지도), 일정, 견주기, 큰 숫자, 차트, 영상, 링크 (richtalk-1225, 2026-12-25 사용자
"다양한 형식으로 출력됐으면 좋겠어 사진도 보여주고", "상황에 따라 다르게 … 다양한 출력을 유동적으로").

답하는 AI 는 글 사이에 블록만 적는다(prompts/talk.md). 사진·지도·주소는 plop 이 찾아 붙이고, 카드의 모양은 내용을 보고 look_of 가 고른다.
  ```곳      이름 | 한 줄 까닭 | 지도에서 찾을 이름
  ```카드    이름 | 한 줄 까닭 | 사진으로 찾을 이름      (영화·책·물건)
  ```일정    때 | 할 것 | 한 줄 | 지도에서 찾을 이름(갈 곳일 때만)
  ```비교    첫 줄 `| 가 | 나`(셋까지), 다음부터 `따질 것 | 가의 값 | 나의 값`
  ```숫자    값 | 무엇 | 한 줄                          (넷까지)
  ```차트    첫 줄 `제목 | 단위 | 선`(또는 막대), 다음부터 `이름 | 값`. 두 줄기면 첫 줄 끝에 이름 둘, 다음부터 값 둘
  사용자가 바란 모양이 있으면 이름 뒤에 적는다: ```곳 목록 (크게, 목록, 넘겨)

화면으로 가는 글 덩이(talk.blocks)는 더하기만 한다. 옛 앱은 모르는 칸을 지나치고 지금처럼 글과 표로 그린다.
  {"t": "cards", "kind": "place"|"thing"|"plan", "look": "big"|"list"|"flip"|"poster"|"plan",
   "items": [{name, say, when?, url?, photo?, ratio?, src?, addr?, tel?, map?, lat?, lon?, no?}],
   "map"?: {light, dark, pins: [{no, name, x, y, lat, lon}]}, "text": 글로 적은 목록}
  {"t": "table", …, "versus": [{name, photo?, ratio?, src?}]}        표의 둘째 칸부터가 견주는 것
  {"t": "table", …, "chart": {style, title, unit, labels, series: [{name, values}], hot?}}
  {"t": "p", …, "stat": [{value, name, say}]}
  {"t": "p"|"li", …, "video": {url, id, title, by, thumb, solo?}}   solo 면 그 줄의 글은 링크뿐이니 카드만 그린다
  {"t": "p"|"li", …, "link": {url, title, site}}                    줄 전체가 링크 하나인 것
사진은 talk.media 에도 "in": "cards" 를 달고 그대로 있다(옛 앱은 맨 아래에 그림). 새 화면은 그것을 두 번 그리지 않는다.

끄기: config richtalk false (블록은 글 목록과 표로 보인다).
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
import re
import subprocess
import threading
import time
from urllib.parse import quote, urlsplit

import config
import oops

HERE = os.path.dirname(os.path.abspath(__file__))
LOOK = os.path.join(HERE, "tools", "places", "look.swift")
KINDS = {"곳": "place", "장소": "place", "카드": "thing", "일정": "plan", "비교": "versus", "숫자": "stat", "차트": "chart"}
CARD = ("place", "thing", "plan")
LOOKS = {"크게": "big", "목록": "list", "넘겨": "flip"}
CARDS = 6          # 답 하나에 사진을 찾아 붙이는 카드
VIDEOS = 2
PICS = 5           # 카드 하나에 견줘 보는 사진
WAIT = 7           # 사진과 지도를 기다리는 가장 긴 시간(초). 넘으면 찾은 만큼만 보인다
_FENCE = re.compile(r"^[ \t]*(?:```|~~~)[ \t]*(%s)(?:[ \t]+(\S+))?[ \t]*\n(.*?)(?:^[ \t]*(?:```|~~~)[ \t]*$|\Z)" % "|".join(KINDS), re.M | re.S)
_URL = r"https?://[^\s<>()\[\]\"'`]+"
_LINK = re.compile(r"\[([^\]\n]*)\]\((%s)\)" % _URL)
_SOLO = re.compile(r"\*{0,2}(?:\[([^\]\n]*)\]\((%s)\)|<?(%s)>?)\*{0,2}[.]?" % (_URL, _URL))
_TUBE = re.compile(r"https?://(?:www\.|m\.)?(?:youtube\.com/(?:watch\?(?:[^\s&]+&)*v=|shorts/|live/)|youtu\.be/)([\w-]{11})")
_TALL = re.compile(r"포스터|표지|책|poster|cover", re.I)
_NUM = re.compile(r"[-+−–]?\d[\d,]*(?:\.\d+)?")


def on():
    return config.get().get("richtalk") is not False


# ------------------------------------------------------------------ 블록 읽기
def _cells(line, marks=True):
    line = (re.sub(r"^\s*(?:[-*+•]\s+|\d{1,2}[.)]\s+)", "", line) if marks else line).strip().strip("|")
    return [c.strip() for c in line.split("|")]


def _plain(s):
    return " ".join(re.sub(r"[*`_#]{1,3}(?=\S)|(?<=\S)[*`_]{1,3}", "", _LINK.sub(r"\1", s)).split())


def _cards(body, plan=False):
    """블록의 줄 → [{"name", "say", "find", "when"?, "url"?}]. 일정은 갈 곳을 적은 줄만 찾는다(find)."""
    out = []
    for line in body.split("\n"):
        cells = _cells(line)
        when = _plain(cells.pop(0)) if plan and len(cells) > 1 else ""
        name = _plain(cells[0])
        if not name or set(line.strip()) <= set("|-: "):
            continue
        link = _LINK.search(line) or re.search(r"()(%s)" % _URL, line)
        say, find = ([_plain(re.sub(_URL, "", _LINK.sub(r"\1", c))) for c in cells[1:]] + ["", ""])[:2]
        item = {"name": name[:60], "say": say[:120], "find": (find or ("" if plan else name))[:60]}
        if when:
            item["when"] = when[:20]
        if link:
            item["url"] = link[2]
        if plan or all(x["name"] != item["name"] for x in out):
            out.append(item)
    return out[:12]


def _versus(body):
    """블록의 줄 → 표의 줄들(첫 줄은 견주는 것의 이름). 첫 칸이 "사진" 이면 눈에 보이는 것이라 사진도 찾는다. 견줄 것이 둘이 안 되면 None."""
    rows = [_cells(x) for x in body.split("\n") if x.strip() and not set(x.strip()) <= set("|-: ")]
    raw = next((x for x in body.split("\n") if x.strip()), "")
    if rows and raw.strip().startswith("|") and not raw.strip().strip("|").startswith("|") and len(rows) > 1 and len(rows[0]) == len(rows[1]) - 1:
        rows[0].insert(0, "")   # 첫 칸을 비운 머리 줄
    rows = [[_plain(c) for c in r[:4]] for r in rows]
    width = len(rows[0]) if rows else 0
    if len(rows) < 2 or width < 3:
        return None
    return [(r + [""] * width)[:width] for r in rows[:12]]


def _stats(body):
    out = [([_plain(c) for c in _cells(x)] + ["", ""])[:3] for x in body.split("\n") if x.strip() and not set(x.strip()) <= set("|-: ")]
    return [{"value": v[:24], "name": n[:40], "say": t[:80]} for v, n, t in out if v and n][:4]


def _number(s):
    m = _NUM.search(s)
    return float(m[0].replace(",", "").replace("−", "-").replace("–", "-")) if m else None


def _chart(body):
    """블록의 줄 → 차트. 그릴 값이 둘이 안 되면 None."""
    rows = [_cells(x, marks=False) for x in body.split("\n") if x.strip() and not set(x.strip()) <= set("|-: ")]
    if not rows:
        return None
    head = [] if len(rows[0]) == 2 and _NUM.fullmatch(rows[0][1]) else rows.pop(0)
    title, unit, style = ([_plain(c) for c in head] + ["", "", ""])[:3]
    names = [_plain(c) for c in head[3:5]]
    labels, values, hot = [], [], None
    for r in rows[:40]:
        nums = [_number(c) for c in r[1:1 + max(1, len(names))]]
        if len(nums) < max(1, len(names)) or None in nums:
            continue
        if r[0].startswith("*") and not r[0].startswith("**"):
            hot = len(labels)
        labels.append(_plain(r[0].lstrip("*").strip()))
        values.append(nums)
    if len(labels) < 2:
        return None
    out = {"style": "line" if "선" in style or "line" in style.lower() else "bar", "title": title, "unit": unit, "labels": labels,
           "series": [{"name": n, "values": [v[k] for v in values]} for k, n in enumerate(names or [""])]}
    if len(out["series"]) > 1:
        out["style"] = "line"
    if hot is not None:
        out["hot"] = hot
    return out


def _show(v, unit):
    return ("%d" % v if v == int(v) else "%s" % v) + unit


def block(head, lines):
    """글 덩이 하나(readable.doc_blocks 가 부른다). head 는 블록 첫 줄의 이름. 이 조각의 것이 아니거나 읽을 수 없으면 None."""
    lang, _, want = head.partition(" ")
    if lang not in KINDS:
        return None
    kind, body = KINDS[lang], "\n".join(lines)
    if kind == "chart":
        c = _chart(body)
        if not c:
            return None
        many = len(c["series"]) > 1
        rows = [[c["title"] or "이름"] + [s["name"] if many else (c["unit"] or "값") for s in c["series"]]]
        rows += [[l] + [_show(s["values"][i], c["unit"]) for s in c["series"]] for i, l in enumerate(c["labels"])]
        return dict({"t": "table", "rows": rows, "head": True}, **({"chart": c} if on() else {}))
    if kind == "versus":
        rows = _versus(body)
        if rows and rows[0][0] == "사진":   # 눈에 보이는 것을 견준다는 표시(_entries)
            rows[0][0] = ""
        return rows and dict({"t": "table", "rows": rows, "head": True}, **({"versus": [{"name": n} for n in rows[0][1:]]} if on() else {}))
    if kind == "stat":
        got = _stats(body)
        text = "\n".join("**%s** %s" % (x["value"], " · ".join(y for y in (x["name"], x["say"]) if y)) for x in got)
        return got and dict({"t": "p", "text": text}, **({"stat": got} if on() else {})) or None
    items = _cards(body, kind == "plan")
    if not items:
        return None
    text = "\n".join("· " + ": ".join(y for y in (" ".join(z for z in (x.get("when"), "**%s**" % x["name"]) if z), x["say"]) if y) for x in items)
    if not on():
        return {"t": "p", "text": text}
    items = [{k: v for k, v in x.items() if k != "find"} for x in items]
    b = {"t": "cards", "kind": kind, "items": items, "text": text}
    if want.strip() in LOOKS and kind != "plan":
        b["ask"] = LOOKS[want.strip()]
    return dict(b, look=look_of(b, True))


def look_of(b, wait=False):
    """카드의 모양을 내용으로 고른다. 많으면 목록, 사진 말고 볼 것이 없으면 넘겨 보기, 사진과 글이 함께 중요하면 큰 사진.
    wait: 아직 사진을 찾기 전이니 다 있을 것으로 친다."""
    rows, n = b["items"], len(b["items"])
    if b.get("kind") == "plan":
        return "plan"
    pics = n if wait else sum(1 for x in rows if x.get("photo"))
    if pics * 2 < n or not pics:
        return "list"   # 사진이 거의 없으면 글이 주인이다
    if b.get("ask"):
        return b["ask"]
    say = sum(len(x.get("say") or "") for x in rows) / n
    tall = sum(1 for x in rows if x.get("photo") and x.get("ratio", 1) <= 0.8) * 2 > pics and b.get("kind") == "thing"
    if n == 1:
        return "big"
    if say < 5:
        return "flip"
    if n > 4 or say > 45 and n > 2:
        return "list"
    return "poster" if tall else "big"


def flatten(s):
    """블록을 모르는 자리(알림, 복사한 글, 옛 화면)에 갈 글: 카드는 목록으로, 차트는 표로."""
    if not isinstance(s, str) or "```" not in s and "~~~" not in s:
        return s

    def one(m):
        b = block(m[1], m[3].split("\n"))
        if not b:
            return m[3]
        if b["t"] == "table":
            rows = ["| " + " | ".join(r) + " |" for r in b["rows"]]
            return "\n".join(rows[:1] + ["|" + "---|" * len(b["rows"][0])] + rows[1:]) + "\n"
        return "\n".join("- " + re.sub(r"^· ", "", line) for line in b["text"].split("\n")) + "\n"
    return _FENCE.sub(one, s)


def links(blocks):
    """글 덩이에 영상과 링크를 알아본다: 유튜브 주소가 있는 줄에 video, 줄 전체가 링크 하나면 link."""
    if not on():
        return blocks
    seen = set()
    for b in blocks:
        if b.get("t") not in ("p", "li") or "http" not in (b.get("text") or ""):
            continue
        text = b["text"].strip()
        solo, tube = _SOLO.fullmatch(text), _TUBE.search(text)
        if tube and tube[1] not in seen and len(seen) < VIDEOS:
            seen.add(tube[1])
            label = next((m[1] for m in _LINK.finditer(text) if tube[1] in m[2]), "")
            b["video"] = dict({"url": "https://www.youtube.com/watch?v=" + tube[1], "id": tube[1], "title": label or "영상"}, **({"solo": True} if solo else {}))
        elif solo and not tube:
            url = solo[2] or solo[3]
            site = re.sub(r"^www\.", "", urlsplit(url).hostname or "")
            b["link"] = {"url": url, "title": solo[1] if solo[1] and solo[1] != url else site, "site": site}
    return blocks


# ------------------------------------------------------------------ 찾아 붙이기
def names(s):
    """블록에 적힌 이름과 찾을 이름 모두(worker._saw_names)."""
    return [n for x in _entries(str(s or "")) for n in (x["name"], x["find"]) if n]


def _entries(ans):
    """답의 블록에서 사진이나 지도를 붙일 것을 나온 차례대로. fill 이 같은 차례로 센다."""
    out = []
    for m in _FENCE.finditer(ans):
        kind = KINDS[m[1]]
        if kind in CARD:
            out += [dict(x, kind=kind) for x in _cards(m[3], kind == "plan")]
        elif kind == "versus":
            rows = _versus(m[3]) or [[""]]
            out += [{"name": n, "find": n if rows[0][0] == "사진" else "", "kind": kind} for n in rows[0][1:]]
    return out


_building = threading.Lock()


def _tool():
    """장소·글자 살펴보기 도구. 나눠 주는 판의 bin/ 에 있거나, 개발자 도구가 있으면 한 번 만들어 둔다. 없으면 None(사진과 링크만 붙는다)."""
    import devkit
    cmd = devkit.swift("plop-look", LOOK)
    if not cmd or len(cmd) == 1:
        return cmd
    made = os.path.join(os.path.dirname(LOOK), ".bin", "look")
    with _building:
        if not os.path.isfile(made) or os.path.getmtime(made) < os.path.getmtime(LOOK):
            os.makedirs(os.path.dirname(made), exist_ok=True)
            new = made + ".new"
            subprocess.run(["/usr/bin/xcrun", "swiftc", "-O", "-suppress-warnings", LOOK, "-o", new], check=True, timeout=240,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            os.replace(new, made)
    return [made]


def ready():
    """서버가 켜지면 뒤에서 도구를 만들어 둔다. 첫 답이 기다리지 않게."""
    def run():
        with oops.quiet():
            _tool()
    if on():
        threading.Thread(target=run, daemon=True, name="look-build").start()


def _look(ask, wait):
    if _building.locked():
        return {}   # 도구를 만드는 중이면 이번에는 사진만
    cmd = _tool()
    if not cmd:
        return {}
    r = subprocess.run(cmd, input=json.dumps(ask).encode(), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=max(1, wait))
    return json.loads(r.stdout or b"{}")


def _best(rows, seen, tall, scene):
    """후보 가운데 붙일 그림: 글자가 덮은 것(포스터와 표지는 원래 글자가 있다), 사진이 아닌 것, 모양이 안 맞는 것, 곳인데 사람만 보이는 것은 뒤로, 나머지는 찾은 차례대로."""
    def cost(k):
        shape = rows[k]["size"][0] / rows[k]["size"][1]
        text, odd, crowd = seen[k]
        off = abs(shape - 0.7) * 2 if tall else max(0, 0.9 - shape) + max(0, shape - 2)
        return min(1, text * (1 if tall else 4)) + (0 if tall else odd) + (crowd if scene else 0) + min(1, off) + k * 0.08
    return min(range(len(rows)), key=cost) if rows else None


def _tube(vid, folder):
    """영상의 제목과 첫 장면. 없는 영상이면 None."""
    import webphotos
    try:
        d = json.loads(webphotos._read("https://www.youtube.com/oembed?format=json&url=https://www.youtube.com/watch?v=" + vid, 200_000, 4))
        pic = None
        for size in ("maxresdefault", "hqdefault"):
            try:
                pic = webphotos.keep(webphotos._read("https://i.ytimg.com/vi/%s/%s.jpg" % (vid, size), 2_000_000, 4), folder)
            except OSError:
                continue
            if pic:
                break
        return {"title": str(d.get("title") or "")[:120], "by": str(d.get("author_name") or "")[:60], "pic": pic}
    except (OSError, ValueError):
        return None


def enrich(ans, heard, folder, room=CARDS):
    """답의 블록과 영상에 붙일 것을 한꺼번에 찾는다 → (media_files 에 더할 그림들, talk.extra["rich"]). heard(말, 인터넷에서 찾은 말만인가) 는 인터넷에 보내도 되는 말만 남기는 문."""
    import webphotos
    if not on():
        return [], None
    todo = _entries(ans)
    tubes = list(dict.fromkeys(_TUBE.findall(ans)))[:VIDEOS]
    if not todo and not tubes:
        return [], None
    end = time.monotonic() + WAIT
    left = lambda: max(0.1, end - time.monotonic())
    ok = lambda x, s: heard(s, x["kind"] == "plan") or heard(x["name"], x["kind"] == "plan")   # 일정에는 사용자의 병원, 학원도 적힌다. 인터넷에서 찾은 곳만 찾는다
    pool = ThreadPoolExecutor(max_workers=12)
    try:
        first = [i for i, x in enumerate(todo) if x["find"]][:CARDS]
        near = [x["kind"] in ("place", "plan") and i in first for i, x in enumerate(todo)]
        asks = [ok(x, x["name"] if x["kind"] == "place" else x["find"]) if i in first else "" for i, x in enumerate(todo)]
        spots = [ok(x, x["find"]) if at else "" for at, x in zip(near, todo)]
        shots = [pool.submit(webphotos.candidates, a, PICS, folder) if a else None for a in asks]
        plays = {v: pool.submit(_tube, v, folder) for v in tubes}
        want = [i for i, s in enumerate(spots) if s]
        stem = os.path.join(folder, "지도-" + hashlib.sha256("\n".join(spots).encode()).hexdigest()[:20])
        os.makedirs(folder, exist_ok=True)
        where = pool.submit(_look, {"places": [spots[i] for i in want], "map": stem}, left()) if want else None
        rows = []
        for s in shots:
            try:
                rows.append(s.result(left()) if s else [])
            except Exception as e:
                oops.note(e)
                rows.append([])
        looks = {}
        if any(len(r) > 1 for r in rows):
            with oops.quiet():
                looks = _look({"pics": [[c["path"] for c in r] for r in rows]}, min(3, left()))
        files, items = [], [{} for _ in todo]

        def put(path, name, what):
            files.append({"path": path, "kind": "image", "name": os.path.basename(path), "caption": name, "in": what})
            return len(files) - 1
        used = set()
        for i, (x, r) in enumerate(zip(todo, rows)):
            got = items[i]
            seen = (looks.get("seen") or [])[i:i + 1]
            keep = [(c, w) for c, w in zip(r, seen[0] if seen else [(0, 0, 0)] * len(r)) if c["path"] not in used]
            k = _best([c for c, _ in keep], [w for _, w in keep], bool(_TALL.search(x["find"])), x["kind"] in ("place", "plan"))
            if k is not None:
                c = keep[k][0]
                used.add(c["path"])
                got.update(photo=put(c["path"], x["name"], "cards"), src=c["src"], ratio=round(c["size"][0] / c["size"][1], 3))
        out = {"items": items}
        found = {}
        if where:
            try:
                found = where.result(left())
            except Exception as e:
                oops.note(e)
        for i, p in zip(want, found.get("places") or []):
            if p:
                items[i].update({k: p[k] for k in ("addr", "tel", "lat", "lon", "abroad") if p.get(k)}, spot=p.get("name") or "")
        for i in want:
            items[i]["map"] = _map_url(items[i], spots[i])
        m = found.get("map")
        if m:
            out["map"] = {"light": put(m["light"], "지도", "map"), "dark": put(m["dark"], "지도", "map"),
                          "pins": [{"card": want[p["i"]], "x": round(p["x"], 4), "y": round(p["y"], 4)} for p in m["pins"]]}
        for v, f in plays.items():
            try:
                t = f.result(left())
            except Exception as e:
                oops.note(e)
                continue
            if t:
                out.setdefault("videos", {})[v] = dict({"title": t["title"], "by": t["by"]}, **({"thumb": put(t["pic"]["path"], t["title"], "video")} if t["pic"] else {}))
        return files, out
    finally:
        pool.shutdown(wait=False)


def _map_url(it, name):
    """지도 앱으로 여는 주소: 우리나라는 카카오맵, 바깥은 Apple 지도. 자리를 모르면 이름으로 찾는 화면."""
    if it.get("lat") is None:
        return "https://map.kakao.com/link/search/" + quote(name)
    if it.get("abroad"):
        return "https://maps.apple.com/?ll=%.6f,%.6f&q=%s" % (it["lat"], it["lon"], quote(it.get("spot") or name))
    return "https://map.kakao.com/link/map/%s,%.7f,%.7f" % (quote((it.get("spot") or name).replace(",", " ")), it["lat"], it["lon"])


def fill(d, extra, tid):
    """화면으로 나가는 말 하나(d)의 글 덩이에 찾아 둔 사진·지도·영상 정보를 끼운다. 받은 덩이는 고치지 않고 새로 만든다."""
    got = (extra or {}).get("rich") if isinstance(extra, dict) else None
    if not got or not d.get("blocks"):
        return
    url = lambda n: "/talk/%s/media/%d" % (tid, base + n)
    items, base, out, n = got.get("items") or [], int(got.get("at") or 0), [], 0   # n: 답에 나온 차례대로 센 것(_entries)
    m = got.get("map") or {}

    def put(x):
        g = items[n] if n < len(items) else {}
        x = dict(x, **{k: g[k] for k in ("src", "ratio", "addr", "tel", "map", "lat", "lon") if g.get(k) is not None})
        if g.get("photo") is not None:
            x["photo"] = url(g["photo"])
        return x
    for b in d["blocks"]:
        if b.get("t") == "cards":
            rows, pins = [], []
            for x in b["items"]:
                x, at = put(x), [p for p in m.get("pins") or [] if p["card"] == n]
                if at:
                    x["no"] = len(pins) + 1
                    pins.append({"no": x["no"], "name": x["name"], "x": at[0]["x"], "y": at[0]["y"], "lat": x["lat"], "lon": x["lon"]})
                rows.append(x)
                n += 1
            if len(pins) == 1:   # 하나뿐이면 번호가 필요 없다
                next(x for x in rows if x.get("no")).pop("no")
            b = dict(b, items=rows)
            b["look"] = look_of(b)
            if b["look"] == "flip":   # 사진만 보려는 답이다. 갈 곳은 사진을 누르면 나온다
                for x in rows:
                    x.pop("no", None)
            elif pins:
                b["map"] = {"light": url(m["light"]), "dark": url(m["dark"]), "pins": pins}
        elif b.get("versus"):
            rows = []
            for x in b["versus"]:
                rows.append(put(x))
                n += 1
            b = dict(b, versus=rows)
        elif b.get("video"):
            v = (got.get("videos") or {}).get(b["video"]["id"])
            if v:
                more = {k: v[k] for k in ("title", "by") if v.get(k)}
                if v.get("thumb") is not None:
                    more["thumb"] = url(v["thumb"])
                b = dict(b, video=dict(b["video"], **more))
            else:   # 찾아보니 없는 영상: 글로만 둔다
                b = {k: x for k, x in b.items() if k != "video"}
        out.append(b)
    d["blocks"] = out
