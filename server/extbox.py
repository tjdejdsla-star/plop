#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-480 2단계: 긴 자료는 바깥 자료함에 두고 목차만 먼저 준다.

일을 맡길 때 긴 글(붙여 넣은 긴 원문, 영상을 대신 보고 적은 내용, 긴 받아쓴 글)이나
여러 문서 첨부를 입력창에 통째로 붓지 않는다. 작업실의 첨부/자료함/플롭-<일번호>/ 에
파일로 두고, 지시문에는 파일 자리·분량·앞 몇 줄만 적는다. AI 는 목차를 보고 필요한 곳만 연다.
짧은 자료는 지금처럼 그대로 싣는다.

끄기: data/config.json 에 "ext_box": false (또는 HUB_EXT_BOX=0). 끄면 예전처럼 모두 그대로 싣는다.
"""
from __future__ import annotations
import hashlib, os, re

import config

LONG = 4000        # 이 글자 수를 넘는 덩어리는 바깥으로
MANY = 3           # 글이 든 첨부(문서·음성)가 이만큼 이상이면 목차로
KEEP = 1500        # 바깥으로 보낸 덩어리를 안에 남길 때: 이 글자 수 아래 조각은 그대로 둔다
TRANSCRIPT = 300   # 목차로 바꿀 때 이보다 긴 받아쓴 글은 파일로
HEAD, TAIL = 1500, 600   # 긴 원문은 앞뒤만 남긴다
TAG = "[바깥 자료함]"
_ATT = "\n\n[첨부]\n"
_SAFE = re.compile(r"[^0-9A-Za-z가-힣_-]+")


def on(eng=None):
    """켜져 있고, 맡은 AI 가 파일을 직접 열 수 있을 때만 (도구 없는 로컬 모델은 예전처럼)."""
    try:
        c = config.get()
        if c.get("ext_box", os.environ.get("HUB_EXT_BOX", "1") != "0") is False:
            return False
    except Exception:
        return False
    if eng is not None and getattr(eng, "type", "") == "openai":
        return False
    return True


def box_dir(jid):
    return os.path.join(config.work_dir(), config.workshop(), "첨부", "자료함", "플롭-%s" % jid)


def put(jid, name, text):
    """자료함에 글 하나를 둔다. 같은 이름이 있으면 덮어쓴다(같은 일의 같은 자료). 돌려주는 값: 파일 자리."""
    d = box_dir(jid)
    os.makedirs(d, exist_ok=True)
    p = os.path.join(d, (_SAFE.sub("-", str(name)).strip("-") or "자료") + ".md")
    with open(p, "w", encoding="utf-8") as f:
        f.write(text)
    return p


def preview(text, n=3, width=80):
    """앞 n 줄(빈 줄 빼고, 줄마다 width 자까지)."""
    out = []
    for ln in str(text or "").splitlines():
        ln = " ".join(ln.split())
        if ln:
            out.append(ln[:width] + ("…" if len(ln) > width else ""))
        if len(out) >= n:
            break
    return out


def size_text(text):
    t = str(text or "")
    return "약 %d자 · %d줄" % (len(t), t.count("\n") + 1)


def guide():
    return ("\n(%s 표시가 붙은 자료는 길어서 파일로 두고 목차만 실었다. 통째로 읽지 말고 목차를 보고 이 일에 필요한 파일·구간만 "
            "Read 로 연다(offset·limit 로 나눠 읽기). 인용·수치·이름처럼 원문 그대로가 필요한 것은 꼭 그 파일에서 확인한다.)" % TAG)


def _read(p, limit=200000):
    try:
        with open(p, encoding="utf-8", errors="replace") as f:
            return f.read(limit)
    except OSError:
        return ""


def _items(block):
    """[첨부] 덩어리 → (항목 목록, 끝 안내 줄). 항목은 '- ' 로 시작하는 줄과 그 아래 들여쓴 줄들."""
    items, tail = [], []
    for ln in block.splitlines():
        if ln.startswith("- "):
            items.append([ln])
        elif items and ln.startswith((" ", "\t")):
            items[-1].append(ln)
        elif ln.strip():
            tail.append(ln)
    return items, tail


def attach(block, jid):
    """사진·음성·문서 첨부 덩어리. 짧고 적으면 그대로, 길거나 글 든 첨부가 많으면 목차로."""
    if not block or _ATT not in block:
        return block
    body = block[block.index(_ATT) + len(_ATT):]
    items, tail = _items(body)
    texty = [it for it in items if it[0].startswith(("- 문서:", "- 음성:"))]
    if len(block) <= LONG and len(texty) < MANY:
        return block
    put(jid, "첨부-원본", body)
    out = []
    for n, it in enumerate(items, 1):
        out.append(it[0])
        for ln in it[1:]:
            s = ln.strip()
            if s.startswith("받아쓴 글:") and len(s) > TRANSCRIPT:
                tr = s[len("받아쓴 글:"):].strip()
                p = put(jid, "받아쓴글-%d" % n, tr)
                out.append("  받아쓴 글: %s %s → %s" % (TAG, size_text(tr), p))
                out.append("    앞부분: " + tr[:120] + "…")
                continue
            out.append(ln)
            m = re.match(r"뽑은 글: (/\S+)", s)
            if m and os.path.isfile(m.group(1)):
                txt = _read(m.group(1))
                out.append("    %s %s" % (TAG, size_text(txt)))
                out.extend("    | " + x for x in preview(txt))
    head = "(첨부가 %d개이고 글이 든 것이 %d개라 %s 목차로 실었다. 원래 첨부 글 전체: %s)" % (
        len(items), len(texty), TAG, os.path.join(box_dir(jid), "첨부-원본.md"))
    return _ATT + head + "\n" + "\n".join(out) + ("\n" + "\n".join(tail) if tail else "")


def section(jid, name, text):
    """긴 덩어리 하나(영상 내용·웹 미리 읽기 등). 빈 줄 둘로 나뉜 조각 가운데 긴 것만 바깥으로."""
    if not text or len(text) <= LONG:
        return text
    parts = re.split(r"\n\n(?=\[)", text)
    out = []
    for n, part in enumerate(parts, 1):
        if len(part) <= KEEP:
            out.append(part)
            continue
        lines = part.strip("\n").splitlines()
        title = lines[0][:200] if lines else name
        p = put(jid, "%s-%d" % (name, n), part.strip("\n"))
        rows = ["%s %s" % (TAG, title), "  분량: %s · 파일: %s" % (size_text(part), p)]
        rows.extend("  | " + x for x in preview("\n".join(lines[1:])))
        out.append("\n".join(rows))
    return "\n\n".join(out)


def _middle(text):
    """가운데에서도 같은 간격으로 세 곳을 뽑아 긴 글의 주제와 지시를 찾을 단서를 남긴다."""
    if len(text) < LONG * 2:
        return ""
    return " … ".join(text[i - 60:i + 60] for i in (len(text) // 4, len(text) // 2, len(text) * 3 // 4))


def planning(text):
    """파일을 읽지 않는 계획 단계용 발췌. 원문은 접수 기록에서 따로 가져온다."""
    if len(text) <= LONG or not on():
        return text
    sample = " … ".join(filter(None, (text[:HEAD], _middle(text), text[-TAIL:])))
    return "[긴 글 %d자 중 발췌. 실제 작업 때 원문 전체를 확인할 수 있다] %s" % (
        len(text), " ".join(sample.split()))


def raw(jid, text, name="원문-전체"):
    """사용자가 붙여 넣은 긴 원문(또는 그만큼 긴 정리한 지시): 앞뒤만 남기고 가운데는 자료함 파일로 (전체도 그 파일에)."""
    t, att = str(text or ""), ""
    if _ATT in t:   # 원문에 첨부 덩어리가 붙어 있으면 그 부분은 건드리지 않는다
        t, att = t[:t.index(_ATT)], t[t.index(_ATT):]
    if len(t) <= LONG:
        return t + att
    p = put(jid, name, t)
    mid = len(t) - HEAD - TAIL
    sample = _middle(t)
    excerpt = ("\n가운데 발췌: " + sample) if sample else ""
    return ("%s\n\n…(%s 가운데 약 %d자는 줄였다. 원문 전체: %s)\n"
            "전체 검토·요약은 빠지는 구간 없이 나눠 읽고 각 구간의 요점을 합친다.%s\n\n%s%s" %
            (t[:HEAD], TAG, mid, p, excerpt, t[-TAIL:], att))


def message(jid, text, name):
    """대화·이어 시키기는 저장된 원문 대신 AI에 넘길 사본만 줄인다."""
    if not text or len(text) <= LONG:
        return text
    body, mark, files = text.partition(_ATT)
    try:
        if name == "이어서":
            # 같은 일을 여러 번 이어도 앞 차례에 준 파일을 바꾸지 않는다.
            name += "-" + hashlib.sha256(text.encode()).hexdigest()[:16]
        return raw(jid, body, name) + (attach(mark + files, jid) if mark else "")
    except OSError:
        return text


def question(reply, text, eng):
    if len(text) <= LONG or not on(eng):
        return text
    out = message("대화-%d" % reply, text, "원문-전체")
    return out + guide() if used(out) else out


def used(text):
    return TAG in str(text or "")
