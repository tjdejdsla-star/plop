#!/usr/bin/env python3
"""결과 카드 하나(onecard-1223): 내 말 한 번과 결과 하나, 결과의 칸, 이어 맡기기, 먼저 나온 결과, 작업 기록, 여기로 되돌리기.
python3 tests/onecard_1223_test.py   (AI 는 fake_shop.py)"""
import os
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
from _shop import SAY, Shop  # noqa: E402
from _tools import Check, wait_for  # noqa: E402
import cardrole  # noqa: E402
import onecard  # noqa: E402

check = Check(stop=False)
kinds = lambda items: [(x["kind"], x.get("who") or x.get("round")) for x in items]
mine = lambda items: [x["text"] for x in items if x.get("who") == "me"]
results = lambda items: [x for x in items if x["kind"] == "result"]

print("[1] 보고 글을 화면 글로")
for raw, want in (("**요약:** 끝냈어요 · 못 한 것: 사진 · 원본에 합침(되돌리기 가능)", "끝냈어요"), ("**10월 매출**은 `412만` 원이에요.", "10월 매출은 412만 원이에요."),
                  ("처리함 · 원본에 합치지 않고 자리에 뒀어요", "처리함"), ("결과: 다 했어요", "다 했어요"), ("다음 주 일정: 화요일 두 시", "다음 주 일정: 화요일 두 시"), (None, "")):
    check(repr(raw), cardrole.said(raw) == want, cardrole.said(raw))
card = {"t": "새 책 소개", "head": "세 편을 썼어요.", "preview": ["새 책 소개", "요약: 세 편을 썼어요", "· 첫째 책은 바다 이야기예요."], "files": [{"name": "글.md", "url": "/a"}, {"name": "", "url": "/b"}]}
onecard.once(card)
check("제목과 결과를 되풀이한 줄, 이름 없는 파일은 뺌", card["preview"] == ["첫째 책은 바다 이야기예요."] and [f["url"] for f in card["files"]] == ["/a"], card)
note, page = {"name": "플롭-917-점검-작업기록.md", "url": "/n"}, {"name": "점검표.html", "url": "/p"}
for what, card, want in (("결과물이 따로 있으면 작업 기록 파일은 뺌", {"files": [note, page], "preview": ["무엇을 했는지 적은 줄이에요."]}, (["/p"], False)),
                         ("읽을 글이 화면에 있어도 뺌", {"files": [note], "show": [{"kind": "doc", "url": "/done/1/show/0/doc"}]}, ([], False)),
                         ("그것뿐이면 둠", {"files": [note], "preview": ["무엇을 했는지 적은 줄이에요."]}, (["/n"], True))):
    onecard.once(card)
    check(what, ([f["url"] for f in card.get("files") or []], "preview" in card) == want, card)
two = [{"kind": "result", "job": 1, "round": 1, "latest": False, "show": [{"url": "/a"}]}, {"who": "me"}, {"kind": "result", "job": 1, "round": 2, "latest": True, "show": [{"url": "/a"}, {"url": "/b"}]}]
check("같은 그림은 마지막 카드에만", [[x["url"] for x in it.get("show") or []] for it in onecard._last_only(two) if it.get("kind")] == [[], ["/a", "/b"]])
card, said, more = {"kind": "result", "job": 1}, {"kind": "answer", "ref": "ask:7"}, {"kind": "answer", "ref": "ask:8"}
for what, rows, want in (("올리기를 고른 뒤 더 낸 것이 없으면 결과가 그 말 아래에", [card, said, more, {"kind": "talk"}], [said, more, card, {"kind": "talk"}]),
                         ("이어서 하고 있으면 차례 그대로", [card, said, {"kind": "step", "job": 1}], None), ("다른 일의 결과면 차례 그대로", [{"kind": "result", "job": 2}, said], None)):
    got = onecard._below(list(rows), {"ask:7": 1, "ask:8": 1})
    check(what, got == (want or rows), got)

