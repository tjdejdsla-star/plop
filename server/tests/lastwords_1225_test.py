# -*- coding: utf-8 -*-
"""마지막 카드의 쉬운 말. 명령은 글로만 읽고 아무것도 실행하지 않는다. python3 tests/lastwords_1225_test.py [show]"""
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import lastwords as w
import plainask

D = os.path.join(os.path.realpath(tempfile.mkdtemp()), "책방")
os.makedirs(D)
for a in (["init", "-q"], ["remote", "add", "origin", "https://github.com/me/bookshop.git"]):
    subprocess.run(["git", *a], cwd=D, capture_output=True)


def it(n, cmd=None, cat="send", tool="Bash", ti=None, **k):
    ti = ti or {"command": cmd}
    p = plainask.make(tool, ti, cat, D) or {"text": "이 명령을 실행해도 될까요?", "line": ""}
    return dict({"id": "a%d" % n, "job": 1, "tool": tool, "input": ti, "cwd": D, "title": plainask.noun(p["text"]).rstrip("?"), "line": p["line"],
                 "detail": p["line"] + "\n" + (cmd or "\n".join("%s: %s" % kv for kv in ti.items())), "redo": "", "grave": cat == "delete", "out": cat in ("send", "outbox")}, **k)


SITE = {"job": 1, "name": "책방", "origin": D, "dir": "", "branch": "b", "base": "main", "tip": "x", "files": ["style.css"], "n": 1, "bad": ""}
IN = "cd %s && " % D
EX = {
    "넣기만": {"sites": [SITE]},
    "올리기 둘": {"sites": [SITE], "items": [it(1, IN + "sh prep.sh && git push origin main:one"), it(2, IN + "git push origin main:two")]},
    "지우기": {"sites": [SITE], "items": [it(1, IN + "rm -rf old/2019-목록.txt old/2020-목록.txt", "delete")]},
    "메일": {"items": [it(1, None, "outbox", "mcp__gmail__send_message", {"to": ["kim@example.com"], "cc": ["lee@example.com"], "subject": "독서 모임 안내", "body": "안녕하세요.\n이번 주 금요일에 만나요."})]},
    "직접 로그인": {"sites": [SITE], "hand": ["developer.apple.com 에 로그인하기"]},
    "풀지 못한 명령": {"sites": [SITE], "items": [it(1, IN + "for f in *.zip; do scp \"$f\" web@example.com:/srv/books/; done"), it(2, IN + "python3 - <<'X'\nprint('책 목록 고치기')\nX", "unclear")]},
    "운영": {"items": [it(1, "ssh me@srv 'systemctl restart web'", "servers")]},
    "설정": {"items": [it(1, "defaults write com.a b 1", "system")]},
    "덮어쓰기": {"items": [it(1, "git push --force origin main")]},
    "정한 대로": {"holds": [{"id": "h1", "q": "옛 자료를 지울까요?", "pick": "남겨 두기", "does": "그대로 둬요."}]},
    "직접 메일": {"items": [dict(it(1, None, "outbox", "플롭 직접 전송", {"what": "보내는 계정  a@example.com\n받는 사람  kim@example.com\n제목  안내\n\n본문"}), title="메일 보내기")]},
}


def made(name):
    rec = EX[name]
    r = w.rows(rec)
    return r, w.card(rec, r, [], rec.get("hand", []))


