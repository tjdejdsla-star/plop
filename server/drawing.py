# -*- coding: utf-8 -*-
"""대화에서 부탁한 그림을 그 자리에서 한 장 그려 답에 붙인다 (drawing-1225).

- 대화 AI 가 답에 `[보여주기] 그리기: 제목 | 그릴 모습` 을 쓰면(prompts/talk_draw.md, mediaout.extract) worker 가 여기로 넘긴다.
  앞에 그린 그림을 고칠 때는 `[보여주기] 그리기: 제목 | 바꿀 것 | 앞 그림`. 어느 AI 가 답하든 그리는 것은 Gemini 다.
- 로그인한 구독으로만 그린다. API 열쇠로 부르는 계정은 그림마다 돈이 드니 쓰지 않는다.
- 그림 한도는 글 한도와 따로이고 미리 볼 길이 없다. 닿으면 안내에 적힌 풀리는 때를 적어 두고, 그때까지는 대화 AI 가 그렇게 알린다.
- 한 장에 15초에서 40초. 끄기 `talk_draw: false`.
"""
import os, re, shutil, time, unicodedata

import config, engines, oops, route
from engines.base import LIMIT_PAT, LOGIN_PAT, Req, reset_in

LONGEST = 110          # 다시 해 보는 것까지 모두 합쳐 기다리는 초
AGAIN = (2, 6)         # 그리는 곳이 잠깐 붐빌 때 쉬었다 다시 해 보는 초
REST = 900             # 언제 풀리는지 모르는 한도
_BUSY = re.compile(r"\b50[0234]\b|no capacity|unavailable|overloaded|deadline exceeded", re.I)
_NO = re.compile(r"safety|policy|policies|prohibited|blocked|violat|not allowed", re.I)
_PIC = (".jpg", ".jpeg", ".png", ".webp")


def who(store, cool=None):
    """그림을 그릴 수 있는 AI → (엔진, 0). 그림 한도로 쉬는 중이면 (None, 풀리는 때). 그릴 AI 가 없으면 (None, 0)."""
    if config.get().get("talk_draw") is False:
        return None, 0
    now, back = time.time(), []
    rest = store.get("draw_rest") or {}
    for name in engines.confs():
        with oops.quiet():
            eng = engines.get(name)
            if not eng or not getattr(eng, "draws", None) or not eng.draws() or not eng.available() or (cool or {}).get(name, 0) > now:
                continue
            if rest.get(name, 0) <= now:
                return eng, 0
            back.append(rest[name])
    return None, min(back, default=0)


def when(until):
    """"오늘 오후 4시쯤", "12월 29일 오전 3시쯤". 한 시간 안이면 "잠시 뒤에"."""
    if until - time.time() < 3600:
        return "잠시 뒤에"
    t = time.localtime(until + 1800)   # 가까운 시로
    day = "오늘" if t[:3] == time.localtime()[:3] else "%d월 %d일" % (t.tm_mon, t.tm_mday)
    return "%s %s %d시쯤" % (day, "오전" if t.tm_hour < 12 else "오후", t.tm_hour % 12 or 12)


def full(until):
    return "그림을 그릴 수 있는 한도를 다 썼어요. %s 다시 그릴 수 있어요." % when(until)


def aid(store, cool=None):
    """대화 지시문에 붙일 글: 그리는 법, 한도로 쉬면 그 사정, 그릴 AI 가 없으면 ""."""
    eng, until = who(store, cool)
    if eng:
        from worker import read_prompt
        return "\n\n" + read_prompt("talk_draw.md").strip()
    return "\n\n[그림]\n그림을 새로 그리거나 고쳐 달라는 말은 넘기지 말고 이렇게 알린다: %s" % full(until) if until else ""


def draw(store, eng, title, look, folder, base=""):
    """한 장을 그린다 → (media_files 에 넣을 것, ""). 못 그렸으면 (None, 사용자에게 할 말)."""
    end, said = time.time() + LONGEST, ""
    text = look if not base else "%s\n\n바탕 그림(ImagePaths): %s\n말하지 않은 것은 바탕 그림 그대로 둔다." % (look, base)
    for wait in (0,) + AGAIN:
        time.sleep(wait)
        left = end - time.time()
        if left < 15:
            break
        got, said = _once(eng, text, left)
        if got:
            return _keep(got, title, folder), ""
        if not _BUSY.search(said) or LIMIT_PAT.search(said) and reset_in(said):
            break
    if time.time() >= end - 1:
        return None, "그림이 너무 오래 걸려 멈췄어요. 잠시 뒤 다시 부탁해 주세요."
    if _BUSY.search(said) and not reset_in(said):
        return None, "그림 그리는 곳이 지금 붐벼서 그리지 못했어요. 잠시 뒤 다시 부탁해 주세요."
    if LIMIT_PAT.search(said):
        until = time.time() + (reset_in(said) or REST)
        store.set("draw_rest", dict(store.get("draw_rest") or {}, **{eng.name: until}))
        return None, full(until)
    if LOGIN_PAT.search(said):
        return None, "%s 로그인이 풀려 그리지 못했어요. %s" % (eng.label, eng.login_hint)
    if _NO.search(said):
        return None, "그림 AI 가 이 모습은 그리지 않아요. 모습을 바꿔 말하면 다시 그릴게요."
    return None, "그림을 그리지 못했어요. 잠시 뒤 다시 부탁해 주세요."


def _once(eng, text, limit):
    """한 번 부른다 → (그림 파일, "") 또는 ("", 오류 글). 그림이 나오면 맺는말은 기다리지 않는다."""
    run = eng.start(Req("plan", text, model=route.small_model(eng), cwd=config.HERE, tools="draw", timeout=int(limit)))
    if run is None:
        return "", "no agent"
    room, said, began = "", "", time.time()
    try:
        for ev in run.events():
            if ev["t"] == "session":
                room = eng.brain(ev["id"])
            elif ev["t"] == "tool_result" and ev["is_error"]:
                said = ev["text"]
                break
            elif ev["t"] == "tool_result":
                for _ in range(20):   # 알림이 파일보다 조금 먼저 올 때가 있다
                    got = _newest(room, began)
                    if got:
                        return got, ""
                    time.sleep(0.2)
            elif ev["t"] == "result":
                said = "%s %s" % (ev.get("text") or "", ev.get("stderr") or "")
    finally:
        run.kill()
    return "", said


def _newest(room, since):
    try:
        found = [e for e in os.scandir(room) if e.is_file(follow_symlinks=False) and e.name.lower().endswith(_PIC) and e.stat().st_size and e.stat().st_mtime >= since - 1]
    except OSError:
        return ""
    return max(found, key=lambda e: e.stat().st_mtime).path if found else ""


def _keep(path, title, folder):
    """AI 의 임시 자리에서 작업실로 옮겨 둔다. 이름만 보고 알아볼 수 있게."""
    os.makedirs(folder, exist_ok=True)
    stem = re.sub(r"[^\w가-힣]+", "-", unicodedata.normalize("NFC", title)).strip("-")[:30] or "그림"
    ext, n = os.path.splitext(path)[1].lower(), 0
    while True:
        out = os.path.join(folder, "%s-%s%s%s" % (stem, time.strftime("%m%d-%H%M"), "-%d" % n if n else "", ext))
        try:
            with open(out, "xb") as f, open(path, "rb") as src:
                shutil.copyfileobj(src, f)
            break
        except FileExistsError:
            n += 1
    return {"path": os.path.realpath(out), "kind": "image", "name": os.path.basename(out), "caption": title[:60]}
