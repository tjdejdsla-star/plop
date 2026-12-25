"""lean-1218 일 지시문(work.md)을 일에 맞게 덜어 낸다. 모든 AI(Claude·Codex·Gemini·로컬)에 같다.

work.md 안의 `<!-- part:이름 when=정규식 about=설명 -->` … `<!-- /part -->` 덩이는 제자리에서 빼고,
이 일에 맞는 덩이만 지시문 끝 [이 일에 맞는 안내]에 붙인다. 맞지 않는 덩이는 파일로 두고
[필요할 때만 읽을 안내]에 한 줄(무엇일 때 · 읽을 파일)만 남긴다(스킬처럼 필요할 때 읽기).
앞부분(몸통)은 모든 일이 같아서 새 일이 앞 일의 캐시를 그대로 읽는다.

`<!-- answer -->` … `<!-- /answer -->` 는 답의 꼴이다. 완주는 다 끝난 뒤에 따로 물으므로(finish.py) 일하는 동안에는 뺀다.

설정(data/config.json) "lean_prompt": {"off": false, "always": ["screen", ...]}
  off   : 예전처럼 모든 덩이를 제자리에 그대로 둔다(표시만 지움).
  always: 늘 붙일 덩이 이름.
"""
from __future__ import annotations
import oops
import os
import re
import config

PART = re.compile(r"<!-- part:(\w+) when=(.*?) about=(.*?) -->\n(.*?)<!-- /part -->\n?", re.S)
MARK = re.compile(r"<!-- /?part[^>]*-->\n?")
ANSWER = re.compile(r"<!-- answer -->\n(.*?)<!-- /answer -->\n", re.S)


@oops.give(dict)
def conf():
    c = config.get().get("lean_prompt")
    return c if isinstance(c, dict) else {}


def hay(j):
    j = j or {}
    parts = [j.get("title"), j.get("raw"), j.get("body"), j.get("cat"), j.get("need"), j.get("followup"),
             " ".join(str(x) for x in (j.get("uses") or []))]
    return " ".join(str(p or "") for p in parts)[:6000]


def full(text):
    """덩이 표시만 지우고 내용은 제자리에(끄기·실패 때)."""
    return MARK.sub("", text)


def answer(text):
    """답의 꼴([답 쓰기]와 [끝맺는 줄])만."""
    return "".join(ANSWER.findall(text or "")).strip()


def split(text, j, data_dir, c=None, plain=False):
    """plain 이면 답의 꼴을 뺀다."""
    text = ANSWER.sub("" if plain else r"\1", text or "")
    c = conf() if c is None else c
    parts = PART.findall(text or "")
    if not parts:
        return text
    if c.get("off"):
        return full(text)
    always = set(c.get("always") or [])
    h = hay(j)
    on, idx = [], []
    out_dir = os.path.join(data_dir, "run", "work-parts")
    for name, when, about, body in parts:
        try:
            hit = name in always or bool(re.search(when, h, re.I))
        except re.error:
            hit = True
        if hit:
            on.append(body.strip())
            continue
        path = os.path.join(out_dir, name + ".md")
        try:
            os.makedirs(out_dir, exist_ok=True)
            old = open(path, encoding="utf-8").read() if os.path.exists(path) else None
            if old != body:
                tmp = path + ".tmp"
                with open(tmp, "w", encoding="utf-8") as f:
                    f.write(body)
                os.replace(tmp, path)
        except OSError:
            on.append(body.strip())   # 파일로 못 두면 붙인다
            continue
        idx.append("- %s: `%s` 를 먼저 읽고 따른다." % (about.strip(), path))
    core = PART.sub("", text).rstrip()
    if on:
        core += "\n\n[이 일에 맞는 안내]\n" + "\n\n".join(on)
    if idx:
        core += "\n\n[필요할 때만 읽을 안내] 이 일이 아래에 해당할 때만 그 파일을 읽는다.\n" + "\n".join(idx)
    return core + "\n"
