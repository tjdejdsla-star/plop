"""대화로 끝나는 부탁(이야기, 찾아보기, 사진 구하기). 실제 받기·답 저장·미디어 전달을 쓰고 AI와 인터넷만 대역으로 바꾼다."""
import json
import os
from types import SimpleNamespace
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit

os.environ["PLOP_TALK_FRONT"] = "1"   # 받은 말은 AI 가 읽고 정한다
from route_eval import build, worker_mod as wm
import dispatch
import mediaout
import server
import webphotos

st, worker = build()
dispatch.ensure(st)
server.STORE = st
mediaout.install(server)
events, requests, queries = [], [], []
st.emitters.append(lambda event, data: events.append(data) if event == "talk" else None)
worker._history_text = lambda q: ""
worker._status_text = lambda: ""
wm.linkmemo = None
wm.aboutme.context = lambda *a: ""


class Model:
    name, label, auth, type, nudge = "demo", "demo", "login", "cli", False
    answer = ""

    def start(self, req):
        requests.append(req)
        return SimpleNamespace(events=lambda: iter([
            {"t": "delta", "text": self.answer},
            {"t": "result", "ok": True, "text": self.answer, "usage": {}}
        ]))


model = Model()
worker._choose = lambda *a, **k: ([(model, "")], [(model, "")], {})
worker._candidates = lambda *a, **k: ([(model, "")], [], [(model, "")])
worker._ready_plan = lambda: None


def ask(text, answer):
    model.answer = answer
    out = worker.capture(text, "hub")
    assert not out["parts"] and out["route"]["to"] == "pending", (text, out)   # 어디로 갈지는 답하는 AI 가 정한다
    worker._talk(*worker.talk_q.get_nowait())
    reply = st.talk_list(1)[0]
    assert reply["id"] == out["talk"]["reply_id"] and reply["done"] and not reply.get("failed"), reply
    assert not any(mark in reply["text"] for mark in wm.MARKS + ("[보여주기]",))
    assert not st.q("SELECT id FROM jobs")
    return reply


for phrase in ("안녕", "재밌는 얘기 해줘", "나 오늘 좀 지쳤어. 한마디만 위로해줘", "나랑 수다 좀 떨어줘"):
    assert ask(phrase, "오늘은 좀 어땠어요?")["text"] == "오늘은 좀 어땠어요?"
print("  통과  인사와 이야기·위로·수다는 대화로")

answer = "정문은 동쪽에 있어요. [안내](https://example.org/map)"
for phrase in ("미술관 입구 검색해줘", "개장일 검색해 줘", "사진 편집 방법 검색해줘"):
    assert ask(phrase, answer)["text"] == answer
rule = requests[-1].system
assert "지금 찾아서 답한다" in rule and "근거 문서의 링크" in rule
print("  통과  찾아보는 말은 그 자리에서 답과 출처로, 일 목록에 올리지 않음")


def read(url, limit, timeout):
    if url.startswith("https://search.daum.net/search?"):
        queries.append(parse_qs(urlsplit(url).query)["q"][0])
        return "".join('ndid64:1,url:%s,docurl:"https://example.org/%d",thumbnail:' %
                       (json.dumps(u), n) for n, u in enumerate([
                           "http://localhost/never", "https://search1.kakaocdn.net/argon/320x320/bad",
                           *("https://search1.%scdn.net/argon/320x320/%s" % (("kakao", "daum")[x > "a"], x) for x in "aabc")])).encode()
    assert url.startswith(("https://search1.kakaocdn.net/argon/", "https://search1.daumcdn.net/argon/"))
    if url.endswith("bad"):
        return b"<html>unavailable</html>"
    return b"\xff\xd8\xff" + url[-1:].encode() * 128 + b"\xff\xd9"


with patch.object(webphotos, "_read", read):
    for phrase in ("가나디 사진 찾아줘", "인터넷에서 찾아서 보여달라고", "사진좀 가져오라고"):
        r = ask(phrase, "찾아볼게요.\n[보여주기] 웹 사진: 가나디 | 2")
        assert queries[-1] == "가나디" and len(r["media"]) == 2 and r["text"].count("출처") == 2
        assert "할게요" not in r["text"] and "볼게요" not in r["text"], r["text"]   # 찾은 것이 곧바로 보인다
        assert events[-1]["media"] == r["media"] and "media_files" not in str(r)
        for i, m in enumerate(r["media"]):
            assert m["url"] == "/talk/%s/media/%s" % (r["id"], i)
            assert mediaout._talk_media_file(st, server.H, r["id"], i)[1] == "image"
    print("  통과  사진 두 장과 출처를 답 아래에, 작업 카드 없음. 앞에서 말한 이름도 알아듣는다")
    r = ask("웹에서 모네 수련 사진 한 장만 보여줘", "[보여주기] 웹 사진: 모네 수련 | 1")
    assert queries[-1] == "모네 수련" and len(r["media"]) == 1
    thread = dispatch.new_thread(st, "별도 대화")
    dispatch.attach(st, "talk", r["id"], thread)
    assert dispatch.thread_items(st, thread)[-1]["media"] == r["media"]
    n = len(queries)
    ask("그 사람 사진 보여줘", "[보여주기] 웹 사진: 홍길동 | 2")   # 기억이나 파일에서 온 이름은 인터넷으로 나가지 않는다
    assert len(queries) == n
    ask("모네 그림도 보여줘", "[보여주기] 웹 사진: 홍길동 모네 | 2")   # 사용자가 말한 낱말만
    assert queries[-1] == "모네"
    print("  통과  장수·스레드·인터넷에 보내는 낱말")

with patch.object(webphotos, "_read", side_effect=TimeoutError):
    r = ask("고양이 사진 보여줘", "[보여주기] 웹 사진: 고양이 | 2")
    assert "불러오지 못했어요" in r["text"] and "이미지 검색 결과" in r["text"] and not r.get("media")
print("  통과  실패하면 검색 링크만 제공")

model.answer = "[일로 넘김] 사진 구하기를 대화에서 바로 되게 고치기\n바로 되게 고칠게요."
out = worker.capture("이런 일상 대화나 사진 구하기 검색등도 자연스럽게 되도록 해줘", "hub")
worker._talk(*worker.talk_q.get_nowait())
job = st.q("SELECT raw FROM jobs")
assert len(job) == 1 and job[0]["raw"].startswith("사진 구하기를"), [dict(j) for j in job]
assert worker.capture("가나디 사진 보여줘", "hub", mode="task")["parts"]
print("  통과  기능을 고쳐 달라는 말과 직접 맡긴 말은 일로")
print("6개 모두 통과")
