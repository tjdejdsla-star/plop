# -*- coding: utf-8 -*-
"""사람이 읽는 글로 (readable-1203, 2026-12-03 사용자 "파일 주소 등은 내가 물어보면 그때야 말하고, 그 외에는 자연어와 요약 등만",
"html 을 굳이 들어가서 봐야 되고, 문자 표시가 어긋나서 샵 이런 게 그대로 나오고, 정리해서 보여 주는 방식, 그 창을 간결하고 명확하게").

명세: ai-system/일흐름-정돈/명세.md 11·12절.

하는 일
  1. 글 다듬기: 말풍선·보고·할 일 메모·알림·줄에 남는 plop 말에서 마크다운 기호(#, **, 표 |, 백틱, >)를 걷고,
     파일 이름·폴더 위치는 '글·화면·그림' 같은 쉬운 말로 바꾼다. 사용자가 위치를 물은 말에 대한 답만 위치를 그대로 둔다.
     DB 의 글은 그대로 두고 화면으로 나가는 글만 다듬는다(다음 AI 는 원래 글을 읽는다).
  2. 결과 창: 보고에 more(더 알아둘 것, 3줄까지)·show(창 안에 바로 보일 것)·log(작업 기록, 과정 보기 안)를 싣는다.
     show = [{"kind": "page"|"image"|"video"|"pdf"|"doc"|"pair", "url", "thumb"?, "caption"?, "name"?, "before"?, "after"?}]
  3. 다듬은 글 보기: GET /done/<일>/doc → {"title", "blocks": [...]} (기호 없는 글 덩이), ?html=1 이면 다듬은 한 장짜리 페이지.
     GET /done/<일>/show/<n>(/thumb|/doc), GET /done/<일>/doc/img/<k> (글 안에 든 그림).
  4. 대화 기록(state.talk): 일로 간 plop 줄에 kind("route" 새 줄 | "join" 이은 말 | "mine" 할 일로 적음)와
     line {"id","project","title","phase","now","result"} 딱지. 옛 text·extra.trace 는 그대로.
  5. 줄(GET /threads/:id items): 중계 말("일로 맡겼어요 · …", "끝났어요 · …")에 relay: true. 새 앱은 그리지 않는다(옛 앱은 그대로).

끄기: config readable {"off": true}. 부분만: {"talk": false}(말풍선 다듬기), {"show": false}(결과 창 자료), {"line": false}(대화 기록 딱지).
남의 파일은 고치지 않고 install 에서 감싼다(store·dispatch·server 의 함수). outgate.gate 끝에서 extra()·tidy_report() 를 부른다.
"""
from __future__ import annotations
from contextlib import suppress

import once
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json
import os
import re
import unicodedata
import html as H, shutil, sys, tempfile, time
import config, store as store_mod

V = 1
MORE_MAX = 3
MORE_LEN = 90
SHOW_MAX = 8
SHOW_FILES = 6
DOC_BLOCKS = 400
DOC_BYTES = 400 * 1024
DOC_PAGE_EXT = (".md", ".markdown", ".txt")   # plop-486: /done/<일>/show/<n> 이 다듬은 한 장으로 내주는 글(csv·json 은 날 그대로)


def _conf():   # 설정 칸 읽기는 config.part 하나로
    return config.part("readable")


def on(part=None):
    return config.switch(_conf(), part)


_ONCE = once.Once()   # fast5-1223: 같은 글은 한 번만 다듬는다(화면 상태를 보낼 때마다 수백 개를 다시 다듬던 것)


def _kept(what, make, s, keep_paths):
    return _ONCE((what, bool(keep_paths), s), make, len(s), config.get())


# ------------------------------------------------------------------ 위치를 묻는 말
_ASK_LOC = re.compile(
    r"(파일|결과|저장|문서|그림|사진|시안|영상|자료|글|폴더|만든\s*것|앱)\S{0,6}\s*\S{0,6}\s*(어디|위치|경로|주소|폴더\s*(가|는|이|좀|알려))"
    r"|(어디|어느\s*폴더)\S{0,3}\s*(에|다)?\s*(있|저장|뒀|두었|넣었|만들|보관|놓)"
    r"|(위치|경로|파일\s*(이름|명)|파일\s*주소|폴더)\s*(좀\s*)?(알려|말해|보여|뭐|어디|는\?|\?)"
    r"|\b(path|where\s+is|file\s*name)\b", re.I)


_LOC = once.Once(800)


def talk_blocks(raw, keep_paths=False):
    """말풍선에 그릴 글 덩이(앞 80개). 기억해 둔 것의 사본이라 받은 쪽이 고쳐도 된다."""
    return [dict(b) for b in _kept("blocks", lambda: _links(doc_blocks(raw, keep_paths=keep_paths)[:80]), raw, keep_paths)]


# richtalk-1225: 답의 ```곳·```카드·```차트 블록과 영상·링크. 조각이 고장 나도 글은 그대로 보이게 쓸 때 불러온다
def _links(blocks):
    with oops.quiet():
        import richtalk
        return richtalk.links(blocks)
    return blocks


def _flatten(s):
    with oops.quiet():
        import richtalk
        return richtalk.flatten(s)
    return s


def _rich_block(lang, lines):
    with oops.quiet():
        import richtalk
        return richtalk.block(lang, lines)


def asks_location(text):
    """사용자의 말이 파일·결과의 자리(위치·이름)를 묻는지."""
    t = " ".join(str(text or "").split())
    return bool(t) and _LOC(t, lambda: bool(_ASK_LOC.search(t)), len(t))


# ------------------------------------------------------------------ 파일 이름·위치 → 쉬운 말
_EXT_WORD = {}
for _w, _exts in (("글", "md markdown txt rtf"), ("화면", "html htm"), ("그림", "png jpg jpeg webp gif heic svg tif tiff bmp"),
                  ("영상", "mp4 mov m4v webm"), ("소리", "mp3 m4a wav aiff caf"), ("문서", "pdf doc docx hwp hwpx pages key keynote ppt pptx"),
                  ("표", "csv tsv xls xlsx numbers"), ("코드", "py swift js mjs cjs ts tsx jsx sh command zsh rb go rs java kt c h cpp m mm metal css scss"),
                  ("설정", "json plist yaml yml toml ini conf env xcconfig entitlements"), ("기록", "log"), ("자료", "db sqlite sqlite3"),
                  ("묶음", "zip tgz gz tar dmg ipa app xcarchive")):
    for _e in _exts.split():
        _EXT_WORD[_e] = _w
_EXTS = "|".join(sorted(_EXT_WORD, key=len, reverse=True))
_WORDS = "|".join(sorted(set(_EXT_WORD.values()) | {"폴더"}, key=len, reverse=True))
_KEEP_NAMES = {"node.js", "next.js", "vue.js", "three.js", "p5.js", "d3.js", "chart.js", "nuxt.js", "express.js", "socket.io"}

_URL = re.compile(r"https?://[^\s<>()\[\]」'\"`]+")
_FILEURL = re.compile(r"file://[^\s<>()\[\]」'\"`]+")
_ABS = re.compile(r"(?:~|/Users|/Volumes|/home|/tmp|/private|/var|/opt|/mnt|/Library|/Applications|/System|/etc)(?:/[^\s,;)\]」'\"`<>|]*)+")
_REL = re.compile(r"(?<![\w/.\-~])(?:\.{1,2}/)?[\w.\-가-힣~]+(?:/[\w.\-가-힣~]+)+/?(?::\d+(?::\d+)?)?")
_NAME = re.compile(r"(?<![\w/.\-])[\w\-가-힣.*]*[\w가-힣*]\.(?:%s)\b(?::\d+(?::\d+)?)?" % _EXTS, re.I)


def _word_for(p):
    return _word_core(p) + "\x03"


def _word_core(p):
    p = re.sub(r":\d+(?::\d+)?$", "", str(p).rstrip("/.,"))
    base = p.rsplit("/", 1)[-1]
    if "." in base:
        return _EXT_WORD.get(base.rsplit(".", 1)[-1].lower(), "파일")
    return "폴더"


def _jong(ch):
    o = ord(ch) - 0xAC00
    return (o % 28) if 0 <= o <= 11171 else -1


def _josa(t):
    """바꾼 낱말 뒤 조사를 받침에 맞춘다(글을/화면을/표를, 글로/화면으로)."""
    def fix(m):
        w, j = m.group(1), m.group(2)
        jg = _jong(w[-1])
        has, rieul = jg > 0, jg == 8
        pairs = {"을": ("을", "를"), "를": ("을", "를"), "이": ("이", "가"), "가": ("이", "가"), "은": ("은", "는"), "는": ("은", "는"),
                 "과": ("과", "와"), "와": ("과", "와"), "이에요": ("이에요", "예요"), "예요": ("이에요", "예요")}
        if j in ("으로", "로"):
            j = "로" if (not has or rieul) else "으로"
        elif j in pairs:
            j = pairs[j][0] if has else pairs[j][1]
        return w + j
    t = re.sub(r"(%s)\x03 ?(으로|로|을|를|이에요|예요|이|가|은|는|과|와)(?![가-힣])" % _WORDS, fix, t)
    t = re.sub(r"(%s)\x03 (에서는|에서도|에서|에는|에도|에게|에|의|도|만)(?![가-힣])" % _WORDS, r"\1\2", t)
    return t.replace("\x03", "")


