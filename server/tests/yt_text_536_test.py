# -*- coding: utf-8 -*-
"""plopfix-536: 영상을 보는 AI 를 못 쓸 때 유튜브 설명 글과 자막을 yt-dlp 로 받아 붙인다.
가짜 yt-dlp 로 인터넷 없이 돈다. 실행: HUB_RAM_GATE=0 python3 tests/yt_text_536_test.py"""
import json, os, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubyt536-"))
os.environ["HUB_DATA"] = tmp + "/data"
os.environ["HUB_CONFIG"] = tmp + "/data/config.json"
os.environ.pop("HUB_LINK_OFFLINE", None)
os.makedirs(tmp + "/data")
LOG = tmp + "/calls.log"

# 가짜 yt-dlp: 받은 인자를 적고, -o 자리에 info.json 과 한국어 자막을 만든다. 번역 자막(zh-Hans)을 달라면 실패한다.
FAKE = tmp + "/yt-dlp"
with open(FAKE, "w", encoding="utf-8") as f:
    f.write(r'''#!/usr/bin/env python3
import json, os, sys
a = sys.argv[1:]
open(%r, "a").write(json.dumps(a) + "\n")
if "-J" in a:
    print(json.dumps({"title": "협업 세팅 영상", "channel": "허드 AI", "duration": 811, "upload_date": "20261208",
           "description": "오케스트레이션 5가지 방식", "chapters": [{"start_time": 0, "title": "시작"}, {"start_time": 675, "title": "단점"}],
           "subtitles": {}, "automatic_captions": {"ko-orig": [], "ko": [], "en": [], "zh-Hans": []}}, ensure_ascii=False))
    sys.exit(0)
langs = a[a.index("--sub-langs") + 1] if "--sub-langs" in a else ""
if langs != "ko-orig" or "--write-auto-subs" not in a or os.environ.get("FAKE_BLOCK"):
    sys.exit(1)   # 번역 자막을 달라거나 막힌 때
o = a[a.index("-o") + 1]
base = o.replace(".%%(ext)s", "")
open(base + ".ko-orig.vtt", "w").write("WEBVTT\nKind: captions\nLanguage: ko\n\n00:00:00.000 --> 00:00:02.000\n자 에이전트로\n\n"
    "00:00:02.000 --> 00:00:03.000\n자 에이전트로\n\n00:12:20.500 --> 00:12:22.000\n<c>토큰이</c> 빨리 닳아요 &amp; 주의\n")
''' % LOG)
os.chmod(FAKE, 0o755)
with open(tmp + "/data/config.json", "w", encoding="utf-8") as f:
    json.dump({"drop": {"dl": {"bin": FAKE}}}, f)

sys.path.insert(0, os.path.dirname(HERE))
import dropin, linkmemo, route  # noqa: E402

n = 0


def check(name, cond, extra=""):
    global n
    print(("  통과  " if cond else "  실패  ") + name, "" if cond else extra, flush=True)
    if not cond:
        raise SystemExit(1)
    n += 1


# 1) 자막 풀기
lines = dropin._vtt_lines("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<c>안녕</c>\n\n00:00:02.000 --> 00:00:03.000\n안녕\n\n01:02:03.000 --> 01:02:04.000\nA &amp; B\n")
check("자막: 겹친 줄은 한 번, 태그·기호 풀기, 시:분:초를 분:초로", lines == ["0:01 안녕", "62:03 A & B"], lines)

# 2) yt_text: 설명·장 목차·자막을 받고, 원래 언어만 고르고, 남겨 둔다
it = dropin.classify("https://youtu.be/DIOWx683NdU?si=abc")
txt = dropin.yt_text(it)
check("설명 글과 자막을 받음", txt and "협업 세팅 영상 · 허드 AI · 13:31 · 올린 날 20261208" in txt
      and "[설명 글]\n오케스트레이션 5가지 방식" in txt and "11:15 단점" in txt and "20:20 토큰이 빨리 닳아요 & 주의" not in txt
      and "12:20 토큰이 빨리 닳아요 & 주의" in txt and txt.count("자 에이전트로") == 1 and "[자막 · ko-orig · 자동 자막]" in txt, txt)
check("화면은 못 봤다고 밝힘", "화면과 소리는 보지 못했고" in txt)
calls = [json.loads(x) for x in open(LOG).read().splitlines()]
check("영상은 받지 않고, 원래 언어 자막 하나만, 추적값을 뺀 주소", len(calls) == 2 and all("--skip-download" in c for c in calls)
      and calls[1][calls[1].index("--sub-langs") + 1] == "ko-orig" and calls[1][-1] == "https://www.youtube.com/watch?v=DIOWx683NdU", calls)
