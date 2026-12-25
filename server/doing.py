# -*- coding: utf-8 -*-
"""답을 기다리는 동안 AI 가 정말 하는 일을 화면에 한 줄로 알린다: 생각하는 중, '내일 서울 날씨' 검색 중, 사진 보는 중.

  event: doing {reply_id, do, say}
    say: 그대로 보일 글. 웹과 앱이 같은 말을 쓰도록 여기서만 짓는다.
    do:  think | web | page | file | photo | video | sound | find | link | run | sort | hand | write

저장하지 않고 흘려보낸다. 못 받은 화면은 저마다 "생각하는 중"을 보이고 있으면 된다.
글은 HOLD 초보다 빨리 바뀌지 않게 여기서 늦추니, 화면은 받는 대로 바꾸면 된다.
"""
import os
import re
import threading
import time
import unicodedata
from collections import deque
from contextlib import contextmanager

import connectors
import dropin
from store import scrub_trace

HOLD = 0.9    # 글 하나를 적어도 이만큼은 보인다
AGAIN = 2.5   # 한 가지를 오래 할 때 같은 글을 다시 알리는 사이
LINE = 28     # 찾는 말과 파일 이름의 너비 (한글 한 자가 2)
THINK = [(0, "생각하는 중"), (5, "고민하는 중"), (14, "더 깊이 생각하는 중")]
SORT, WRITE = ("sort", "내용 정리하는 중"), ("write", "답하는 중")
HAND = {"[예약]": "예약하는 중", "[적어 두기]": "적어 두는 중"}   # worker 의 넘김 표시. 나머지는 일로 간다

_SEARCH = {"websearch", "search_web", "web_search", "google_web_search"}
_PAGE = {"webfetch", "web_fetch", "fetch", "read_url_content", "open_page"}
_READ = {"read", "read_file", "view_file", "notebookread"}
_FIND = {"glob", "grep", "ls", "search", "find_by_name", "grep_search", "list_dir", "list_directory"}
_RUN = {"bash", "run_command", "command_execution", "execute", "shell", "exec"}
_PHOTO = {".jpg", ".jpeg", ".png", ".gif", ".webp", ".heic", ".heif", ".bmp", ".tif", ".tiff", ".svg"}
_VIDEO = {".mp4", ".mov", ".m4v", ".webm", ".mkv", ".avi"}
_SOUND = {".mp3", ".m4a", ".wav", ".aac", ".flac", ".ogg"}
_PAPER = {".pdf", ".hwp", ".hwpx", ".doc", ".docx", ".xls", ".xlsx", ".csv", ".ppt", ".pptx", ".pages", ".numbers", ".key", ".txt", ".md", ".html"}
_NOISE = re.compile(r"\b(?:site|inurl|intitle|filetype|after|before):\S*|[\"“”‘’]|\bOR\b|20\d\d년\s*\d{1,2}월(?:\s*\d{1,2}일)?|20\d\d([-./])\d{1,2}\1\d{1,2}")   # AI 가 찾는 말에 덧붙이는 기호와 오늘 날짜