def hide_paths(t):
    """파일 이름·폴더 위치를 쉬운 말로. 인터넷 주소(https)는 그대로 둔다."""
    t = str(t or "")
    if not t:
        return t
    keep = []

    def hold(m):
        keep.append(m.group(0))
        return "\x02%d\x02" % (len(keep) - 1)
    t = _URL.sub(hold, t)
    t = _FILEURL.sub(lambda m: _word_for(m.group(0)), t)
    t = _ABS.sub(lambda m: _word_for(m.group(0)), t)

    def rel(m):
        s = m.group(0)
        if not re.search(r"\.(?:%s)\b|/$|^_AI|^drafts|^projects|^Work/" % _EXTS, s, re.I) or s.lower() in _KEEP_NAMES:
            return s   # '12/3', '1/2', 'and/or' 같은 것은 둔다
        return _word_for(s)
    t = _REL.sub(rel, t)
    t = _NAME.sub(lambda m: m.group(0) if m.group(0).lower() in _KEEP_NAMES else _word_for(m.group(0)), t)
    # '점검표(글)' 처럼 괄호 안에 바꾼 말만 남으면 괄호째, '글 파일' → '글', 같은 말이 잇달면 하나로
    W = r"(?:%s)\x03" % _WORDS
    t = re.sub(r"\s*[(（]\s*%s(?:\s*[,·]\s*%s)*\s*[)）]" % (W, W), "", t)
    t = re.sub(r"(%s) 파일(?![가-힣])" % W, r"\1", t)
    t = re.sub(r"((%s)\x03)\s*\2(?=(?:에서는|에서도|에서|에는|에도|에|을|를|이|가|은|는|으로|로|의|도|만)?(?![가-힣]))" % _WORDS, r"\1", t)
    t = re.sub(r"((?:%s)\x03)(?:\s*[,·와과]\s*\1)+" % _WORDS, r"\1", t)
    t = _josa(t)
    t = re.sub(r"\x02(\d+)\x02", lambda m: keep[int(m.group(1))], t)
    return t


# ------------------------------------------------------------------ 마크다운 기호 걷기
_IMG = re.compile(r"!\[[^\]]*\]\([^)]*\)")
_LINK = re.compile(r"\[([^\]\n]+)\]\(\s*<?([^)>\s]*)>?(?:\s+\"[^\"]*\")?\s*\)")
_BOLD = re.compile(r"(\*\*|__)(?=\S)(.+?)(?<=\S)\1")
_ITAL = re.compile(r"(?<![\w*])\*(?=[^\s*])([^*\n]+?)(?<=[^\s*])\*(?![\w*])")
_STRIKE = re.compile(r"~~(?=\S)(.+?)(?<=\S)~~")
_TICK = re.compile(r"`([^`\n]+)`")
_TABLE_SEP = re.compile(r"^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$")
_HR = re.compile(r"^\s*([-*_])(\s*\1){2,}\s*$")
_HEAD = re.compile(r"^\s{0,3}#{1,6}\s+(.*?)\s*#*\s*$")
_HEAD_BARE = re.compile(r"^\s{0,3}#{1,6}\s*$")
_BULLET = re.compile(r"^(\s*)[-*+•]\s+(?:\[[ xX]\]\s+)?(.*)$")
_QUOTE = re.compile(r"^\s*(?:>\s?)+")
_TAG = re.compile(r"</?(?:br|b|strong|i|em|u|code|span|div|p|sup|sub|small|mark)\b[^>]*>", re.I)


_RICH_MD = re.compile(
    r"\*\*[^*\n]+?\*\*|`[^`\n]+?`|\[[^\]\n]+\]\(https?://|^\s*(?:```|~~~)|^\s{0,3}#{1,6}\s+\S|^\s*\|.+\|\s*$|^\s*>\s*"
    r"|https?://(?:www\.|m\.)?(?:youtu\.be/|youtube\.com/)\S"
    r"|^\s*(?:[-*+•]|\d{1,3}[.)])\s+\S",   # 플롭-512: 목록만 있는 답도(웹 TK_RICH 와 같게) 앱에 글 덩이로 보내 새 양식으로 그린다
    re.M,
)
_CALLOUT = re.compile(
    r"^\[!\s*(핵심|주의|경고|팁|참고|요약|tip|note|warning|important|caution|info)\s*\]\s*(.*)$",
    re.I,
)
_CALLOUT_MAP = {
    "핵심": ("key", "핵심"), "요약": ("key", "핵심"), "important": ("key", "핵심"),
    "주의": ("warn", "주의"), "경고": ("warn", "주의"), "warning": ("warn", "주의"), "caution": ("warn", "주의"),
    "팁": ("tip", "팁"), "tip": ("tip", "팁"),
    "참고": ("note", "참고"), "note": ("note", "참고"), "info": ("note", "참고"),
}
_FLOW_LANGS = {"flow", "diagram", "steps", "구조도", "흐름도"}
_LANG_LABEL = {
    "text": "Plaintext", "txt": "Plaintext", "plaintext": "Plaintext", "plain": "Plaintext", "prompt": "Prompt",
    "bash": "Bash", "sh": "Shell", "zsh": "Zsh", "shell": "Shell",
    "py": "Python", "python": "Python", "js": "JavaScript", "javascript": "JavaScript",
    "ts": "TypeScript", "typescript": "TypeScript", "swift": "Swift", "json": "JSON",
    "html": "HTML", "css": "CSS", "sql": "SQL", "md": "Markdown", "markdown": "Markdown",
    "yaml": "YAML", "yml": "YAML", "xml": "XML",
}


def _looks_like_path(s):
    s = str(s or "").strip()
    if not s or _URL.fullmatch(s):
        return False
    if _FILEURL.search(s) or _ABS.search(s):
        return True
    if _REL.search(s) and re.search(r"\.(?:%s)\b|/$|^_AI|^drafts|^projects|^Work/" % _EXTS, s, re.I):
        return True
    m = _NAME.fullmatch(s)
    if m and s.lower() not in _KEEP_NAMES:
        return True
    return False


def has_rich_md(s):
    """표·제목·코드·흐름도·강조·인용 같은 구조적 마크다운이 있는지."""
    return isinstance(s, str) and bool(s) and bool(_RICH_MD.search(s))


def inline(t, keep_paths=False, rich=False):
    """한 줄 안의 꾸밈 처리. rich=False 면 기호를 모두 걷고, rich=True 면 **굵게**·`코드`·[링크](https)는 살린다."""
    t = str(t or "")
    t = _IMG.sub("", t)
    t = re.sub(r"<(https?://[^>\s]+)>", r"\1", t)
    t = re.sub(r"<br\s*/?>", " ", t, flags=re.I)
    t = _TAG.sub("", t)
    if not rich:
        def link(m):
            label, url = m.group(1).strip(), m.group(2).strip()
            if url.lower().startswith(("http://", "https://")) and (label == url or not label):
                return url
            return label
        t = _LINK.sub(link, t)
        t = _BOLD.sub(r"\2", t)
        t = _STRIKE.sub(r"\1", t)
        t = _ITAL.sub(r"\1", t)
        t = _TICK.sub(r"\1", t)
        t = t.replace("**", "").replace("``", "")
        t = re.sub(r"(?<!\S)#{1,6}(?=\S)(?![0-9])", "", t) if t.lstrip().startswith("#") else t
        if not keep_paths:
            t = hide_paths(t)
        return t

    # rich=True: 링크·인라인 코드(파일 경로가 아닌 것)·굵게를 안전하게 유지한다.
    held = []

    def hold_val(v):
        held.append(v)
        return "\x04%d\x04" % (len(held) - 1)

    def link_rich(m):
        label, url = m.group(1).strip(), m.group(2).strip()
        if url.lower().startswith(("http://", "https://")):
            lbl = label if keep_paths else hide_paths(label)
            if not lbl or lbl == url:
                return hold_val(url)
            return hold_val("[%s](%s)" % (lbl, url))
        return label if keep_paths else hide_paths(label)

    t = _LINK.sub(link_rich, t)

    def tick_rich(m):
        inner = m.group(1)
        if not keep_paths and _looks_like_path(inner):
            return hide_paths(inner)
        return hold_val("`%s`" % inner)

    t = _TICK.sub(tick_rich, t)
    t = _BOLD.sub(r"**\2**", t)
    t = _STRIKE.sub(r"\1", t)
    t = _ITAL.sub(r"\1", t)
    t = t.replace("``", "")
    t = re.sub(r"(?<!\S)#{1,6}(?=\S)(?![0-9])", "", t) if t.lstrip().startswith("#") else t
    if not keep_paths:
        t = hide_paths(t)
    t = re.sub(r"\x04(\d+)\x04", lambda m: held[int(m.group(1))], t)
    return t


def md_rich(s, keep_paths=False):
    """구조(제목·표·코드·흐름도·강조·목록·인용)를 살린 채 파일 경로와 위험 태그만 정돈한 마크다운."""
    if not isinstance(s, str) or not s:
        return s
    return _kept("rich", lambda: _md_rich(s, keep_paths), s, keep_paths)