with Shop(SHOP_CHECK="4") as s:
    s.repo()
    print("[2] 내 말 하나에 결과 하나")
    j = s.put("매출")
    s.finished(j)
    tid = s.thread(j)
    items = s.items(tid)
    check("내 말과 결과뿐('~할게요' 없음)", kinds(items) == [("talk", "me"), ("result", 1)] and mine(items) == [SAY["매출"]], kinds(items))
    r = results(items)[-1]
    check("문장에 기호가 없음", r["head"] == "10월 매출은 412만 원으로 9월보다 18% 늘었어요.", r["head"])
    check("만든 화면과 파일", r["show"][0]["kind"] == "page" and r["files"][0]["name"] == "10월-매출-그래프.html", [r.get("show"), r.get("files")])
    check("다음 할 일 둘", [x["label"] for x in r["next"]] == ["9월과 견주기", "요일마다 이유 찾기"], r["next"])
    check("AI 바꿔 다시 하기는 … 안에", "AI 바꿔 다시 하기" in [x["label"] for x in r["more"]], r["more"])
    check("맨 아래 줄", r["foot"] == "1분 안쪽 · Claude", r["foot"])
    check("과정에 근거와 쓴 양", r["process"]["basis"] and r["process"]["used"]["tokens"] > 0, r["process"])
    check("과정에는 단계와 한 일만", r["process"]["phases"] and all(set(x) <= {"name", "done", "now", "desc", "time", "sec"} and x.get("time") != "1분 안쪽" for x in r["process"]["phases"]) and "time" not in r["process"]["used"], r["process"])
    base = "http://127.0.0.1:%d" % s.port
    page = urllib.request.urlopen(base + r["process"]["log"]["url"], timeout=10).read().decode()
    check("작업 기록은 읽는 화면", "<html" in page and "AI가 남긴 말" in page and "매출 표 31줄" in page, page[-600:])
    check("목록의 작은 글은 결과 한 줄", next(t for t in s.call("/threads")[1]["threads"] if t["id"] == tid)["sub"] == r["head"])
    check("옛 앱이 부르면 예전 모양", "cards" not in s.call("/threads/%d?steps=3&cards=2" % tid)[1])

    print("[3] 결과의 단추로 이어 맡김")
    s.call("/jobs/%d/followup" % j, {"text": r["next"][0]["text"]})
    check("하는 중에도 앞 결과와 내 말이 보임", wait_for(lambda: kinds(s.items(tid)) == [("talk", "me"), ("result", 1), ("talk", "me"), ("step", 2)], 6), kinds(s.items(tid)))
    s.finished(j)
    items = wait_for(lambda: (lambda xs: xs if len(results(xs)) == 2 else None)(s.items(tid)), 8) or s.items(tid)
    check("내 말마다 결과 하나", kinds(items) == [("talk", "me"), ("result", 1), ("talk", "me"), ("result", 2)] and mine(items)[1] == r["next"][0]["text"], [kinds(items), mine(items)])
    check("단추는 마지막 카드에만", "next" not in results(items)[0] and results(items)[1].get("next"), results(items))

    print("[4] 결과가 먼저, 확인은 그 뒤에")
    j = s.put("찬자리")
    s.running(j)
    tid = s.thread(j)
    first = wait_for(lambda: next((x for x in results(s.items(tid)) if x.get("checking")), None), 12)
    check("확인하는 동안 결과 문장과 '마지막 확인 중'", first and first["head"].startswith("이미 찬 자리를") and first["checking"] == "마지막 확인 중이에요", first)
    check("아직 원본에 들어갔는지·다음 할 일은 없음", first and not {"lines", "next", "more"} & set(first), first)
    s.finished(j)
    done = wait_for(lambda: next((x for x in results(s.items(tid)) if x.get("lines")), None), 8)
    check("끝나면 같은 자리에서 '원본에 들어갔어요'", done and "checking" not in done and done["lines"][0]["text"] == "원본에 들어갔어요" and len(results(s.items(tid))) == 1, done)
    s.call("/jobs/%d/followup" % j, {"text": "글씨도 조금 키워줘"})
    two = wait_for(lambda: (lambda r: r if len(r) == 2 and r[1].get("checking") else None)(results(s.items(tid))), 12)
    check("이어 시킨 말의 결과를 확인할 때 앞 결과 카드는 그대로", two and "checking" not in two[0] and two[1]["round"] == 2, two)
    s.finished(j)

    print("[5] 끝내지 못한 일")
    j = s.put("재고")
    s.finished(j)
    tid = s.thread(j)
    need = s.turn(tid)
    check("내 차례 카드가 떠 있으면 그것 하나만", not results(s.items(tid)), s.items(tid))
    s.press(need["close"])
    r = results(s.items(tid))
    check("닫으면 까닭과 '다시 하기'가 결과 자리에", len(r) == 1 and r[0]["failed"] and [x["label"] for x in r[0]["next"]] == ["다시 하기"], r)
    check("목록의 작은 글도 비지 않음", next(t for t in s.call("/threads")[1]["threads"] if t["id"] == tid)["sub"] == r[0]["head"])

    print("[6] 여기로 되돌리기")
    j = s.put("소개")
    s.running(j)
    tid = s.thread(j)
    first = s.items(tid)[0]
    check("일에만 적힌 내 말도 되돌릴 수 있음", first.get("from_job") == j or first.get("id"), first)
    res = s.call("/threads/%d/rewind" % tid, {"ask": j})[1]
    check("그 말을 돌려줌", res.get("text") == SAY["소개"], res)
    check("그 일까지 보관한 스레드로 옮기고 멈춤", s.thread(j) == res["old_thread"] and wait_for(lambda: s.job(j)["status"] == "canceled", 6), [s.thread(j), s.job(j)["status"], res])
    check("남은 스레드에는 돌아왔다는 말뿐", kinds(s.items(tid)) == [("talk", "plop")], kinds(s.items(tid)))
    check("보관한 스레드가 다시 나오지 않음", s.db("SELECT archived_at FROM threads WHERE id=?", res["old_thread"])[0][0], res)
    a, b = s.put("찬자리"), None
    s.finished(a)
    b = s.put("글씨")
    s.finished(b)
    tid = s.thread(a)
    s.db("UPDATE thread_items SET thread=? WHERE thread=?", tid, s.thread(b))
    back = wait_for(lambda: next((m for r in results(s.items(tid)) if r["job"] == a for m in r.get("more") or [] if m["id"] == "rewind"), None), 8)
    check("앱에 주는 주소에 물음표가 없음", "?" not in back["url"], back["url"])
    res = s.call(back["url"], {})[1]      # 깔려 있는 앱은 body 의 일 번호를 싣지 않는다
    check("앱에서 눌러도 그 결과까지만 남음", res.get("ok") and s.thread(a) == tid and s.thread(b) == res["old_thread"], res)

print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad or ""))
sys.exit(1 if check.bad else 0)
