"""답을 기다리는 동안 AI 가 하는 일을 알리는 한 줄(doing.py). 실제 받기와 답하기를 쓰고 AI 만 대역이다."""
import os
import time
from types import SimpleNamespace
from unittest.mock import patch

os.environ["PLOP_TALK_FRONT"] = "1"
from route_eval import build, worker_mod as wm
import dispatch
import doing
import server
from _tools import check

st, worker = build()
dispatch.ensure(st)
server.STORE = st
worker._history_text = lambda q: ""
worker._status_text = lambda: ""
worker._ready_plan = lambda: None
wm.linkmemo = None
wm.aboutme.context = lambda *a: ""
told = []
st.emitters.append(lambda event, data: told.append((time.time(), event, data)) if event in ("doing", "route") else None)


class Model:
    name, label, auth, type, nudge = "demo", "demo", "login", "cli", False
    script = ()

    def start(self, req):
        def events():
            for wait, ev in self.script:
                time.sleep(wait)
                yield ev
        return SimpleNamespace(events=events)


model = Model()
worker._choose = lambda *a, **k: ([(model, "")], [(model, "")], {})
worker._candidates = lambda *a, **k: ([(model, "")], [], [(model, "")])


def ask(text, *script):
    """→ (알린 글들, 그 사이의 때, 답 번호)"""
    told.clear()
    answer = "".join(ev["text"] for _, ev in script if ev["t"] == "delta")
    model.script = list(script) + [(0, {"t": "result", "ok": True, "text": answer, "usage": {}})]
    me = st.add_talk("me", text)
    reply = st.add_talk("hub", "", done=False)
    worker._talk(reply, text, "hub", False)
    lines = [(at, d) for at, event, d in told if event == "doing"]
    time.sleep(doing.HOLD + .1)
    check("답이 끝난 뒤에는 알리지 않는다", len(lines) == sum(e == "doing" for _, e, _ in told), told)
    check("모두 이 답의 소식이다", all(d["reply_id"] == reply for _, d in lines), lines)
    return [d["say"] for _, d in lines], [b[0] - a[0] for a, b in zip(lines, lines[1:])]


tool = lambda i, name, **ti: {"t": "tool", "id": i, "name": name, "input": ti}
back = lambda i: {"t": "tool_result", "id": i, "text": "", "is_error": False}
word = lambda text: {"t": "delta", "text": text}

print("1. 도구마다 알맞은 말")
for name, ti, say in [
    ("WebSearch", {"query": "내일 서울 날씨"}, "‘내일 서울 날씨’ 검색 중"),
    ("search_web", {"Query": "내일 서울 날씨"}, "‘내일 서울 날씨’ 검색 중"),
    ("WebSearch", {"query": "부산 내일 날씨 2026년 12월 26일"}, "‘부산 내일 날씨’ 검색 중"),
    ("WebSearch", {"query": "2026년 봄 전시"}, "‘2026년 봄 전시’ 검색 중"),
    ("web_search", {"query": None}, "인터넷 검색 중"),
    ("WebSearch", {"query": "site:kma.go.kr \"서울\" 이번 주말 미세먼지와 황사 예보 자세히"}, "‘서울 이번 주말 미세먼지와…’ 검색 중"),
    ("WebFetch", {"url": "https://www.kma.go.kr/a?b=1"}, "kma.go.kr 읽는 중"),
    ("Read", {"file_path": "/x/첨부/2026-01-02/101010-1.jpg"}, "사진 보는 중"),
    ("view_file", {"AbsolutePath": "/x/첨부/101010-1-영상기록.md"}, "영상 보는 중"),
    ("Read", {"file_path": "/x/여름 캠프 계획.pdf"}, "‘여름 캠프 계획’ 읽는 중"),
    ("Read", {"file_path": "/x/첨부/101010-1.pdf"}, "문서 읽는 중"),
    ("Read", {"file_path": "/x/a3f9.json"}, "파일 읽는 중"),
    ("Grep", {"pattern": "x"}, "파일 찾는 중"),
    ("mcp__claude_ai_Google_Calendar__list_events", {}, "캘린더 보는 중"),
]:
    got = doing.of_tool(name, ti)
    check(say, got and got[1] == say, got)
