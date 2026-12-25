# -*- coding: utf-8 -*-
"""대화 답의 카드·지도·차트·영상·링크 (richtalk.py). 바깥에 나가지 않고, 지어낸 말로만 본다."""
import os
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
os.environ.setdefault("PLOP_DATA", tempfile.mkdtemp(prefix="rich-data-"))
import mediaout, readable, richtalk, webphotos  # noqa: E401,E402

bad = 0


def check(what, ok, got=""):
    global bad
    bad += not ok
    print("%s %s%s" % ("통과" if ok else "실패", what, "" if ok else " → %r" % (got,)))


PLACES = """**별빛온실**이 가장 나아요. 실내라 비가 와도 괜찮아요.

```곳
별빛온실 | 실내라 비 와도 괜찮아요 | 별빛수목원
- **달마루 전망대** | 해 질 때 좋아요. [안내](https://example.com/moon)
| 구름다리 | |
```

차로 20분쯤 걸려요."""
b = readable.talk_blocks(PLACES)
check("글, 카드, 글 차례", [x["t"] for x in b] == ["p", "cards", "p"], b)
c = b[1]
check("카드 셋과 이름", [x["name"] for x in c["items"]] == ["별빛온실", "달마루 전망대", "구름다리"], c)
check("찾을 이름은 화면에 안 보냄", not any("find" in x for x in c["items"]))
check("근거 링크는 카드에", c["items"][1].get("url") == "https://example.com/moon" and "안내" in c["items"][1]["say"], c["items"][1])
check("옛 앱이 읽을 글", c["text"].startswith("· **별빛온실**: 실내라") and "별빛수목원" not in c["text"], c["text"])
rich, plain = readable.md_rich(PLACES), readable.md_plain(PLACES)
check("옛 화면은 목록으로", "- **별빛온실**: 실내라" in rich and "```" not in rich and "별빛수목원" not in rich, rich)
check("글만 보는 자리도 깨끗", "· 별빛온실: 실내라" in plain and "|" not in plain and "`" not in plain, plain)
half = readable.talk_blocks("여기요.\n\n```곳\n별빛온실 | 실내")
check("쓰는 중인 블록도 카드로", half[-1]["t"] == "cards" and half[-1]["items"][0]["name"] == "별빛온실", half)
check("이름 모으기", richtalk.names(PLACES) == ["별빛온실", "별빛수목원", "달마루 전망대", "달마루 전망대", "구름다리", "구름다리"], richtalk.names(PLACES))

line = readable.talk_blocks("```차트\n내일 기온 | 도 | 선\n6시 | -9\n* 14시 | 1\n22시 | −6도\n```")[0]
check("선 차트", line["chart"]["style"] == "line" and line["chart"]["series"][0]["values"] == [-9, 1, -6] and line["chart"]["hot"] == 1, line)
check("옛 앱은 표로", line["t"] == "table" and line["rows"][1] == ["6시", "-9도"] and line["head"], line)
two = readable.talk_blocks("```차트\n주간 기온 | 도 | 선 | 최고 | 최저\n월 | 3 | -5\n화 | 5 | -2\n```")[0]
check("두 줄기", [s["name"] for s in two["chart"]["series"]] == ["최고", "최저"] and two["rows"][0] == ["주간 기온", "최고", "최저"], two)
bar = readable.talk_blocks("```차트\n가 | 1,200\n나 | 900\n```")[0]
check("머리 줄을 빠뜨려도", bar["chart"]["style"] == "bar" and bar["chart"]["labels"] == ["가", "나"] and bar["chart"]["series"][0]["values"][0] == 1200, bar)
check("값이 없으면 차트가 아님", all("chart" not in x for x in readable.talk_blocks("```차트\n제목 | 원 | 막대\n가 | 모름\n```")))
check("보통 코드는 그대로", readable.talk_blocks("```python\nprint(1)\n```")[0] == {"t": "code", "text": "print(1)", "lang": "python"})

v = readable.talk_blocks("이 영상이 좋아요.\n\n[느린 산책](https://youtu.be/abcdefghijk)\n\n[겨울 안내](https://www.example.com/a)\n\n자세한 것은 [여기](https://example.com)에 있어요.")
check("영상 줄", v[1].get("video", {}).get("id") == "abcdefghijk" and v[1]["video"].get("solo") and v[1]["video"]["title"] == "느린 산책", v[1])
check("링크 줄", v[2].get("link") == {"url": "https://www.example.com/a", "title": "겨울 안내", "site": "example.com"}, v[2])
check("글 속 링크는 글로", "link" not in v[3], v[3])
check("주소만 적은 영상", readable.has_rich_md("https://www.youtube.com/watch?v=abcdefghijk"))

# ---- 찾아 붙이기 (인터넷과 도구는 가짜로)
room = tempfile.mkdtemp(prefix="rich-pic-")
asked, looked = [], []


def fake_pics(subject, limit, folder):
    asked.append(subject)
    out = []
    for k, size in enumerate([(800, 600), (900, 600)]):
        p = os.path.join(folder, "%s-%d.jpg" % (subject, k))
        open(p, "wb").write(b"x")
        out.append({"path": p, "src": "https://example.com/%d" % k, "size": size})
    return out