def _short(text):
    """한 줄에 들어갈 만큼. 되도록 낱말이 끝나는 데서 자른다."""
    text, wide = " ".join(text.split()), 0
    for i, c in enumerate(text):
        wide += 2 if unicodedata.east_asian_width(c) in "WF" else 1
        if wide > LINE:
            cut = text[:i]
            return (cut[:cut.rfind(" ")] if cut.rfind(" ") > i // 2 else cut).rstrip(" ,.·") + "…"
    return text


def _given(ti, *names):
    low = {k.lower(): v for k, v in ti.items()}
    return next((v.strip() for v in map(low.get, names) if isinstance(v, str) and v.strip()), "")


def _file(path):
    stem, ext = os.path.splitext(os.path.basename(path))
    ext = ext.lower()
    if ext in _PHOTO:
        return "photo", "사진 보는 중"
    if ext in _VIDEO or stem.endswith("-영상기록"):
        return "video", "영상 보는 중"
    if ext in _SOUND:
        return "sound", "소리 듣는 중"
    # 첨부는 받은 때로, plop 과 AI 가 쓰는 파일은 저희끼리 아는 이름으로 되어 있다. 사람이 붙인 이름만 보인다
    if ext in _PAPER and re.search(r"[가-힣]{2}", stem):
        return "file", "‘%s’ 읽는 중" % _short(stem)
    return "file", "문서 읽는 중" if ext in _PAPER else "파일 읽는 중"


def of_tool(name, ti):
    """부른 도구 → (do, say). 사람에게 알릴 일이 아니면 None (AI 가 제 할 일을 적는 것 따위)."""
    name, ti = str(name or ""), ti if isinstance(ti, dict) else {}
    low = name.lower()
    if low in _SEARCH:
        words = _short(scrub_trace(_NOISE.sub(" ", _given(ti, "query", "q"))))
        return "web", "‘%s’ 검색 중" % words if words else "인터넷 검색 중"
    if low in _PAGE:
        host = re.match(r"(?:https?://)?(?:[^@/\s]+@)?(?:www\.)?([^/:\s?#]+\.[^/:\s?#]+)", _given(ti, "url", "uri"), re.I)
        return "page", "%s 읽는 중" % _short(host[1].lower()) if host else "웹 페이지 읽는 중"
    if low in _READ:
        return _file(_given(ti, "file_path", "path", "absolutepath", "notebook_path"))
    if low in _FIND:
        return "find", "파일 찾는 중"
    if low in _RUN:
        return "run", "컴퓨터에서 확인하는 중"
    kind = connectors.service_of(name) if low.startswith("mcp__") else None
    return ("link", "%s 보는 중" % connectors.KINDS[kind]["label"]) if kind else None


def first(q, again=False):
    """아직 아무 도구도 부르지 않았을 때의 글들: [(이만큼 이어지면, 이렇게)]."""
    if again:
        return [(0, "다시 찾아보는 중")]
    if dropin.has_video(q):
        return [(0, "영상 보는 중")]
    link = re.search(r"https?://\S+", q)
    return [(0, of_tool("WebFetch", {"url": link[0]})[1])] + THINK[1:] if link else THINK


def tell(store, reply, do, say):
    store.emit("doing", {"reply_id": reply, "do": do, "say": say})


@contextmanager
def keep(store, reply, do, say):
    """오래 걸리는 일을 하는 동안 같은 글을 되풀이해 알린다. 말풍선이 열리거나 화면이 다시 이어지면 앞서 보낸 글이 지워져 있다."""
    over = threading.Event()

    def again():
        tell(store, reply, do, say)
        while not over.wait(AGAIN):
            tell(store, reply, do, say)
    t = threading.Thread(target=again, daemon=True)
    t.start()
    try:
        yield
    finally:
        over.set()
        t.join()


class Doing:
    """답 하나를 만드는 동안의 하는 일. worker._talk_one 이 AI 의 소식을 watch 에 통과시키고, 글이 보이기 시작하면 write, 넘기기로 했으면 hand 를 부른다."""

    def __init__(self, store, reply, steps=THINK):
        self.store, self.reply, self.steps = store, reply, deque(steps)
        self.turn, self.next = threading.Condition(), deque(maxlen=3)   # 한꺼번에 여럿을 찾으면 차례로 보인다
        self.over, self.writing, self.last = False, False, None

    def watch(self, events):
        """소식을 그대로 흘려보내며 하는 일을 읽는다. 다 흘렀거나 받는 쪽이 멈추면 알리기도 끝난다."""
        threading.Thread(target=self._show, daemon=True).start()
        calls = set()
        try:
            for ev in events:
                if ev["t"] == "tool":
                    line = of_tool(ev.get("name"), ev.get("input"))
                    if line:
                        calls.add(ev.get("id"))
                        self._then(line)
                elif ev["t"] == "tool_result" and ev.get("id") in calls:
                    calls.discard(ev.get("id"))
                    if not calls:
                        self._then(SORT)
                elif ev["t"] == "delta" and self.last == SORT and self.writing:   # "찾아볼게요."라고 쓰고, 찾아보고, 이어 쓴다
                    self._only(WRITE)
                yield ev
        finally:
            with self.turn:
                self.over = True
                self.turn.notify()

    def write(self):
        self.writing = True
        self._only(WRITE)

    def hand(self, mark):
        self._only(("hand", HAND.get(mark, "맡길 일 정리하는 중")))

    def _then(self, line):
        with self.turn:
            if self.next and self.next[-1] in (SORT, WRITE):   # 정리하거나 답하려다 더 찾는다
                self.next.pop()
            self._add(line)

    def _only(self, line):
        with self.turn:
            self.next.clear()
            self._add(line)

    def _add(self, line):
        self.next.append(line)
        self.last = line
        self.turn.notify()

    def _show(self):
        shown, since = None, time.time()
        with self.turn:
            while not self.over:
                left = self.steps[0][0] - (time.time() - since) if self.steps else None
                if self.next:
                    line = self.next.popleft()
                    self.steps.clear()
                elif left is not None and left <= 0:
                    line = "think", self.steps.popleft()[1]
                else:
                    self.turn.wait(left)
                    continue
                if line != shown:
                    shown = line
                    tell(self.store, self.reply, *line)
                    self.turn.wait_for(lambda: self.over, HOLD)