def _md_rich(s, keep_paths):
    s = _flatten(s)
    out, code = [], False
    for ln in s.replace("\r\n", "\n").split("\n"):
        if re.match(r"^\s*(```|~~~)", ln):
            code = not code
            out.append(ln.rstrip())
            continue
        if code:
            out.append(ln.rstrip())
            continue
        if "|" in ln and _TABLE_SEP.match(ln):
            out.append(ln.rstrip())
            continue
        st = ln.strip()
        if st.startswith("|") and st.count("|") >= 2:
            cells = [inline(c.strip(), keep_paths, rich=True) for c in st.strip("|").split("|")]
            out.append("| " + " | ".join(cells) + " |")
            continue
        m = _HEAD.match(ln)
        if m:
            hashes = "#" * min(3, max(1, len(st) - len(st.lstrip("#"))))
            out.append("%s %s" % (hashes, inline(m.group(1), keep_paths, rich=False).strip()))
            continue
        if _QUOTE.match(ln):
            body = _QUOTE.sub("", ln)
            mc = _CALLOUT.match(body.strip())
            if mc:
                out.append("> [!%s] %s" % (mc.group(1), inline(mc.group(2), keep_paths, rich=True)))
            else:
                out.append("> " + inline(body, keep_paths, rich=True))
            continue
        mb = _BULLET.match(ln)
        if mb:
            out.append("%s- %s" % (mb.group(1), inline(mb.group(2), keep_paths, rich=True)))
            continue
        mo = re.match(r"^(\s*)(\d{1,3}[.)])\s+(.*)$", ln)
        if mo:
            out.append("%s%s %s" % (mo.group(1), mo.group(2), inline(mo.group(3), keep_paths, rich=True)))
            continue
        out.append(inline(ln, keep_paths, rich=True).rstrip())
    t = "\n".join(out)
    t = re.sub(r"\n{3,}", "\n\n", t)
    return t.strip()


def _split_step(raw, keep_paths=False):
    s = re.sub(r"^(?:->|→|=>|▶)\s*", "", str(raw or "").strip())
    s = re.sub(r"^(?:\d{1,2}[.)]\s+|[①②③④⑤⑥⑦⑧⑨⑩]\s*)", "", s).strip()
    if not s:
        return None
    title, sub = s, ""
    if "|" in s:
        a, b = s.split("|", 1)
        title, sub = a.strip(), b.strip()
    else:
        m = re.match(r"^([^:：]{1,28}?)\s*[:：]\s+(.+)$", s)
        if m and not re.match(r"^https?$", m.group(1), re.I) and not re.match(r"^\d{1,2}$", m.group(1)):
            title, sub = m.group(1).strip(), m.group(2).strip()
    title = inline(title, keep_paths, rich=False).strip()
    sub = inline(sub, keep_paths, rich=True).strip() if sub else ""
    if not title:
        return None
    d = {"title": title}
    if sub:
        d["sub"] = sub
    return d


def _parse_flow(lines, keep_paths=False):
    """```flow / ```diagram 블록을 단계·분기 구조도로 파싱한다."""
    steps = []
    for raw in lines:
        if not raw.strip():
            continue
        # 들여쓴 '- ' 항목은 직전 단계의 분기로 붙인다.
        bm = re.match(r"^(?:[ \t]{2,})?[-*+]\s+(.+)$", raw)
        if bm and steps and (raw.startswith((" ", "\t")) or "->" not in raw and "→" not in raw):
            br = _split_step(bm.group(1), keep_paths)
            if br:
                steps[-1].setdefault("branch", []).append(br)
            continue
        parts = re.split(r"\s*(?:->|→|=>|▶)\s*", raw.strip())
        for p in parts:
            st = _split_step(p, keep_paths)
            if st:
                steps.append(st)
    if len(steps) < 2 and not any(s.get("branch") for s in steps):
        return None
    summary = " → ".join(s["title"] for s in steps[:12])
    return {"t": "flow", "steps": steps[:12], "text": summary}


# split-1210 화면 글의 일 번호("#493", "일 #493", "500번 일")를 그 일 제목으로. 사용자 12-07 "500번 일이라는 게 뭔지 모르겠고".
# 저장된 글은 그대로 두고(다른 코드가 #N 을 읽는다) 화면으로 나가는 글만 바꾼다. 있는 일 번호만, 색 값(#333 색)은 건드리지 않는다.
_STORE = None
_ID_RE = re.compile(r"(?<![\w&/=])(?:(일|작업|요청)\s*)?#\s?(\d{2,5})(?![A-Za-z0-9_]|\.\d)(?:\s*번)?(?:\s*(?:일|작업))?(?!\s*(?:색|컬러|번째))"
                    r"|(?<![\w#])(\d{2,5})\s*번\s*(?:일|작업|요청)")
_ID_JOSA = re.compile(r"」\s+(에서|에게|으로|에|의|을|를|은|는|이|가|로|와|과|도)(?=[\s.,!?)]|$)")


def hide_ids(t):
    if not isinstance(t, str) or _STORE is None or not _ID_RE.search(t) or not on("talk"):
        return t
    memo = {}

    def title(n):
        if n not in memo:
            try:
                r = _STORE.q("SELECT title FROM jobs WHERE id=?", (int(n),))
                memo[n] = " ".join(str(r[0]["title"] or "").split()) if r else ""
            except Exception:
                memo[n] = ""
        return memo[n]

    def rep(m):
        tt = title(m.group(2) or m.group(3))
        if not tt:
            return m.group(0)
        keep = m.group(1) and re.search(r"(앞|뒤|같은|이전|다음|끝난|그|이|새)\s*$", m.string[:m.start()])   # "앞 일 #493" 의 "일" 은 남긴다
        return (m.group(1) + " " if keep else "") + "「%s」" % (tt if len(tt) <= 24 else tt[:23].rstrip() + "…")
    return _ID_JOSA.sub(r"」\1", _ID_RE.sub(rep, t))


def md_plain(s, keep_paths=False):
    """말풍선·보고 줄에 갈 글: 기호 없는 글. 목록은 '· ' 짧은 줄, 표는 '칸 · 칸' 줄, 코드 울타리는 빼고 안의 줄만."""
    if not isinstance(s, str) or not s:
        return s
    s = hide_ids(s)   # split-1210
    return _kept("plain", lambda: _md_plain(s, keep_paths), s, keep_paths)


def _md_plain(s, keep_paths):
    s = _flatten(s)
    if not re.search(r"[#*_`|>\[\]~<]|^\s*[-+•]\s|/|\.\w{1,5}\b", s, re.M):
        return s
    out, code = [], False
    for ln in s.split("\n"):
        if re.match(r"^\s*(```|~~~)", ln):
            code = not code
            continue
        if code:
            out.append(ln.rstrip())
            continue
        if "|" in ln and _TABLE_SEP.match(ln):
            continue
        if _HR.match(ln) or _HEAD_BARE.match(ln):
            continue
        m = _HEAD.match(ln)
        if m:
            ln = m.group(1)
        ln = _QUOTE.sub("", ln)
        st = ln.strip()
        mc = _CALLOUT.match(st)
        if mc:   # "[!팁] 먼저 맡겨요" → "팁: 먼저 맡겨요"
            st = ln = ": ".join(x for x in (_CALLOUT_MAP[mc.group(1).lower()][1], mc.group(2)) if x)
        if st.startswith("|") and st.count("|") >= 2:
            cells = [c.strip() for c in st.strip("|").split("|")]
            ln = " · ".join(c for c in cells if c)
        m = _BULLET.match(ln)
        if m:
            ln = ("  " if len(m.group(1).expandtabs(4)) >= 2 else "") + "· " + m.group(2)
        out.append(inline(ln, keep_paths).rstrip())
    t = "\n".join(out)
    t = re.sub(r"[ \t]+\n", "\n", t)
    t = re.sub(r"\n{3,}", "\n\n", t)
    t = re.sub(r"[ ]{2,}(?=\S)", lambda m: m.group(0) if m.start() == 0 or t[m.start() - 1] == "\n" else " ", t)
    return t.strip()


def one_line(s, keep_paths=False):
    """한 줄 자리(줄 밑글·알림·보고 머리): 기호를 걷고 줄바꿈을 띄어쓰기로."""
    t = md_plain(s, keep_paths)
    if not isinstance(t, str):
        return t
    return " ".join(t.replace("· ", "").split()) if "\n" in t else t