def fake_look(ask, wait):
    looked.append(ask)
    out = {"seen": [[[0.5, 0, 0], [0, 0, 0]] for _ in ask.get("pics") or []]}
    if ask.get("places"):
        out["places"] = [{"name": "별빛수목원", "addr": "달빛로 1", "tel": "02-000-0000", "lat": 37.5, "lon": 127.0}] + [None] * (len(ask["places"]) - 1)
        out["map"] = {"light": ask["map"] + "-light.png", "dark": ask["map"] + "-dark.png", "pins": [{"i": 0, "x": 0.5, "y": 0.25}]}
    return out


webphotos.candidates, richtalk._look = fake_pics, fake_look
richtalk._tube = lambda vid, folder: {"title": "진짜 제목", "by": "느린 산책", "pic": {"path": os.path.join(folder, "v.jpg")}} if vid == "abcdefghijk" else None
heard = lambda s, web=False: "" if "구름" in s else s
files, got = richtalk.enrich(PLACES, heard, room)
check("내보내면 안 되는 이름은 묻지 않음", sorted(asked) == ["달마루 전망대", "별빛온실"] and "구름다리" not in str(looked), (asked, looked))
check("사진은 이름으로, 지도는 찾을 이름으로", looked[0].get("places", looked[-1].get("places"))[0] == "별빛수목원", looked)
check("글자 많은 사진은 뒤로", all(f["path"].endswith("-1.jpg") for f in files if f["in"] == "cards"), files)
extra = {"media_files": [{"path": "a", "kind": "image", "name": "a"}] + files, "rich": dict(got, at=1)}
d = {"id": 7, "blocks": readable.talk_blocks(PLACES)}
mediaout._fill(d, extra, 7)
c = d["blocks"][1]
check("카드에 사진과 주소", c["items"][0]["photo"] == "/talk/7/media/1" and c["items"][0]["addr"] == "달빛로 1" and "no" not in c["items"][0], c["items"][0])
check("못 찾은 카드는 글만", "photo" not in c["items"][2] and "no" not in c["items"][2], c["items"][2])
check("지도와 번호", c["map"]["pins"] == [{"no": 1, "name": "별빛온실", "x": 0.5, "y": 0.25, "lat": 37.5, "lon": 127.0}] and c["map"]["dark"] == "/talk/7/media/4", c.get("map"))
check("지도 앱 주소", c["items"][0]["map"].startswith("https://map.kakao.com/link/map/") and "search" in c["items"][1]["map"], c["items"][1])
check("바탕 덩이는 그대로", "photo" not in readable.talk_blocks(PLACES)[1]["items"][0])
pub = mediaout.public_items(7, extra, lambda p: (p, "image", "image/jpeg"))
check("옛 앱에는 사진이 맨 아래에, 지도는 뺌", [m.get("in") for m in pub] == [None, "cards", "cards"] and pub[1]["url"] == "/talk/7/media/1", pub)
check("안쪽 자리는 내보내지 않음", mediaout.strip_private(extra) is None)
kept = mediaout.completed_files([], extra["media_files"])
check("일이 끝나도 자리 번호가 그대로", kept == extra["media_files"])
files, got = richtalk.enrich("[가](https://youtu.be/abcdefghijk)\n\n[나](https://youtu.be/zzzzzzzzzzz)", heard, room)
d = {"blocks": readable.talk_blocks("[가](https://youtu.be/abcdefghijk)\n\n[나](https://youtu.be/zzzzzzzzzzz)")}
richtalk.fill(d, {"rich": got}, 9)
check("영상 제목과 첫 장면", d["blocks"][0]["video"]["title"] == "진짜 제목" and d["blocks"][0]["video"]["thumb"] == "/talk/9/media/0", d)
check("없는 영상은 글로", "video" not in d["blocks"][1], d)
check("블록이 없으면 아무것도 안 함", richtalk.enrich("그냥 말이에요.", heard, room) == ([], None))
# ---- 내용으로 모양 고르기
say = "여기만의 까닭을 한 줄로 적은 말"
look = lambda n, words=say, ratio=1.4, kind="place", pics=99, **k: richtalk.look_of(dict({"kind": kind, "items": [dict({"name": "가", "say": words}, **({"photo": "u", "ratio": ratio} if i < pics else {})) for i in range(n)]}, **k))
check("하나나 몇 곳은 큰 사진", [look(n) for n in (1, 2, 3, 4)] == ["big"] * 4)
check("많으면 목록", look(5) == look(9) == "list")
check("글이 길면 목록", look(3, say * 4) == "list")
check("사진 말고 볼 것이 없으면 넘겨 보기", look(3, "") == look(6, "") == "flip")
check("포스터는 나란히", look(3, ratio=0.7, kind="thing") == "poster" and look(3, ratio=0.7) == "big")
check("사진이 거의 없으면 목록", look(3, pics=1) == look(2, pics=0) == "list")
check("바란 모양이 먼저", look(3, ask="list") == "list" and readable.talk_blocks("```곳 넘겨\n가 | 나다라마바사\n나 | 다라마바사아\n```")[0]["look"] == "flip")

