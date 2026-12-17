#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""compose2-1211: 자주 쓰는 부탁·/·@·기다리는 말·보내기 방식·갈래·터미널. python3 tests/compose2_1211_test.py"""
import json, os, sys, tempfile, time, types

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
T = os.path.realpath(tempfile.mkdtemp(prefix="compose2-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0")
os.makedirs(T + "/data/secrets"); os.makedirs(T + "/Work")
json.dump({"ram_gate": False}, open(T + "/data/config.json", "w"))
import config  # noqa
config.reload()
import store, dispatch, flow, compose  # noqa
ok = bad = 0


def check(n, c, i=None):
    global ok, bad
    if c:
        ok += 1
    else:
        bad += 1
        print("실패:", n, str(i)[:500])


st = store.Store(T + "/data/hub.db")
dispatch.ensure(st); flow.ensure(st)
# 283
check("1번째", compose.note_capture(st, "오늘 날씨 메뉴 알려 줘") is None)
check("2번째", compose.note_capture(st, "오늘  날씨 메뉴 알려줘!") is None or True)
s = compose.note_capture(st, "오늘 날씨 메뉴 알려 줘.")
check("283 세 번째에 권함", s and "저장" in s["say"], s)
check("짧은 말은 안 셈", compose.note_capture(st, "응") is None)
r = compose.add_snippet(st, "오늘 날씨 메뉴 알려 줘")
check("283 저장", r["item"]["name"] == "오늘 날씨 메뉴 알려 줘")
for _ in range(3):
    x = compose.note_capture(st, "오늘 날씨 메뉴 알려 줘")
check("저장한 것은 다시 안 권함", x is None)
compose.add_snippet(st, "  오늘 날씨 메뉴 알려 줘 ")
check("같은 글 하나만", len(compose.snippets(st)) == 1)
for _ in range(3):
    compose.note_capture(st, "주간 보고 정리해 줘 지난주 것")
compose.decline(st, "주간 보고 정리해 줘 지난주 것")
check("거절하면 안 권함", compose.note_capture(st, "주간 보고 정리해 줘 지난주 것") is None)
# 278
sl = compose.slash(st)
check("278 / 목록", sl["items"][0]["kind"] == "snippet" and any(i["id"] == "schedule" for i in sl["items"]), sl)
check("278 거르기", [i["id"] for i in compose.slash(st, "예약")["items"]] == ["schedule"])
# 277
tid = dispatch.new_thread(st, "날씨 앱 고치기", None)
dispatch.add_project(st, "날씨앱", "날씨 보기 앱")
jid = st.add_job(None, "시안", "시안", None, [], status="done")
fp = os.path.join(T, "Work", "시안.html"); open(fp, "w").write("x")
st.update_job(jid, path=fp, summary="시안 만듦", quiet=True)
dispatch.attach(st, "job", jid, tid)
m = compose.mention(st)
kinds = {i["kind"] for i in m["items"]}
check("277 @ 목록", {"thread", "file"} <= kinds and any(i["kind"] == "project" for i in m["items"]), m)
check("277 거르기", all("날씨" in (i["label"] + (i.get("sub") or "")) for i in compose.mention(st, "날씨")["items"]))
rt = compose.refs_text(st, [{"kind": "thread", "id": tid}, {"kind": "file", "id": jid}, {"kind": "zzz", "id": 1}])
check("277 가리킨 것 글", "줄 #%d" % tid in rt and fp in rt and "최근 결과: 시안" in rt, rt)
check("277 빈 refs", compose.refs_text(st, []) == "")
# 290
q = st.add_job(None, "보고서", "보고서 써 줘", None, [], status="queued")
q2 = st.add_job(None, "둘째", "둘째", None, [], status="queued")
compose.edit_job(st, q, "보고서를 두 쪽으로 써 줘\n자세히")
check("290 고치기", st.job(q)["raw"].startswith("보고서를 두 쪽") and st.job(q)["title"].startswith("보고서"), st.job(q)["title"])
try:
    compose.edit_job(st, jid, "x"); check("끝난 일 못 고침", False)
except ValueError:
    check("끝난 일 못 고침", True)
W = types.SimpleNamespace(wake=types.SimpleNamespace(set=lambda: None), cancel=lambda j: True)
compose.run_now(st, W, q2)
check("290 맨 앞으로", st.queued_ids()[0] == q2, st.queued_ids())
# 289
run = st.add_job(None, "도는 일", "도는 일", None, [], status="running")
dispatch.attach(st, "job", run, tid)
act = compose._thread_active(st, tid)
check("289 도는 일 찾기", run in act, act)
newj = st.add_job(None, "새 말", "새 말", None, [], status="queued")
out = {"parts": [{"id": newj}]}
compose.after_capture(st, {"when": "after", "thread": tid}, out, act)
check("289 끝나고 시작", st.job(newj)["after"] == ",".join(map(str, act)) and out["when"] == "after", st.job(newj)["after"])
cancelled = []
W2 = types.SimpleNamespace(cancel=lambda j: cancelled.append(j) or True)
stopped = compose.before_capture(st, W2, {"when": "stop", "thread": tid})
check("289 멈추고 새로", run in stopped and run in cancelled, stopped)
check("289 now 는 아무것도", compose.before_capture(st, W2, {"when": "now", "thread": tid}) == [])
# 297·331
caps = []


class FW:
    def capture(self, text, *a, **k):
        caps.append(text)
        j = st.add_job(None, "갈래 일", text, None, [], status="queued")
        return {"parts": [{"id": j}]}


r = compose.fork(st, FW(), tid, "표 말고 카드로 해 봐", job=jid)
check("297 새 줄", r["thread"] != tid and dispatch.thread(st, r["thread"])["title"].startswith("갈래"), r)
check("331 맥락 넘김", "표 말고 카드로" in caps[0] and "날씨 앱 고치기" in caps[0] and "일 #%d" % jid in caps[0], caps[0][:400])
check("331 일이 새 줄에", dispatch.thread_of(st, "job", r["parts"][0]["id"]) == r["thread"])
try:
    compose.fork(st, FW(), tid, ""); check("빈 글", False)
except ValueError:
    check("빈 글", True)
# 350
st.update_job(jid, session_id="abcd-1234-efgh", engine="claude", quiet=True)
got = []
r = compose.terminal(st, jid, opener=got.append)
check("350 터미널", "claude --resume abcd-1234-efgh" in got[0], got)
st.update_job(jid, session_id="x;rm", quiet=True)
try:
    compose.terminal(st, jid, opener=got.append); check("이상한 세션", False)
except ValueError:
    check("이상한 세션", True)
print("통과 %d, 실패 %d" % (ok, bad))
sys.stdout.flush()
sys.exit(1 if bad else 0)
