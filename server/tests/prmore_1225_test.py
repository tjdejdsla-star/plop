#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""improve2-1225 PR 을 plop 안에서 끝내기(prmore.py)와 바뀐 것 설명·메모(diffx.py).  python3 tests/prmore_1225_test.py
지어낸 책방과 가짜 gh 만 쓴다. 밖으로 아무것도 보내지 않는다."""
import json
import os
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
import diffx  # noqa: E402
import prmore  # noqa: E402
from _shop import Shop  # noqa: E402
from _tools import Check, wait_for  # noqa: E402

check = Check(stop=False)
FAIL = [{"name": "build", "status": "COMPLETED", "conclusion": "FAILURE"}, {"name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS"}]
PASS = [{"name": n, "status": "COMPLETED", "conclusion": "SUCCESS"} for n in ("build", "lint", "test")]


def said():
    v = {"state": "open", "checks": "pass", "count": {"pass": 3, "talk": 1}, "back": False}
    check("검사와 댓글 한 줄", prmore.told(v) == "검사 3개 통과 · 댓글 1개", prmore.told(v))
    check("도는 중", prmore.told(dict(v, checks="running", count={"running": 2})) == "검사 2개 도는 중")
    check("합친 것", prmore.say(dict(v, state="merged")) == ("in", "GitHub에서 PR을 합쳤어요"))
    text, each = diffx._split("눌러도 알려 줘요.\n[파일마다]\n- `reserve.js` | 찬 자리면 알려 줘요\n없는.js | 지어낸 것", {"reserve.js"})
    check("파일마다 한 줄은 바뀐 파일만", text == "눌러도 알려 줘요." and each == {"reserve.js": "찬 자리면 알려 줘요"}, each)


def main():
    said()
    with Shop(PLOP_GITPR_TICK="1") as s:
        def gh(**kw):
            json.dump(kw, open(s.dir + "/ghdata/state.json", "w"))

        def calls():
            return [json.loads(x) for x in open(s.dir + "/ghdata/calls.jsonl")]

        def card():
            return s.job(j, "?cards=3").get("card") or {}

        def pr():
            return s.call("/site/%d/pr" % j)[1]["prs"][0]

        def line():
            return next((x for x in card().get("lines") or [] if x["id"] == "pr"), None)
        s.repo()
        s.call("/firstrun", {"done": True})
        j = s.put("찬자리")
        s.finished(j)
        make = wait_for(lambda: next((b for b in card().get("more") or [] if b["id"] == "x_pr"), None), 15)
        check("바뀐 파일은 한 줄로", [x.get("note") or x["text"] for x in card()["lines"] if x.get("open") == "changes"] == ["바뀐 파일 2개"], card().get("lines"))
        check("changes 는 앱이 목록으로 읽는 칸", isinstance(card().get("changes") or [], list), card().get("changes"))
        check("PR 만들기 단추", make and make["url"] == "/site/%d/pr" % j, card())
        check("PR 이 없으면 줄도 없음", line() is None)
        check("PR 없는 일은 404", s.call("/site/%d/pr/auto" % j, {"merge": True})[0] == 404)
        check("PR 만들기", s.call(make["url"], make["body"])[0] == 200)
        gh(checks=PASS)
        v = pr()
        check("PR 의 모습", v["title"] and v["say"] == "검사 3개 통과 · 댓글 1개" and v["auto"] == {"merge": False, "fix": False} and len(v["jobs"]) == 3 and v["behind"] is False, v)
        check("카드의 PR 한 줄", line() and (line()["note"], line()["open"], line()["line"]) == ("#7", "pr", "") and not line()["acts"], line())
        check("PR 이 있으면 만들기 단추는 없음", all(b["id"] != "x_pr" for b in card().get("more") or []))
        t = s.thread(j)
        check("스레드 줄의 PR", next(x for x in s.call("/threads")[1]["threads"] if x["id"] == t).get("pr") == {"number": 7, "state": "open", "checks": "pass"})
        n = len([c for c in calls() if c[:2] == ["pr", "create"]])
        check("두 번 만들지 않음", s.call(make["url"], make["body"])[1].get("made") is False and len([c for c in calls() if c[:2] == ["pr", "create"]]) == n)

        gh(checks=FAIL, head="f" * 12)
        check("실패", pr()["checks"] == "fail" and line()["state"] == "held" and line()["acts"][0]["id"] == "fix", line())
        why = s.call("/site/%d/pr/why" % j)[1]["items"]
        check("실패한 까닭 한 줄", why and why[0]["why"], why)
        check("까닭이 카드 줄에도", why[0]["why"] in line()["line"], line())

        c = s.call("/site/%d/pr/comments" % j)[1]["comments"]
        check("댓글마다 번호", all(x["id"] for x in c) and any(x["id"] == "line:31" for x in c), c)
        check("모르는 댓글은 404", s.call("/site/%d/pr/take" % j, {"ids": ["x"]})[0] == 404)
        code, got = s.call("/site/%d/pr/take" % j, {"ids": ["line:31"]})
        check("댓글 반영하기", code == 200 and got["say"] == "댓글을 반영하고 있어요", got)
        wait_for(lambda: s.job(j)["status"] in ("done", "failed"), 40)
        c = s.call("/site/%d/pr/comments" % j)[1]["comments"]
        check("반영한 댓글 표시", [bool(x.get("taken")) for x in c if x["id"] == "line:31"] == [True])
        check("GitHub 에 답하지 않음", not any(c[:2] == ["pr", "comment"] or "-f" in c for c in calls()))

        check("켜 둘 것이 없으면 400", s.call("/site/%d/pr/auto" % j, {})[0] == 400)
        s.call("/site/%d/pr/auto" % j, {"merge": True})
        check("통과하면 합치기 켬", pr()["auto"] == {"merge": True, "fix": False})
        s.call("/site/%d/pr" % j, {"confirm": True})     # 그 사이 고친 것을 올린다
        gh(checks=PASS, head="a" * 12)
        check("통과하면 저절로 합침", wait_for(lambda: any(c[:2] == ["pr", "merge"] for c in calls()), 15))
        gh(checks=PASS, state="MERGED", head="a" * 12)
        check("합쳤다는 줄", wait_for(lambda: (line() or {}).get("text") == "GitHub에서 PR을 합쳤어요", 10), line())
        check("되돌리기는 물어야 함", s.call("/site/%d/pr/revert" % j, {})[0] == 400)
        num = pr()["number"]
        acts = lambda: [c for c in calls() if c[:2] == ["pr", "merge"] or "graphql" in c]
        for act in ("merge", "revert"):
            before = acts()
            check("다른 번호면 막음 " + act, s.call("/site/%d/pr/%s" % (j, act), {"confirm": True, "number": num + 1})[0] == 409 and acts() == before)
        code, got = s.call("/site/%d/pr/revert" % j, {"confirm": True, "number": num})
        check("되돌리기", code == 200 and got["merged"] and got["number"] == 8, got)
        check("되돌렸다는 줄", line()["text"] == "GitHub에서 되돌렸어요", line())
        check("두 번은 못 되돌림", s.call("/site/%d/pr/revert" % j, {"confirm": True})[0] == 409)

        s.call("/jobs/%d/notes" % j, {"at": {"kind": "line", "path": "a", "line": 1}, "say": "하나"})
        s.call("/jobs/%d/notes" % j, {"at": {"kind": "line", "path": "a", "line": 2}, "say": "둘"})
        urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:%d/jobs/%d/notes?id=1" % (s.port, j), method="DELETE", data=b"{}", headers={"Content-Type": "application/json"})).read()
        check("메모 하나만 지우기", [x["say"] for x in s.call("/jobs/%d/notes" % j)[1]["notes"]] == ["둘"])
        check("저장소 목록", s.call("/gh?repos=1")[1].get("repos") == [{"repo": "me/bookshop", "name": "bookshop"}], s.call("/gh?repos=1"))
        gh(issues=["https://github.com/me/bookshop/issues/3", "https://github.com/me/bookshop/pull/5"])
        check("고를 이슈와 PR", [(x["number"], x["kind"]) for x in s.call("/links/pick")[1]["items"]] == [(3, "issue"), (5, "pr")])


main()
print("\n%s  (실패 %d)" % ("모두 통과" if not check.bad else "실패: " + ", ".join(check.bad), len(check.bad)))
sys.exit(1 if check.bad else 0)