check("자막 고르기: 사람이 단 한국어 > 영어 > 아무거나 > 자동 원래 언어, 번역은 안 고름",
      dropin._pick_sub({"subtitles": {"en": [], "ko-KR": []}}) == ("ko-KR", "subs")
      and dropin._pick_sub({"subtitles": {"ja": [], "live_chat": []}}) == ("ja", "subs")
      and dropin._pick_sub({"automatic_captions": {"en": [], "ko": [], "ja-orig": []}}) == ("ja-orig", "auto")
      and dropin._pick_sub({"automatic_captions": {"en": [], "ko": []}}) == (None, None))
check("받은 글은 30일 남김", os.path.exists(tmp + "/data/drops/yt-DIOWx683NdU-text.md"))
check("임시 폴더는 지움", not [x for x in os.listdir(tmp + "/data/drops/tmp") if x.startswith("yttext-")])
before = len(open(LOG).read().splitlines())
check("두 번째는 남긴 것을 씀(다시 받지 않음)", dropin.yt_text(it) == txt and len(open(LOG).read().splitlines()) == before)
check("이상한 영상 번호는 받지 않음", dropin.yt_text({"id": "../../etc"}) is None)
os.environ["FAKE_BLOCK"] = "1"
t2 = dropin.yt_text(dropin.classify("https://youtu.be/DDDDDDDDDDD"))
check("자막이 막혀도 설명 글은 받고, 남기지 않아 다음에 다시", t2 and "[설명 글]" in t2 and "받지 못했다" in t2
      and not os.path.exists(tmp + "/data/drops/yt-DDDDDDDDDDD-text.md"), t2)
os.environ.pop("FAKE_BLOCK")

# 3) 꺼 두면 받지 않음
os.environ["HUB_LINK_OFFLINE"] = "1"
check("인터넷 끔 설정이면 받지 않음", dropin.yt_text(dropin.classify("https://youtu.be/AAAAAAAAAAA")) is None)
os.environ.pop("HUB_LINK_OFFLINE")

# 4) 대화 답 안내: 영상을 못 받는 AI 에게 설명·자막을 붙여 준다
dropin.seen = lambda it, *a, **k: (None, None)
dropin.watch_ready = lambda s=None: False
lines = dropin._item_lines(dropin.look("https://youtu.be/DIOWx683NdU"), {"hear": False})
blob = "\n".join(lines) if isinstance(lines, list) else str(lines)
check("대화 안내에 설명·자막이 붙음", "[설명·자막 시작]" in blob and "12:20 토큰이" in blob and "설명 글과 자막으로 읽었어요" in blob, blob[:600])

# 5) 일 주문: 영상을 못 보면 설명·자막을 붙인다
class W:
    class store:
        @staticmethod
        def add_run(*a, **k):
            pass
dropin.watch = lambda worker, it, job_id=None: (None, None)
route.card = lambda eng, model: {"hear": False}
got = dropin._video_notes(W(), {"id": 1, "raw": "https://youtu.be/DIOWx683NdU 이 영상 정리해 줘", "body": ""}, None, None)
check("일 주문에 설명·자막이 붙음", "화면은 못 보고 설명 글·자막만 받은 것" in got and "12:20 토큰이" in got, got[:400])
dropin.YT_TEXT_FN = lambda it: None
got = dropin._video_notes(W(), {"id": 2, "raw": "https://youtu.be/BBBBBBBBBBB 정리", "body": ""}, None, None)
check("못 받으면 예전처럼 '직접 보지 못했다'", "직접 볼 수 있는 AI 가 없거나 보지 못했다" in got, got)
dropin.YT_TEXT_FN = None

# 6) 링크 메모: 제목만 남기지 않고 설명·자막을 남긴다
linkmemo._YT_META_FN = lambda v: {"url": "", "title": "제목만", "source": "채널만", "kind": "youtube"}
r = linkmemo.fetch_link("https://youtu.be/DIOWx683NdU?si=x")
check("링크 메모: 제목·채널·설명·자막", r["title"] == "협업 세팅 영상" and r["source"] == "허드 AI" and "[자막 · ko-orig" in r["excerpt"]
      and r["watched"] is False, r)
dropin.YT_TEXT_FN = lambda it: None
r = linkmemo.fetch_link("https://youtu.be/CCCCCCCCCCC")
check("못 받으면 예전처럼 제목·채널만", r["title"] == "제목만" and r["excerpt"].startswith("제목: 제목만"), r)

print("yt_text_536_test 통과 (%d)" % n)