PLAN = "```일정\n오전 10시 | 별빛온실 걷기 | 해 들 때가 예뻐요 | 별빛온실\n12시 | 점심 | 근처 국숫집\n오후 2시 | 달마루 전망대 | | 달마루 전망대\n```"
b = readable.talk_blocks(PLAN)[0]
check("일정", b["look"] == "plan" and b["items"][0]["when"] == "오전 10시" and b["items"][1]["name"] == "점심", b)
check("일정의 옛 화면", readable.md_plain(PLAN).startswith("· 오전 10시 별빛온실 걷기: 해 들 때가"), readable.md_plain(PLAN))
check("갈 곳만 찾음", richtalk.names(PLAN) == ["별빛온실 걷기", "별빛온실", "점심", "달마루 전망대", "달마루 전망대"], richtalk.names(PLAN))
asked.clear()
files, got = richtalk.enrich(PLAN, heard, room)
d = {"blocks": [dict(b)]}
richtalk.fill(d, {"rich": got}, 5)
c = d["blocks"][0]
check("일정에 사진과 지도", sorted(asked) == ["달마루 전망대", "별빛온실"] and "photo" in c["items"][0] and "photo" not in c["items"][1] and "photo" in c["items"][2] and c["map"], c)

VS = "```비교\n사진 | 달폰 | 별폰\n무게 | 170g | 190g\n배터리 | 20시간 | 26시간\n```"
b = readable.talk_blocks(VS)[0]
check("견주기", b["t"] == "table" and b["rows"][0] == ["", "달폰", "별폰"] and [x["name"] for x in b["versus"]] == ["달폰", "별폰"], b)
check("머리 줄에 이름을 적어도", readable.talk_blocks(VS.replace("사진 |", "항목 |"))[0]["rows"][0] == ["항목", "달폰", "별폰"])
files, got = richtalk.enrich(VS + "\n" + PLACES, heard, room)
d = {"blocks": readable.talk_blocks(VS + "\n" + PLACES)}
richtalk.fill(d, {"rich": got}, 5)
asked.clear()
richtalk.enrich("```비교\n | 예금 | 적금\n이자 | 3% | 4%\n```", heard, room)
check("눈에 안 보이는 것은 사진을 찾지 않음", not asked and readable.talk_blocks("```비교\n | 예금 | 적금\n이자 | 3% | 4%\n```")[0]["rows"][0] == ["", "예금", "적금"], asked)
richtalk.enrich(PLAN, lambda s, web=False: "" if web else s, room)
check("사용자가 적어 준 일정의 장소는 내보내지 않음", not asked, asked)
check("여러 블록이 있어도 제 사진", d["blocks"][0]["versus"][1]["photo"].endswith("/1") and next(x for x in d["blocks"] if x["t"] == "cards")["items"][0]["photo"].endswith("/2"), d)
n = readable.talk_blocks("```숫자\n1,432원 | 원/달러 | 어제보다 3원 내림\n21도 | 거실\n```")[0]
check("큰 숫자", n["stat"] == [{"value": "1,432원", "name": "원/달러", "say": "어제보다 3원 내림"}, {"value": "21도", "name": "거실", "say": ""}] and n["text"].startswith("**1,432원** 원/달러"), n)

# 같은 답에서 날씨를 찾아봤어도 사용자가 적은 제 일정의 장소는 지도와 사진 검색에 가지 않는다
sys.path.insert(0, os.path.join(ROOT, "tests"))
from route_eval import build  # noqa: E402
_, w = build()
said = "내일 3시 별빛 병원, 5시 달마루학원인데 날씨 보고 일정 짜 줘"
mine = "```일정\n3시 | 별빛병원 | 비 와요 | 별빛병원\n5시 | 달마루학원 | | 달마루학원\n7시 | 구름온실 | 실내라 좋아요 | 구름온실\n```"
w._saw_names(mine, "", said)
asked.clear()
richtalk.enrich(mine, lambda s, web=False: w._heard(said, s, web), room)
check("날씨를 찾아본 답에서도 제 일정의 장소는 안 나감", asked == ["구름온실"], asked)
check("보여 달라고 한 이름은 그대로 찾음", w._heard(said, "별빛병원") == "별빛병원")

c = richtalk._cards("별빛 온실 | 자세한 것은 [안내](https://example.com/a) 보기 | 별빛 온실\n달빛 마당 | https://example.com/b")
check("설명의 링크는 이름만 남김", c[0]["say"] == "자세한 것은 안내 보기" and c[0]["url"] == "https://example.com/a" and c[1]["say"] == "", c)

check("기호를 걷은 글에서 팁 표시는 말로", readable.md_plain("> [!팁] 먼저 맡겨요\n> 나중에 찾아요") == "팁: 먼저 맡겨요\n나중에 찾아요", readable.md_plain("> [!팁] 먼저 맡겨요\n> 나중에 찾아요"))

print("실패 %d" % bad)
sys.exit(bool(bad))