check("할 일 적기는 알리지 않는다", doing.of_tool("TodoWrite", {}) is None)
check("열쇠는 보이지 않는다", "sk-ant" not in doing.of_tool("WebSearch", {"query": "sk-ant-abcdefghijklmnop1234"})[1])

print("2. 그냥 답할 때")
says, _ = ask("커피 원두 어떻게 보관해", (.2, word("서늘한 곳에 두세요.")), (1.2, word(" 두 주 안에 드세요.")))
check("생각하고 답한다", says == ["생각하는 중", "답하는 중"], says)

print("3. 한꺼번에 여럿을 찾을 때")
says, gaps = ask("부산과 제주 날씨 견줘 줘", (0, word("찾아볼게요.")), (.1, tool("a", "WebSearch", query="부산 날씨")), (0, tool("b", "WebSearch", query="제주 날씨")),
                 (2, back("a")), (0, back("b")), (1.2, word("\n부산이 따뜻해요.")), (1.2, word(" 제주는 흐려요.")))
check("찾는 것마다 차례로 보인다", says[-4:] == ["‘부산 날씨’ 검색 중", "‘제주 날씨’ 검색 중", "내용 정리하는 중", "답하는 중"], says)
check("글이 너무 빨리 바뀌지 않는다", min(gaps) > doing.HOLD - .05, gaps)

print("4. 답이 먼저 나오면 밀린 것은 건너뛴다")
says, _ = ask("가까운 서점 찾아봐 줘", (0, tool("a", "WebSearch", query="서점 하나")), (0, tool("b", "WebSearch", query="서점 둘")), (0, back("a")), (0, back("b")), (.1, word("세 곳이 있어요.")), (2, word(" 모두 걸어갈 수 있어요.")))
check("곧장 답하는 중", says[-1] == "답하는 중" and "‘서점 둘’ 검색 중" not in says, says)

print("5. 넘길 때와 던진 주소")
worker._talk_split = lambda *a, **k: None
says, _ = ask("다음 주 화요일마다 알려 줘", (.1, word("[예약] 화요일마다 알리기")), (1, word("\n")))
check("예약하는 중", says == ["생각하는 중", "예약하는 중"], says)
says, _ = ask("https://www.example.com/a 이거 어때", (.1, word("좋아 보여요.")), (1, word(" 값도 알맞아요.")))
check("주소를 읽는 중", says[0] == "example.com 읽는 중", says)

print("6. 오래 생각할 때")
doing.THINK[1:] = [(1, "고민하는 중"), (2, "더 깊이 생각하는 중")]
says, _ = ask("이 문장 어때", (3.2, word("좋아요.")), (1, word(" 그대로 두세요.")))
check("깊어진다", says == ["생각하는 중", "고민하는 중", "더 깊이 생각하는 중", "답하는 중"], says)

print("7. 화면이 끊겼다 다시 이어질 때")
told.clear()
doing.AGAIN = .1
with doing.keep(st, 7, "photo", "그림 그리는 중"):
    time.sleep(.35)
n = len(told)
time.sleep(.25)
check("오래 하는 일은 하는 동안 되풀이해 알리고, 끝나면 그친다", 3 <= n <= 5 and len(told) == n and told[0][2]["say"] == "그림 그리는 중", told)


def opened():
    """화면이 이어져서 처음 받는 것."""
    got, none = [], lambda *a: None

    def write(b):
        if b == b":\n\n":   # 보낼 것이 없다: 화면을 닫는다
            raise BrokenPipeError
        got.append(b.decode())
    screen = SimpleNamespace(wfile=SimpleNamespace(write=write, flush=none), send_response=none, send_header=none, end_headers=none, _state_delivered=none)
    with patch.object(server, "full_state", dict), patch.object(server.feed.Feed, "get", lambda q, timeout, get=server.feed.Feed.get: get(q, 0)):
        server.H.r_events(screen, {})
    return got


server.push("route", '{"reply_id": 7, "to": "talk"}')
server.push("doing", "{}")
got = opened()
check("끊긴 사이에 알린 갈 곳을 상태 다음에 받는다", [x.split("\n")[0] for x in got] == ["event: state", "event: route"] and '"reply_id": 7' in got[1], got)
server.ROUTED[0] = (time.monotonic() - 61, server.ROUTED[0][1])
check("오래된 것은 보내지 않는다", len(opened()) == 1)
print("모두 통과")