# ------------------------------------------------------------------ 다듬은 글 덩이 (결과물이 글인 일)
def doc_blocks(md, keep_paths=False, img=None):
    """마크다운 → [{"t": "h", "level", "text"} | {"t": "p", "text"} | {"t": "li", "text", "n"?, "depth"} | {"t": "quote", "text"}
    | {"t": "callout", "kind", "label", "text"} | {"t": "flow", "steps", "text"}
    | {"t": "code", "text", "lang"?} | {"t": "table", "rows": [[칸]], "head": bool} | {"t": "img", "url", "alt"}].
    img: fn(글 안의 그림 자리) → 주소 또는 None. 없으면 그림은 뺀다."""
    lines = str(md or "").replace("\r\n", "\n").split("\n")
    blocks, para, i = [], [], 0
    last_li = -2   # plop-486: 바로 앞 줄이 목록 항목이면 그 줄 번호(두 칸 이상 들여 쓴 다음 줄은 그 항목에 잇는다, 웹 mdInto·앱 RRMarkdown 과 같게)

    def flush():
        if para:
            # plop-486: 문단 안 줄바꿈은 살린다(웹 mdInto 와 같게: 줄마다 '\n', .md-p 는 pre-wrap). 띄어쓰기로 이으면 줄로 쓴 글이 한 덩어리가 됐다
            blocks.append({"t": "p", "text": inline("\n".join(x.strip() for x in para), keep_paths, rich=True).strip()})
            para.clear()
    while i < len(lines) and len(blocks) < DOC_BLOCKS:
        ln = lines[i]
        st = ln.strip()
        fm = re.match(r"^\s*(?:```|~~~)\s*([A-Za-z0-9_+#.\-가-힣]*)", ln)
        if fm:
            flush()
            lang = (fm.group(1) or "").strip()
            j, buf = i + 1, []
            while j < len(lines) and not re.match(r"^\s*(```|~~~)", lines[j]):
                buf.append(lines[j].rstrip())
                j += 1
            if buf:
                made = _rich_block(st.lstrip("`~").strip(), buf)
                if made:
                    blocks.append(made)
                elif lang.lower() in _FLOW_LANGS:
                    fl = _parse_flow(buf, keep_paths)
                    if fl:
                        blocks.append(fl)
                    else:
                        blocks.append({"t": "code", "text": "\n".join(buf)})
                else:
                    cb = {"t": "code", "text": "\n".join(buf)}
                    if lang:
                        cb["lang"] = lang
                    blocks.append(cb)
            i = j + 1
            continue
        if not st:
            flush()
            i += 1
            continue
        if _HR.match(ln) or _HEAD_BARE.match(ln):
            flush()
            i += 1
            continue
        m = _HEAD.match(ln)
        if m:
            flush()
            lv = len(ln.strip()) - len(ln.strip().lstrip("#"))
            blocks.append({"t": "h", "level": min(3, max(1, lv)), "text": inline(m.group(1), keep_paths, rich=False).strip()})
            i += 1
            continue
        if st.startswith("|") and st.count("|") >= 2:
            flush()
            rows, head = [], False
            while i < len(lines) and lines[i].strip().startswith("|"):
                s2 = lines[i].strip()
                if _TABLE_SEP.match(s2):
                    head = len(rows) == 1
                else:
                    rows.append([inline(c.strip(), keep_paths, rich=True).strip() for c in s2.strip("|").split("|")])
                i += 1
            if rows:
                blocks.append({"t": "table", "rows": rows[:60], "head": head})
            continue
        mi = _IMG.match(st)
        if mi and st == mi.group(0):
            flush()
            src = re.search(r"\]\(\s*<?([^)>]+?)>?(?:\s+\"[^\"]*\")?\s*\)", st)
            alt = re.match(r"!\[([^\]]*)\]", st).group(1)
            url = img(src.group(1).strip()) if (img and src) else None
            if url:
                blocks.append({"t": "img", "url": url, "alt": inline(alt, keep_paths)})
            i += 1
            continue
        if _QUOTE.match(ln):
            flush()
            buf = []
            while i < len(lines) and _QUOTE.match(lines[i]) and lines[i].strip():
                buf.append(_QUOTE.sub("", lines[i]).strip())
                i += 1
            mc = _CALLOUT.match(buf[0]) if buf else None
            if mc:
                ck, cl = _CALLOUT_MAP.get(mc.group(1).lower(), ("note", "참고"))
                rest = ([mc.group(2).strip()] if mc.group(2).strip() else []) + buf[1:]
                body = inline(" ".join(x for x in rest if x), keep_paths, rich=True).strip()
                if body:
                    blocks.append({"t": "callout", "kind": ck, "label": cl, "text": body})
            else:
                blocks.append({"t": "quote", "text": inline(" ".join(buf), keep_paths, rich=True).strip()})
            continue
        mb = _BULLET.match(ln)
        mo = re.match(r"^(\s*)(\d{1,3})[.)]\s+(.*)$", ln)
        if mb or mo:
            flush()
            ind = (mb or mo).group(1).expandtabs(4)
            d = {"t": "li", "text": inline((mb.group(2) if mb else mo.group(3)), keep_paths, rich=True).strip(), "depth": min(2, len(ind) // 2)}
            if mo:
                d["n"] = int(mo.group(2))
            blocks.append(d)
            last_li = i
            i += 1
            continue
        if last_li == i - 1 and not para and blocks and blocks[-1]["t"] == "li" and re.match(r"^\s{2,}\S", ln):
            blocks[-1]["text"] = (blocks[-1]["text"] + " " + inline(st, keep_paths, rich=True).strip()).strip()
            last_li = i
            i += 1
            continue
        para.append(ln)
        i += 1
    flush()
    return [b for b in blocks if b.get("text") or b["t"] in ("table", "img", "flow")]


DOC_CSS = (
    ":root{color-scheme:light dark;--ink:#141518;--ink2:#34373e;--sub:#6c707a;--code-in:#4a4e57;--line:#e4e5e8;--row:#f0f1f3;--bg:#ffffff;--code-bg:#f5f5f7}"
    "@media (prefers-color-scheme:dark){:root{--ink:#f3f4f6;--ink2:#d8dade;--sub:#8b8f98;--code-in:#b4b8c2;--line:#282a30;--row:#1b1d22;--bg:#0c0d0f;--code-bg:#161719}}"
    "*{box-sizing:border-box}html,body{margin:0;background:var(--bg);color:var(--ink)}"
    "body{font:400 16.5px/1.72 -apple-system,'Apple SD Gothic Neo','Pretendard',sans-serif;letter-spacing:-0.015em;"
    "padding:30px 22px 68px;max-width:720px;margin:0 auto;word-break:keep-all;overflow-wrap:anywhere}"
    "h1{font-size:25px;font-weight:700;line-height:1.32;letter-spacing:-0.03em;margin:0 0 18px;text-wrap:balance}"
    "h2{font-size:20px;font-weight:700;line-height:1.38;letter-spacing:-0.025em;margin:34px 0 10px;text-wrap:balance}"
    "h3{font-size:17px;font-weight:650;line-height:1.42;letter-spacing:-0.02em;margin:26px 0 8px;text-wrap:balance}"
    "p{margin:0 0 15px;color:var(--ink2);text-wrap:pretty}strong{color:var(--ink);font-weight:650}"
    "a{color:var(--ink);text-decoration:underline;text-underline-offset:3px;text-decoration-color:var(--sub)}"
    "code.ic{font:450 0.89em/1.4 ui-monospace,SFMono-Regular,Menlo,monospace;color:var(--code-in);letter-spacing:-0.01em}"
    "ul,ol{margin:0 0 16px;padding-left:22px;color:var(--ink2)}li{margin:7px 0;padding-left:2px}"
    "ul>li::marker{color:var(--sub)}li.d1{margin-left:18px;list-style-type:circle}li.d2{margin-left:36px;list-style-type:square}"
    "blockquote{margin:16px 0;padding:2px 0 2px 15px;border-left:1.5px solid var(--line);color:var(--sub)}"
    ".callout{margin:20px 0;padding:2px 0 2px 16px;border-left:2px solid var(--ink)}"
    ".callout.co-warn{border-left-color:var(--sub)}.callout.co-tip{border-left-width:1.5px}.callout.co-note{border-left-color:var(--line);border-left-width:1.5px}"
    ".co-tag{display:block;font-size:11.5px;font-weight:700;letter-spacing:0.06em;color:var(--ink);margin-bottom:5px;line-height:1.2}"
    ".callout.co-warn .co-tag,.callout.co-note .co-tag{color:var(--sub)}"
    ".co-body{color:var(--ink2);font-size:15.5px;line-height:1.68}"
    ".tbl-wrap{overflow-x:auto;-webkit-overflow-scrolling:touch;margin:22px 0}"
    "table{border-collapse:collapse;width:100%;min-width:100%;font-size:15px;line-height:1.55;font-variant-numeric:tabular-nums}"
    "th,td{padding:15px 22px 15px 0;text-align:left;vertical-align:top;overflow-wrap:normal}"   # plop-486: 몸의 anywhere 가 칸을 한 글자 폭까지 줄여 폰에서 첫 칸이 세로로 쪼개지던 것
    "td{min-width:4.5em}td:first-child{min-width:6em}"
    "th{padding-top:2px;padding-bottom:13px;font-weight:500;font-size:13.5px;color:var(--sub);white-space:nowrap;border-bottom:1px solid var(--line)}"
    "td{color:var(--ink2);border-bottom:1px solid var(--row)}tr:last-child td{border-bottom:0}"
    "td:first-child{color:var(--ink);font-weight:600;padding-right:26px}"
    "table.k td:first-child,table.k th:first-child{white-space:nowrap}"
    ".code-card{margin:20px 0;border-radius:14px;background:var(--code-bg);overflow:hidden}"
    ".code-hd{display:flex;align-items:center;justify-content:space-between;padding:13px 12px 4px 18px}"
    ".code-lang{font-size:12.5px;font-weight:500;color:var(--sub);letter-spacing:0}"
    ".copy-btn{display:inline-flex;align-items:center;gap:5px;border:0;background:transparent;color:var(--sub);font:500 12px/1 -apple-system,sans-serif;padding:5px 8px;border-radius:7px;cursor:pointer}"
    ".copy-btn:hover,.copy-btn.ok{color:var(--ink)}"
    ".code-card pre{margin:0;padding:8px 18px 16px;overflow-x:auto;font:13.5px/1.62 ui-monospace,SFMono-Regular,Menlo,monospace;color:var(--ink);letter-spacing:0}"
    ".flow-card{margin:20px 0;padding:4px 0}"
    ".flow-step{position:relative;display:grid;grid-template-columns:26px 16px minmax(0,1fr);column-gap:11px;align-items:start;padding-bottom:22px}"
    ".flow-step:last-child{padding-bottom:0}"
    ".flow-step::after{content:'';position:absolute;left:44.5px;top:17px;bottom:-3px;width:1px;background:var(--line)}"
    ".flow-step:last-child::after{display:none}"
    ".flow-num{font:600 11.5px/20px ui-monospace,SFMono-Regular,Menlo,monospace;color:var(--sub);text-align:right;font-variant-numeric:tabular-nums}"
    ".flow-dot{position:relative;z-index:1;width:8px;height:8px;border-radius:50%;border:1.5px solid var(--ink);background:var(--bg);margin:6px auto 0}"
    ".flow-step:last-child .flow-dot{background:var(--ink)}"
    ".flow-t{font-size:15.5px;font-weight:650;color:var(--ink);line-height:1.42;letter-spacing:-0.015em}"
    ".flow-s{font-size:14px;color:var(--sub);line-height:1.55;margin-top:3px}"
    ".flow-br{margin-top:10px;padding-left:2px;display:flex;flex-direction:column;gap:8px}"
    ".flow-bi{position:relative;padding-left:16px}"
    ".flow-bi::before{content:'';position:absolute;left:0;top:0;bottom:0;width:1px;background:var(--line)}"
    ".flow-bi:last-child::before{height:10px}"
    ".flow-bi::after{content:'';position:absolute;left:0;top:10px;width:10px;height:1px;background:var(--line)}"
    ".flow-bi .flow-t{font-size:14.5px;font-weight:600}.flow-bi .flow-s{font-size:13.5px;margin-top:1px}"
    "img{max-width:100%;border-radius:12px;display:block;margin:8px 0 18px}"
)


def _html_inline(text):
    """doc_html 전용: HTML 이스케이프 후 **굵게**, `코드`, [링크](https)만 안전하게 태그로."""
    s = H.escape(str(text or ""))
    s = re.sub(r"`([^`\n]+?)`", r'<code class="ic">\1</code>', s)
    s = re.sub(r"\*\*([^*\n]+?)\*\*", r"<strong>\1</strong>", s)
    s = re.sub(
        r"\[([^\[\]\n]{1,100})\]\((https?://(?:(?!&(?:lt|gt|quot|#x27);)[^\s()])+)\)",
        r'<a href="\2" target="_blank" rel="noopener noreferrer">\1</a>',
        s,
    )
    return s


def _lang_name(lang):
    k = str(lang or "").strip().lower()
    return _LANG_LABEL.get(k, (k.upper() if len(k) <= 4 else k.capitalize()) if k else "Plaintext")


def doc_html(title, blocks):
    """다듬은 글 덩이 → 한 장짜리 페이지(무채색, 밝음·어두움). 앱의 보기·웹 창이 그대로 띄울 수 있다."""
    e = H.escape
    out, lst = [], None
    has_code = False
    copy_ico = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>'
    arrow_ico = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M7 14l5 5 5-5"/></svg>'
    for b in blocks:
        t = b["t"]
        if t != "li" and lst:
            out.append("</%s>" % lst)
            lst = None
        if t == "h":
            out.append("<h%d>%s</h%d>" % (b["level"], e(b["text"]), b["level"]))
        elif t == "p":
            out.append("<p>%s</p>" % _html_inline(b["text"]).replace("\n", "<br>"))
        elif t == "li":
            want = "ol" if "n" in b else "ul"
            if lst != want:
                if lst:
                    out.append("</%s>" % lst)
                out.append("<%s>" % want)
                lst = want
            out.append('<li class="d%d">%s</li>' % (b.get("depth", 0), _html_inline(b["text"])))
        elif t == "quote":
            out.append("<blockquote>%s</blockquote>" % _html_inline(b["text"]))
        elif t == "callout":
            ck = e(b.get("kind") or "note")
            cl = e(b.get("label") or "참고")
            out.append('<div class="callout co-%s"><span class="co-tag">%s</span><div class="co-body">%s</div></div>' % (ck, cl, _html_inline(b["text"])))
        elif t == "code":
            has_code = True
            ln = e(_lang_name(b.get("lang")))
            out.append('<div class="code-card"><div class="code-hd"><span class="code-lang">%s</span><button type="button" class="copy-btn" aria-label="복사">%s<span>복사</span></button></div><pre><code>%s</code></pre></div>' % (ln, copy_ico, e(b["text"])))
        elif t == "flow":
            parts = []
            steps = b.get("steps") or []
            for idx, st in enumerate(steps):
                sub = '<div class="flow-s">%s</div>' % _html_inline(st["sub"]) if st.get("sub") else ""
                br_html = ""
                if st.get("branch"):
                    bs = []
                    for br in st["branch"]:
                        bsub = '<div class="flow-s">%s</div>' % _html_inline(br["sub"]) if br.get("sub") else ""
                        bs.append('<div class="flow-bi"><div class="flow-t">%s</div>%s</div>' % (e(br.get("title") or ""), bsub))
                    br_html = '<div class="flow-br">%s</div>' % "".join(bs)
                parts.append('<div class="flow-step"><span class="flow-num">%02d</span><span class="flow-dot" aria-hidden="true"></span><div><div class="flow-t">%s</div>%s%s</div></div>' % (idx + 1, e(st.get("title") or ""), sub, br_html))
            out.append('<div class="flow-card">%s</div>' % "".join(parts))
        elif t == "table":
            rows = b["rows"]
            h = "".join("<th>%s</th>" % _html_inline(c) for c in rows[0]) if b.get("head") else ""
            body = rows[1:] if b.get("head") else rows
            short = all(len(re.sub(r"\*\*|`", "", r[0])) <= 12 for r in rows if r)
            out.append('<div class="tbl-wrap"><table class="%s">%s%s</table></div>' % (
                "k" if short else "",
                "<thead><tr>%s</tr></thead>" % h if h else "",
                "<tbody>%s</tbody>" % "".join("<tr>%s</tr>" % "".join("<td>%s</td>" % _html_inline(c) for c in r) for r in body),
            ))
        elif t == "img":
            out.append('<img src="%s" alt="%s">' % (e(b["url"]), e(b.get("alt") or "")))
    if lst:
        out.append("</%s>" % lst)
    head = "" if (blocks and blocks[0]["t"] == "h") else ("<h1>%s</h1>" % e(title or "결과"))
    js = ""
    if has_code:
        js = (
            "<script>document.addEventListener('click',function(e){var b=e.target.closest&&e.target.closest('.copy-btn');"
            "if(!b)return;var c=b.closest('.code-card').querySelector('code'),t=c?c.textContent:'';"
            "function ok(){b.classList.add('ok');var s=b.querySelector('span');if(s)s.textContent='복사됨';"
            "setTimeout(function(){b.classList.remove('ok');if(s)s.textContent='복사'},1500)}"
            "if(navigator.clipboard&&navigator.clipboard.writeText){navigator.clipboard.writeText(t).then(ok,function(){})"
            "}else{var a=document.createElement('textarea');a.value=t;document.body.appendChild(a);a.select();try{document.execCommand('copy');ok()}catch(_){}a.remove()}});</script>"
        )
    return ('<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
            "<title>%s</title><style>%s</style></head><body>%s%s%s</body></html>" % (e(title or "결과"), DOC_CSS, head, "".join(out), js))


# ------------------------------------------------------------------ 보고(끝남) 더하기
_NONE = re.compile(r"^\s*(없음|없어요|없습니다|해당 없음|-)\s*[.]?\s*$")


def _lines(text, key):
    rx = re.compile(r"^\s*%s\s*[:：]\s*(.+)$" % key, re.M)
    return [m.strip() for m in rx.findall(text or "") if m.strip() and not _NONE.match(m)]


def norm_path(cand):
    """'보여 줄 것:' 줄의 자리: 링크·<>·백틱·file://·%XX·~ 를 풀고, Work 기준 상대 경로로."""
    from urllib.parse import unquote
    s = str(cand or "").strip().strip("`\"' ")
    m = re.search(r"\]\(\s*<?([^)>]+?)>?\s*\)", s)
    if m:
        s = m.group(1)
    s = s.strip().strip("<>").strip("`\"' ")
    if s.lower().startswith("file://"):
        s = s[7:]
        if s.lower().startswith("localhost/"):
            s = s[9:]
    if "%" in s:
        with oops.quiet():
            s = unquote(s)
    s = unicodedata.normalize("NFC", os.path.expanduser(s) if s.startswith("~") else s).rstrip(".,;:)")
    try:
        import worker
        wd = os.path.realpath(worker.WORK_DIR)
    except Exception:
        wd = os.path.realpath(os.path.expanduser("~/Work"))
    if os.path.isabs(s):
        r = os.path.realpath(s)
        if r.startswith(wd + os.sep):
            s = r[len(wd) + 1:]
    return s


def extra(text, lv="easy"):
    """outgate.gate 가 부른다: 마지막 답의 '더 알아둘 것:'·'보여 줄 것:' 줄 → {"more": [...], "show_files": [{"path","caption"}]}."""
    out = {}
    keep = lv == "pro"
    more = []
    for raw in _lines(text, r"더\s*알아\s*둘\s*것")[:MORE_MAX + 2]:
        s = one_line(raw, keep)
        with oops.quiet():
            import voice
            s = voice.say(s)
        s = " ".join(str(s or "").split())
        if s and s not in more:
            more.append(s if len(s) <= MORE_LEN else s[:MORE_LEN - 1].rstrip() + "…")
    if more:
        out["more"] = more[:MORE_MAX]
    files = []
    for raw in _lines(text, r"보여\s*줄\s*것")[:SHOW_FILES + 2]:
        p, _, cap = raw.partition("|")
        p = norm_path(p)
        if not p or p in [f["path"] for f in files]:
            continue
        cap = one_line(cap.strip(), keep)
        files.append({"path": p, "caption": (cap[:40] if cap else "")})
    if files:
        out["show_files"] = files[:SHOW_FILES]
    return out


def tidy_report(rep, lv="easy"):
    """outgate.gate 가 내기 직전: 사람에게 보이는 칸에서 기호를 걷는다(위치는 보고 수준이 pro 일 때만 둔다)."""
    keep = lv == "pro"
    with oops.quiet():
        for k in ("head", "missed"):
            if rep.get(k):
                rep[k] = one_line(rep[k], keep)
        rep["changes"] = [{"before": one_line(c.get("before") or "", keep), "after": one_line(c.get("after") or "", keep)} for c in rep.get("changes") or []]
        rep["evidence"] = [one_line(e, keep) for e in rep.get("evidence") or [] if e]
        if rep.get("said"):
            rep["said"] = md_plain(rep["said"], keep)
        for m in rep.get("mine") or []:
            m["title"], m["note"] = one_line(m.get("title") or "", keep), one_line(m.get("note") or "", keep)
    return rep


# ------------------------------------------------------------------ 결과 창에 보일 것
WRITING = re.compile(r"메모|글\b|글 |안내문|공문|편지|해설|설명서|조사|정리|요약|점검표|목록|계획|기획안|보고서|원고|대본|문구|목차|체크리스트|일정표|명단|레시피")


def _rep(store, jid):
    r = store.q("SELECT report, title, path FROM jobs WHERE id=?", (int(jid),))
    if not r:
        return None, None, None
    try:
        rep = json.loads(r[0]["report"]) if r[0]["report"] else {}
    except (ValueError, TypeError):
        rep = {}
    return (rep if isinstance(rep, dict) else {}), r[0]["title"], r[0]["path"]


_PLAY_EXTS = (".caf", ".aiff", ".aif")


def _resolve_file(H, p):
    if not p or H is None:
        return None
    got = None
    try:
        got = H._result_file(p)
    except Exception:
        got = None
    if not got and hasattr(H, "_media_file"):
        try:
            got = H._media_file(p)
        except Exception:
            got = None
    return got


def show_for(d, rep, H):
    """state.done[] 한 칸(서버가 file·thumb·shots·explain 을 붙인 뒤)과 그 일의 보고 → (show, log)."""
    import mediaout
    jid = d.get("id")
    show, seen = [], set()
    files = (rep or {}).get("show_files") or []
    main = d.get("path")
    f = d.get("file") or {}
    for n, sf in enumerate(files):
        got = _resolve_file(H, sf["path"])
        if not got:
            continue
        seen.add(os.path.realpath(got[0]))
        kind = got[1]
        base = "/done/%s/show/%d" % (jid, n)
        cap = sf.get("caption") or ""
        name = os.path.basename(got[0])
        if kind == "html":
            show.append({"kind": "page", "url": base, "thumb": base + "/thumb", "caption": cap})
        elif kind == "audio":
            it = {"kind": "audio", "url": base, "name": name, "caption": cap}
            if os.path.splitext(got[0])[1].lower() in _PLAY_EXTS:
                it["play_url"] = base + "?play=1"
            show.append(it)
        elif kind == "video":
            show.append({"kind": "video", "url": base, "thumb": base + "/thumb", "name": name, "caption": cap})
        elif kind in ("image", "pdf", "file"):
            show.append({"kind": kind, "url": base, "name": name, "caption": cap})
            if kind == "image" and mediaout.pic_ratio(got[0]):
                show[-1]["ratio"] = mediaout.pic_ratio(got[0])
        elif kind == "text":
            show.append({"kind": "doc", "url": base + "/doc", "caption": cap})
    main_real = None
    if main and f:
        got = _resolve_file(H, main)
        main_real = os.path.realpath(got[0]) if got else None
    log = None
    if f and main_real not in seen:
        k = f.get("kind")
        fname = f.get("name") or (os.path.basename(main) if main else "")
        if k == "html":
            show.insert(0, {"kind": "page", "url": f["url"], "thumb": d.get("thumb") or "/done/%s/thumb" % jid})
        elif k in ("audio", "video", "image", "pdf", "file"):
            if not main or main_real is not None:
                it = {"kind": k, "url": f["url"]}
                if fname:
                    it["name"] = fname
                if k == "audio":
                    if f.get("play_url"):
                        it["play_url"] = f["play_url"]
                    elif os.path.splitext(fname or main or "")[1].lower() in _PLAY_EXTS:
                        it["play_url"] = f["url"] + "?play=1"
                elif k == "video":
                    it["thumb"] = d.get("thumb") or "/done/%s/thumb" % jid
                show.insert(0, it)
        elif k == "text":
            # 결과 글: 결과물이 글 자체인 일(보여 줄 것에 적었거나, 다른 보일 것이 없고 제목이 글 만들기)이면 창에, 아니면 작업 기록(과정 보기)
            if not files and not d.get("shots") and WRITING.search(str(d.get("title") or "")):
                show.append({"kind": "doc", "url": "/done/%s/doc" % jid})
            else:
                log = "/done/%s/doc" % jid
    elif f and f.get("kind") == "text":
        pass
    for p in d.get("shots") or []:
        show.append({"kind": "pair", "name": p.get("name") or "", "before": p.get("before"), "after": p.get("after")})
    dia = d.get("diagram") or (d.get("explain") if d.get("explain") and not d.get("shots") else None)
    if dia and main and str(dia).endswith("/explain"):
        try:
            if not H._explain_file(main):
                dia = None
        except Exception:
            dia = None
    if dia:
        show.append({"kind": "image", "url": dia, "caption": "한눈에 보기"})
    import docview
    pics = [s for s in show if s["kind"] == "image"]
    for s, (title, _, save) in zip(pics, mediaout.pic_names(pics)):   # name 은 남겨 둔다: 결과 카드가 파일 목록과 맞춰 볼 때 쓴다
        s["save"] = save
        if title:
            s["title"] = title
    for s in show:
        if not s.get("caption"):
            s.pop("caption", None)
        docview.tag(s)
    return show[:SHOW_MAX], log


# ------------------------------------------------------------------ 대화 기록 딱지·줄의 중계 말
RELAY = re.compile(r"^\s*(일로 맡겼어요|끝났어요|내 할 일에 적었어요|할 일에 적었어요|시작했어요|시작할게요|이어서 할게요|[^·\n]{1,30}에 이었어요|[^·\n]{1,30}에서 시작할게요)\s*(·|$)")


def is_relay(text):
    return bool(RELAY.match(str(text or "")))


def _talk_jobs(extra):
    if not isinstance(extra, dict):
        return [], None
    for key in ("trace", "moved"):
        tr = extra.get(key)
        if isinstance(tr, dict):
            if tr.get("jobs"):
                return [j.get("id") if isinstance(j, dict) else j for j in tr["jobs"]], key
            if tr.get("mine"):
                return [], "mine"
    if extra.get("job"):
        return [extra["job"]], "job"
    return [], None


def lines_for(store, ids, steps=False):
    """말풍선·소식에 필요한 줄과 첫 작업을 함께 읽는다. 같은 단계 계산을 두 번 하지 않는다."""
    import flow, thread_read
    lines, first = {}, {}
    keys = {int(i) for i in ids if str(i).isdigit()}
    if not keys:
        return lines, first
    rows = thread_read.select_ids(store, "SELECT * FROM threads WHERE id IN ({ids})", keys)
    with flow.read_threads(store, keys, preview=False) as page:
        for row in rows:
            t = dict(row)
            tid = t["id"]
            first[tid] = min(page.refs[tid], default=None)
            line = {"id": tid, "project": t.get("project") or None, "title": t.get("title") or ""}
            lines[tid] = line
            with oops.quiet():
                ph = flow.phase(store, t) or {}
                line["phase"] = ph.get("phase") or "done"
                line["now"] = ph.get("now") or ""
                if ph.get("result"):
                    line["result"] = ph["result"]
                elif line["phase"] == "done":
                    last = next((j for j in reversed(page.jobs[tid]) if j["status"] == "done"), None)
                    if last:
                        line["result"] = flow._result_line(store, last)
                if steps:
                    line.update(flow.step_pos(ph.get("steps") or []))
    return lines, first


def hide_hand(raw):
    """플롭-512: 떼어지지 않은 채 적힌 넘김 줄(`[일로 넘김] …` 처럼 감싸 써서 못 알아봤던 옛 답)은 말풍선에 보이지 않게.
    줄을 고르는 규칙은 worker.cut_marks 와 같다(서버에서 worker 가 올라와 있을 때만, 없으면 그대로)."""
    w = sys.modules.get("worker")
    if not isinstance(raw, str) or not w or not hasattr(w, "unwrap_marks") or not any(m in raw for m in w.MARKS):
        return raw
    lines = w.unwrap_marks(raw).split("\n")
    keep = [ln for ln in lines if not any(ln.strip().startswith(m) and ln.strip()[len(m):].strip(" :·-") for m in w.MARKS)]
    return ("\n".join(keep).strip() or raw) if len(keep) < len(lines) else raw


def decorate_talk(store, items):
    """state.talk[] 를 화면용으로: plop 말 다듬기(위치를 물은 답은 위치 그대로), 일로 간 줄에 kind·line."""
    prev_me, routed = "", []
    do_talk, do_line = on("talk"), on("line")
    for d in items:
        if d.get("role") == "me":
            prev_me = d.get("text") or ""
            continue
        if do_talk and isinstance(d.get("text"), str):
            raw = hide_hand(d["text"])
            kp = asks_location(prev_me)
            d["text"] = md_plain(raw, keep_paths=kp)
            if has_rich_md(raw):
                d["rich"] = md_rich(raw, keep_paths=kp)
                d["blocks"] = talk_blocks(raw, keep_paths=kp)
        if not do_line:
            continue
        ids, how = _talk_jobs(d.get("extra"))
        if how == "mine":
            d["kind"] = "mine"
            continue
        th = d.get("thread") or {}
        if not ids or not th.get("id"):
            continue
        routed.append((d, int(th["id"]), ids))
    lines, first = lines_for(store, (tid for _, tid, _ in routed))
    for d, tid, jobs in routed:
        first_id = first.get(tid)
        d["kind"] = "route" if first_id is None or first_id in {int(j) for j in jobs if str(j).isdigit()} else "join"
        if tid in lines:
            d["line"] = lines[tid]
    return items


@oops.give('')
def _prev_me(store, tid):
    r = store.q("SELECT text FROM talk WHERE id<? AND role='me' ORDER BY id DESC LIMIT 1", (int(tid),))
    return r[0]["text"] if r else ""


# ------------------------------------------------------------------ 붙이기
def install(srv):
    """srv: server 모듈. flow.install 보다 앞에서 부른다(flow 가 full_state 를 맨 바깥에서 감싼다)."""
    store, H, Bad = srv.STORE, srv.H, srv.Bad
    global _STORE
    _STORE = store   # split-1210 hide_ids 가 일 제목을 찾는 곳
    err = lambda e: sys.stderr.write("[plop] readable: %s %s\n" % (type(e).__name__, str(e)[:160]))

    # 1. 보고 칸: more 를 열어 보기·끝남 카드에 (show_files 같은 자리는 내보내지 않는다)
    raw_full, raw_card = store_mod._report_full, store_mod._report_card

    def report_full(s):
        out = raw_full(s)
        if out:
            with suppress(ValueError, TypeError):
                d = once.loads(s) if s else {}
                if isinstance(d, dict) and d.get("more"):
                    out["more"] = once.fresh(d["more"])
        return out

    def report_card(s):
        out = raw_card(s)
        if out:
            with suppress(ValueError, TypeError):
                d = once.loads(s) if s else {}
                if isinstance(d, dict) and d.get("more"):
                    out["more"] = once.fresh(d["more"])
        return out
    store_mod._report_full, store_mod._report_card = report_full, report_card

    # 2. 대화 기록·말풍선·할 일 메모·메신저(plop 이 쓴 것)
    raw_talk = store.talk_list

    def talk_list(*a, **k):
        out = raw_talk(*a, **k)
        if not on():
            return out
        try:
            decorate_talk(store, out)
        except Exception as e:
            err(e)
        return out
    store.talk_list = talk_list

    raw_emit = store.emit

    def emit(event, data):
        if event == "talk" and isinstance(data, dict) and isinstance(data.get("text"), str) and on("talk"):
            try:
                raw = hide_hand(data["text"])
                kp = asks_location(_prev_me(store, data.get("id") or 0))
                nd = dict(data, text=md_plain(raw, keep_paths=kp))
                if has_rich_md(raw):
                    nd["rich"] = md_rich(raw, keep_paths=kp)
                    nd["blocks"] = talk_blocks(raw, keep_paths=kp)
                data = nd
            except Exception as e:
                err(e)
        return raw_emit(event, data)
    store.emit = emit

    raw_mine = store.mine_list

    def mine_list(*a, **k):
        out = raw_mine(*a, **k)
        if on():
            for d in out:
                with oops.quiet():
                    if d.get("note"):
                        d["note"] = one_line(d["note"])
                    if d.get("title"):
                        d["title"] = one_line(d["title"])
        return out
    store.mine_list = mine_list

    raw_msg = store.msg_public

    def msg_public(r, *a, **k):
        d = raw_msg(r, *a, **k)
        if on() and isinstance(d, dict) and isinstance(d.get("text"), str):
            with oops.quiet():
                own = (d.get("agent") or "") in ("plop", "update", "servers")
                d["text"] = md_plain(d["text"], keep_paths=not own)
        return d
    store.msg_public = msg_public

    raw_notify = store.notify

    def notify(kind, title, text, extra=None):
        if on():
            with oops.quiet():
                title, text = one_line(title or ""), one_line(text or "")
        return raw_notify(kind, title, text, extra)
    store.notify = notify

    # 3. 줄 화면: plop 말 다듬기·중계 말 표시
    try:
        import dispatch
        raw_items = dispatch.thread_items

        def thread_items(st, tid):
            items = raw_items(st, tid)
            if not on():
                return items
            prev = ""
            for it in items:
                with oops.quiet():
                    if it.get("kind") != "talk":
                        continue
                    if it.get("who") == "me":
                        prev = it.get("text") or ""
                        continue
                    if is_relay(it.get("text")):
                        it["relay"] = True
                    if on("talk") and isinstance(it.get("text"), str):
                        raw = hide_hand(it["text"])
                        kp = asks_location(prev)
                        it["text"] = md_plain(raw, keep_paths=kp)
                        if has_rich_md(raw):
                            it["rich"] = md_rich(raw, keep_paths=kp)
                            it["blocks"] = talk_blocks(raw, keep_paths=kp)
            return items
        dispatch.thread_items = thread_items
    except Exception as e:
        err(e)

    # 4. 결과 창: state.done[] 에 show·log, GET /jobs/:id 에도
    def decorate_done(state):
        if not on("show"):
            return state
        done = state.get("done") or []
        ids = [d.get("id") for d in done if d.get("id")]
        reps = {}
        if ids:
            for r in store.q("SELECT id, report FROM jobs WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids)):
                try:
                    v = once.loads(r["report"]) if r["report"] else {}   # 보기만 한다
                except (ValueError, TypeError):
                    v = {}
                reps[r["id"]] = v if isinstance(v, dict) else {}
        for d in done:
            if not d.get("id"):
                continue
            try:
                show, log = show_for(d, reps.get(d["id"]), H)
                if show:
                    d["show"] = show
                if log:
                    d["log"] = log
            except Exception as e:
                err(e)
        return state

    def full_state(out):
        try:
            decorate_done(out)
        except Exception as e:
            err(e)
        try:   # split-1210 고칠 거리 글·메모의 일 번호(옛 "일 #512 로 바로 고치는 중")도 제목·쉬운 말로
            for f in (out.get("feedback") or []) if isinstance(out, dict) else []:
                n = f.get("note")
                if isinstance(n, str) and n:
                    f["note"] = re.sub(r"^일\s*#\d+\s*로\s*", "", n) or n
                if isinstance(f.get("text"), str):
                    f["text"] = hide_ids(f["text"])
        except Exception as e:
            err(e)
    hooks.post(srv, "full_state", full_state, by="readable")

    raw_job = H.r_job

    def r_job(self, qs, jid):
        out = raw_job(self, qs, jid)
        try:
            d = out.get("job") if isinstance(out, dict) and isinstance(out.get("job"), dict) else out
            if on("show") and isinstance(d, dict) and d.get("status") == "done":
                rep, title, path = _rep(store, jid)
                one = {"id": int(jid), "title": title, "path": path, "shots": d.get("shots")}
                got = _resolve_file(H, path) if path else None
                if got:
                    one["file"] = {"url": "/jobs/%s/file" % jid, "kind": got[1], "name": os.path.basename(got[0])}
                    if got[1] == "audio" and os.path.splitext(got[0])[1].lower() in _PLAY_EXTS:
                        one["file"]["play_url"] = "/jobs/%s/file?play=1" % jid
                    if got[1] != "audio":
                        one["thumb"] = "/done/%s/thumb" % jid
                    d.setdefault("file", one["file"])
                    if "thumb" in one:
                        d.setdefault("thumb", one["thumb"])
                if H._explain_file(path):
                    one["explain"] = "/done/%s/explain" % jid
                show, log = show_for(one, rep, H)
                if show:
                    d["show"] = show
                if log:
                    d["log"] = log
                if d.get("report") and rep.get("more"):
                    d["report"]["more"] = rep["more"]
        except Exception as e:
            err(e)
        return out
    H.r_job = r_job

    # 5. 길: 다듬은 글·보여 줄 것·글 안 그림
    def _doc_src(jid, n=None):
        rep, title, path = _rep(store, jid)
        if title is None:
            raise Bad(404, "그 일이 없어요.")
        if n is None:
            src = path
        else:
            files = (rep or {}).get("show_files") or []
            if int(n) >= len(files):
                raise Bad(404, "보여 줄 것이 없어요.")
            src = files[int(n)]["path"]
            cap = files[int(n)].get("caption")
            title = cap or title
        got = _resolve_file(H, src) if src else None
        if not got:
            raise Bad(404, "보여 줄 수 있는 결과가 없어요.")
        return got, title, src

    def _imgs(src_rel, real):
        base = os.path.dirname(src_rel)
        found = []

        def img(ref):
            ref = norm_path(ref)
            cand = ref if ref.startswith("_AI") or os.path.isabs(ref) else os.path.normpath(os.path.join(base, ref))
            got = H._result_file(cand)
            if not got or got[1] != "image":
                return None
            found.append(cand)
            return len(found) - 1
        return img, found

    def _send(h, body, ctype, csp=None):
        h.send_response(200)
        h.send_header("Content-Type", ctype)
        h.send_header("Content-Length", str(len(body)))
        h.send_header("Cache-Control", "no-store")
        h.send_header("X-Content-Type-Options", "nosniff")
        h.send_header("Referrer-Policy", "no-referrer")
        h.send_header("Content-Security-Policy", csp or "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:")
        h.end_headers()
        if getattr(h, "command", "GET") != "HEAD":
            h.wfile.write(body)

    def doc_of(h, qs, jid, n=None):
        got, title, src = _doc_src(jid, n)
        if got[1] != "text":
            raise Bad(404, "글로 된 결과가 아니에요.")
        with open(got[0], "rb") as fh:
            md = fh.read(DOC_BYTES).decode("utf-8", "replace")
        img, found = _imgs(src, got[0])
        pre = "/done/%s/doc/img/" % jid if n is None else "/done/%s/show/%s/img/" % (jid, n)
        blocks = doc_blocks(md, img=lambda ref: (lambda k: None if k is None else pre + str(k))(img(ref)))
        want_html = str(((qs or {}).get("html") or ["0"])[0]) not in ("0", "", "false")
        if want_html:
            page = doc_html(title, blocks).encode("utf-8")
            _send(h, page, "text/html; charset=utf-8", "sandbox allow-scripts; default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'self' data:")
            return None
        return {"title": title or "", "blocks": blocks}

    def log_of(h, qs, jid):
        """작업 기록: 적힌 차례마다 때와 한 줄, 그 아래 AI 가 남긴 말 그대로."""
        import i18n
        j = store.job(int(jid))
        if not j:
            raise Bad(404, "그 일이 없어요.")
        rows = [{"t": "li", "text": time.strftime("%H:%M ", time.localtime(float(n.get("at") or 0))) + i18n.out(str(n["t"]))} for n in j.get("notes") or [] if n.get("t")]
        said = doc_blocks(j.get("result_text") or "")
        if said:
            rows += [{"t": "h", "level": 2, "text": i18n.out("AI가 남긴 말")}] + said
        import cardrole
        kept = H._result_file(j["path"]) if cardrole.is_log(j.get("path")) else None
        if kept:
            with open(kept[0], "rb") as fh:
                rows += doc_blocks(fh.read(DOC_BYTES).decode("utf-8", "replace"))
        _send(h, doc_html(j.get("title"), rows).encode("utf-8"), "text/html; charset=utf-8")

    def doc_img(h, qs, jid, k, n=None):
        got, title, src = _doc_src(jid, n)
        with open(got[0], "rb") as fh:
            md = fh.read(DOC_BYTES).decode("utf-8", "replace")
        img, found = _imgs(src, got[0])
        doc_blocks(md, img=img)
        if int(k) >= len(found):
            raise Bad(404, "그림이 없어요.")
        g = H._result_file(found[int(k)])
        if not g:
            raise Bad(404, "그림이 없어요.")
        raw = str(((qs or {}).get("raw") or ["0"])[0]) not in ("0", "", "false")
        if hasattr(H, "_image_body"):
            body, ctype = H._image_body(g[0], g[2], raw=raw)
        else:
            with open(g[0], "rb") as fh:
                body, ctype = fh.read(), g[2]
        _send(h, body, ctype, "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:")
        return None

    def show_file(h, qs, jid, n):
        got, title, src = _doc_src(jid, n)
        path, kind, ctype = got[0], got[1], ("text/html; charset=utf-8" if got[1] == "html" else got[2])
        if hasattr(h, "_send_preview") and h._send_preview(qs, path):
            return None
        if kind == "file" or (qs or {}).get("download") == ["1"]:
            return h._send_file_range(path, ctype, attachment_name=os.path.basename(path))
        if kind == "image" and hasattr(H, "_image_body"):
            raw = str(((qs or {}).get("raw") or ["0"])[0]) not in ("0", "", "false")
            body, ctype = H._image_body(path, ctype, raw=raw)
            _send(h, body, ctype)
            return None
        if kind == "text" and os.path.splitext(path)[1].lower() in DOC_PAGE_EXT \
                and str(((qs or {}).get("raw") or ["0"])[0]) in ("0", "", "false"):
            # plop-486: 글(md) 결과를 '화면'으로 연 링크(같은 일을 다시 돌려 자리 번호가 글로 바뀐 확인 부탁 카드 등)에 날 글을 보내면
            #   아이폰 보기 창이 html 로 넣어 #·**·표·줄바꿈이 한 덩어리로 뭉쳤다 → 다듬은 한 장(/doc?html=1 과 같은 것). 날 글은 ?raw=1
            return doc_of(h, dict(qs or {}, html=["1"]), jid, n)
        want_play = str(((qs or {}).get("play") or ["0"])[0]) not in ("0", "", "false")
        if kind == "audio" and want_play:
            with oops.quiet():
                import mediaout
                data_dir = getattr(srv, "DATA", None) or os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")
                conv = mediaout.playable_audio(path, os.path.join(data_dir, "media_cache"))
                if conv:
                    path, ctype = conv
        if hasattr(h, "_send_file_range"):
            h._send_file_range(path, ctype, csp=H.HTML_CSP if kind == "html" else getattr(H, "MEDIA_CSP", None))
            return None
        with open(path, "rb") as fh:
            body = fh.read()
        if kind == "html":
            _send(h, body, "text/html; charset=utf-8", H.HTML_CSP)
        else:
            _send(h, body, ctype)
        return None

    def show_thumb(h, qs, jid, n):
        got, title, src = _doc_src(jid, n)
        p = h._thumb("%s-s%s" % (jid, n), got[0], got[1])
        if not p:
            raise Bad(404, "미리 보기 그림을 만들지 못했어요.")
        with open(p, "rb") as fh:
            _send(h, fh.read(), "image/jpeg")
        return None

    srv.ROUTES[0:0] = [
        (r"/done/(\d+)/doc", "GET", lambda h, qs, jid: doc_of(h, qs, jid)),
        (r"/done/(\d+)/doc/img/(\d+)", "GET", lambda h, qs, jid, k: doc_img(h, qs, jid, k)),
        (r"/done/(\d+)/log", "GET", log_of),
        (r"/done/(\d+)/show/(\d)", "GET", show_file),
        (r"/done/(\d+)/show/(\d)/thumb", "GET", show_thumb),
        (r"/done/(\d+)/show/(\d)/doc", "GET", lambda h, qs, jid, n: doc_of(h, qs, jid, n)),
        (r"/done/(\d+)/show/(\d)/img/(\d+)", "GET", lambda h, qs, jid, n, k: doc_img(h, qs, jid, k, n)),
    ]

    # 6. 글 결과의 작은 미리 보기 그림에 '#'·'**' 가 찍히던 것: 다듬은 글로 찍는다(이름에 -r 를 붙여 옛 그림을 다시 만든다)
    raw_thumb = H._thumb

    def _thumb(self, jid, src, kind):
        if kind != "text" or not on():
            return raw_thumb(self, jid, src, kind)
        try:
            with open(src, "r", encoding="utf-8", errors="replace") as fh:
                md = fh.read(8000)
            d = tempfile.mkdtemp(prefix="ploprd")
            try:   # 부를 때마다 결과 글 사본이 든 임시 폴더가 쌓이던 것(12-17 점검 중간)
                tmp = os.path.join(d, os.path.basename(src))
                with open(tmp, "w", encoding="utf-8") as fh:
                    fh.write(md_plain(md))
                st = os.stat(src)
                os.utime(tmp, (st.st_atime, st.st_mtime))
                return raw_thumb(self, "%s-r" % jid, tmp, kind)
            finally:
                shutil.rmtree(d, ignore_errors=True)
        except Exception as e:
            err(e)
            return raw_thumb(self, jid, src, kind)
    H._thumb = _thumb