def main():
    if sys.argv[1:] == ["show"]:
        for n in EX:
            r, c = made(n)
            print("##", n, "|", c["ask"], "|", c["yes"], "/", c["no"], "| only", c["only"], "| full", c["full"], "|", c["say"], "\n  ", c["line"], "\n" + c["detail"])
        return
    c = {n: made(n)[1] for n in EX}
    assert [c[n]["yes"] for n in ("넣기만", "올리기 둘", "지우기", "메일", "풀지 못한 명령", "직접 메일")] == ["넣기", "올리기", "지우기", "보내기", "실행하기", "보내기"]
    assert c["올리기 둘"]["ask"] == "고친 책방을 GitHub에 올릴까요?" and "me/bookshop" in c["올리기 둘"]["line"] and "main의 내용이 가지 one, two 쪽으로 가요." in c["올리기 둘"]["line"] and "prep.sh" in c["올리기 둘"]["line"]
    assert all(x in c["지우기"]["line"] for x in ("old/2019-목록.txt", "old/2020-목록.txt", "되돌릴 수 없어요"))
    assert all(x in c["메일"]["line"] for x in ("kim@example.com", "lee@example.com", "독서 모임 안내"))   # 함께 받는 사람도 숨기지 않는다
    assert all("example.com" not in x["ask"] + x["say"] and "모임" not in x["ask"] + x["say"] and "목록" not in x["ask"] + x["say"] for x in c.values())   # 알림에 나가는 글
    assert all("&&" not in x["line"] and "git " not in x["line"] and D not in x["line"] and "하기" != x["yes"] for x in c.values())
    assert c["풀지 못한 명령"]["full"] is False and w.SEE in c["풀지 못한 명령"]["line"] and c["덮어쓰기"]["line"].count("사라져요") == 1
    assert c["올리기 둘"]["only"] == ["a1", "a2"] and not c["넣기만"]["only"] and not c["메일"]["only"]
    assert all(x["input"]["command"].split(" && ")[-1] in c[n]["detail"] for n in EX for x in EX[n].get("items", []) if x["tool"] == "Bash")   # 펼치면 명령이 그대로
    # 셸이 다르게 읽을 수 있거나 모르는 것이 하나라도 있으면 풀어 쓰지 않는다
    for bad in ("git push origin main; sh a.sh", "git push origin main & sh a.sh", "git push --all origin", "git push origin main | cat", "rm -rf old/*", "rm -rf $X", "rm -rf ~/x",
                "git push --tags origin main", "git push origin :main", "sh -c 'git push origin main'", "A=1 git push origin main", "git push origin main\nsh a.sh", "sh a.sh > b && rm c", "sudo rm a", "git push nowhere main", "rm -rf a '&&' sh b", "rm \"a && b\"", ""):
        assert w.read(it(1, IN + bad)) is None, bad
    assert w._fact(it(1, "rm " + " ".join("f%d" % i for i in range(9)), "delete"))["full"] is False   # 다 적지 못하면 다 드러난 것이 아니다
    assert "책방 폴더의 스크립트 prep.sh" in c["올리기 둘"]["line"]
    assert not c["메일"]["full"] and "내용 보기에서" in c["메일"]["line"] and c["메일"]["label"] == "내용"   # 본문은 펼쳐야 보인다
    subprocess.run(["git", "remote", "set-url", "--add", "--push", "origin", "https://example.org/you/other.git"], cwd=D)
    assert w.read(it(1, IN + "git push origin main"))[0][1:3] == ("example.org", "you/other")   # 받아 오는 곳이 아니라 올라가는 곳을 적는다
    subprocess.run(["git", "remote", "set-url", "--add", "--push", "origin", "https://github.com/me/bookshop.git"], cwd=D)
    assert w.read(it(1, IN + "git push origin main")) is None   # 두 군데로 간다
    subprocess.run(["git", "config", "--unset-all", "remote.origin.pushurl"], cwd=D)
    for k, v in (("push.default", "upstream"), ("push.followTags", "true"), ("remote.origin.push", "refs/heads/main:refs/heads/live")):   # 적힌 것과 다른 곳으로 가거나 더 올라가는 설정
        subprocess.run(["git", "config", k, v], cwd=D)
        assert w.read(it(1, IN + "git push origin main")) is None, k
        assert "github.com/me/bookshop" in w._block(it(1, IN + "git push origin main"))   # 못 풀어도 올라가는 곳은 보인다
        subprocess.run(["git", "config", "--unset", k], cwd=D)
    assert w.read(it(1, IN + "git push origin main")) and w.read(it(1, IN + "git push origin HEAD")) is None
    letter = made("메일")[0][0]["detail"]
    assert "함께 받는 사람: lee@example.com" in letter and "이번 주 금요일에 만나요." in letter and "['" not in letter
    assert "reply_to: x@example.com" in w._letter({"to": "a", "reply_to": "x@example.com"})   # 모르는 칸도 보인다
    odd = {"items": [dict(it(1, None, "outbox", "플롭 직접 전송", {"what": "x"}), title="비밀 이야기 닫기")]}
    got = w.card(odd, w.rows(odd))
    assert got["yes"] == "실행하기" and "비밀" not in got["ask"] + got["say"] and "비밀" in got["line"]   # 단추와 알림은 AI 가 쓴 제목을 따르지 않는다
    gone = it(1, IN + "rm old.txt", "delete")
    assert w._fact(gone)["full"] is False   # 어느 폴더인지 이름만으로 알 수 없다
    for bad in ("cd %s>x && git push origin main", "cd %s/* && rm a", "cd - && rm %s", "cd '~/none' && rm %s", "cd %s/none && rm a"):   # 옮겨 가는 폴더도 셸이 다르게 읽을 수 있으면 모르는 명령
        assert w.read(it(1, bad % D)) is None, bad
    pub = w.card({"items": [it(1, IN + "git push origin main | cat", **{"line": "공개 저장소라 누구나 볼 수 있어요."})]}, [])
    assert "공개 저장소라" in pub["line"]
    assert "github.com/me/bookshop" in w._block(it(1, "git -C %s push origin main; true" % D, cwd="/"))
    long = {"items": [it(i, IN + "git push origin main:a-very-long-branch-name-number-%d" % i) for i in range(9)]}
    got = w.card(long, w.rows(long))
    assert got["full"] is False and len(got["line"]) <= w.LINE and w.SEE in got["line"]
    print("통과  마지막 카드의 쉬운 말")


main()
