# -*- coding: utf-8 -*-
"""'일로 맡기기' 단추를 언제 띄울까 (offer-1225).

사용자 2026-12-25: "일로 맡기기가 어떤 때에 뜰지 더 적절하게". 인사에도 뜨던 단추를, 바로 답했지만 맡아서 해 둘 일이 정말 남은 말에만 띄운다.

- 답이 끝난 뒤에 정한다. 말만 보아서는 모르고, 답으로 다 됐는지까지 보아야 안다. 답을 늦추지 않게 뒤에서 가벼운 모델에게 한 번만 묻는다(prompts/offer.md).
- 묻지도 않는 말: 물음과 인사, 답 하나로 끝나는 부탁(rules.by_reply), 이미 일·예약·메모·기억으로 간 말, 사진이나 파일을 보여 준 답, 사용자가 '물어보기'로 보낸 말.
- 띄울 말이면 대화 줄에 extra.offer = "task" 를 단다(event: talk 로도 간다). 그 사이 사용자가 다음 말을 했으면 달지 않는다.
- 물을 AI 가 없거나 답이 이상하면 띄우지 않는다. 끄기 `talk_offer: false`.
"""
import json, re, threading

import config, oops, rules

LONG = 1500   # 긴 답은 앞뒤만 보여 준다


def maybe(text):
    """맡길 일이 들었을 수도 있는 말인가(모델에게 물어볼 만한가)."""
    text = str(text or "").strip()
    return bool(text) and not all(rules.just_talk(p) or rules.by_reply(p) for p in rules.split(text)[:8])


def ask(worker, q, answer):
    """가벼운 모델에게 묻는다 → 띄울까."""
    from worker import read_prompt
    cut = answer if len(answer) <= LONG else answer[:LONG // 2] + "\n…\n" + answer[-LONG // 2:]
    said = "%s\n\n사용자의 말:\n<<<\n%s\n>>>\n\nplop 의 답:\n<<<\n%s\n>>>" % (read_prompt("offer.md"), q[:LONG], cut)
    for eng, model in worker.small("talk")[:2]:
        res = worker.ask_once(eng, model, said, "offer", 40)
        if res.get("ok"):
            return bool(re.search(r"판정\W*네(?![가-힣])", res.get("text") or ""))
    return False


def after(worker, reply, q, answer):
    """답이 끝난 뒤 worker 가 부른다. 기다리지 않는다."""
    if config.get().get("talk_offer") is False or not maybe(q):
        return None
    t = threading.Thread(target=_look, args=(worker, reply, q, answer), daemon=True)
    t.start()
    return t


def _look(worker, reply, q, answer):
    with oops.quiet():
        if not ask(worker, q, answer):
            return
        st = worker.store
        row = st.q("SELECT text, extra, failed FROM talk WHERE id=?", (reply,))
        if not row or row[0]["failed"] or st.q("SELECT 1 FROM talk WHERE id>? AND role='me' LIMIT 1", (reply,)):
            return
        extra = json.loads(row[0]["extra"] or "{}")
        if extra.get("moved") or extra.get("then"):
            return
        st.set_talk(reply, row[0]["text"], done=True, extra=dict(extra, offer="task"))
