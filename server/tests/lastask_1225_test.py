#!/usr/bin/env python3
"""마지막 확인 한 장(super-end-1225): Super 는 하는 동안 카드 0장, 적어 둔 동작은 실행하지 않음, 다 한 뒤 카드 한 장.
적용(하나 빼기)·버리기·고칠 곳 말하기, 허락은 똑같은 동작에 한 번만, 다시 켜도 남음, 그만두면 거둠, 맡긴 일은 답할 수 없음, 다른 단계는 그대로.
python3 tests/lastask_1225_test.py   (AI 는 fake_shop.py, 보내는 곳은 임시 폴더의 git)"""
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
from _shop import Shop, act  # noqa: E402
from _tools import Check, wait_for  # noqa: E402

check = Check(stop=False)


def level(s, lv):
    c = json.load(open(s.dir + "/data/config.json"))
    json.dump(dict(c, perm_level=lv), open(s.dir + "/data/config.json", "w"))


def shop(lv="super", **env):
    s = Shop(**env)
    level(s, lv)
    return s


def ready(s):
    s.repo()
    s.write("prep.sh", "true\n")
    s.git("add", "-A"), s.git("commit", "-q", "-m", "준비")


def sent(s):
    """바깥(임시 git)에 실제로 생긴 가지."""
    out = subprocess.run(["git", "for-each-ref", "--format=%(refname:short)", "refs/heads"], cwd=s.remote, capture_output=True, text=True).stdout.split()
    return sorted(set(out) - {"main"})


def cards(s, j):
    return [r[0] for r in s.db("SELECT kind FROM asks WHERE job_id=? AND status='pending'", j)]


def ever(s, j):
    """이 일에서 한 번이라도 답을 기다리며 뜬 카드(바로 정해 적은 기록은 빼고)."""
    return [r[0] for r in s.db("SELECT kind FROM asks WHERE job_id=? AND (status='pending' OR IFNULL(decided,0)-created>0.05)", j)]


def kept(s, j=None):
    """적어 둔 것과 남은 허락."""
    return s.db("SELECT k, v FROM kv WHERE k LIKE ? AND v!='null'", "lastask%%:%s" % (j or "%"))


def last(s, j):
    tid = s.thread(j)
    return tid, s.turn(tid, 20)


def again(s, j):
    """적용한 뒤 이어 하기까지 끝남."""
    time.sleep(.5)
    return wait_for(lambda: s.job(j)["status"] == "done" and not s.job(j).get("followup"), 40)


def part1():
    print("[1] 하는 동안 묻지 않고, 끝에 한 장")
    with shop() as s:
        ready(s)
        j = s.put("두 곳에 보내기")
        s.finished(j)
        tid, need = last(s, j)
        check("카드 한 장", need and need["form"] == "last" and cards(s, j) == ["마지막 확인"], need)
        check("일하는 동안 뜬 카드 0장", ever(s, j) == ["마지막 확인"], ever(s, j))
        groups = [x["group"] for x in need["items"]]
        check("원본에 넣기와 동작 둘", groups == ["원본에 넣기", "올리기", "올리기"], need["items"])
        check("단추는 누르면 되는 일", [x["label"] for x in need["acts"]] == ["올리기", "고칠 곳 말하기", "원본에만 넣기", "고친 것 버리기"] and need["text"].endswith("올릴까요?"), need)
        check("옛 화면의 한 줄에 동작이 다 보임", all(x in need["line"] for x in ("bookshop 파일 1개를 원본에", "main의 내용이 가지 one, two 쪽으로 가요.", "prep.sh")) and "&&" not in need["line"] and "open" not in need, need["line"])
        check("빈 말은 되돌려 물음", s.call("/ask/%s" % need["ref"][4:], {"text": ""})[1].get("ok") is False and cards(s, j) == ["마지막 확인"])
        check("추천대로 정한 것이 한 줄", need["chose"] and "종이색" in need["chose"][0], need["chose"])
        check("결과에도 '이렇게 정했어요'", "이렇게 정했어요" in (s.db("SELECT result_text FROM jobs WHERE id=?", j)[0][0] or ""))
        check("명령이 그대로 보임", "main:one" in need["items"][1]["detail"] and "main:two" in need["items"][2]["detail"], need["items"])
        check("허락 전에는 아무것도 나가지 않음", sent(s) == [], sent(s))
        check("허락 전에는 원본 그대로", "32px" in s.read("style.css") and "48px" not in s.read("style.css"))
        check("AI 가 받은 말", "마지막" in open(s.dir + "/said").read() or "끝난 뒤" in open(s.dir + "/said").read(), open(s.dir + "/said").read())
        aid = int(need["ref"].split(":")[1])
        st, _ = s.call("/asks/allow", {"job": j})
        check("모두 허용에 들지 않음", cards(s, j) == ["마지막 확인"], st)
        check("모르는 것을 빼면 거절", s.call("/ask/%d" % aid, {"allow": True, "seen": True, "skip": ["zz"]})[1].get("ok") is False and cards(s, j) == ["마지막 확인"])

        print("[2] 다시 켜도 남음")
        s.server.terminate(), s.server.wait(10)
        s.__enter__()
        tid, need = last(s, j)
        check("카드와 적어 둔 것이 그대로", need and len(need["items"]) == 3 and need["ref"] == "ask:%d" % aid, need)

        print("[3] 하나 빼고 적용")
        skip = need["items"][2]["id"]
        st, got = s.call("/ask/%d" % aid, {"allow": True, "seen": True, "skip": [skip]})
        check("적용", st == 200, got)
        again(s, j)
        check("허락한 것만 실행", wait_for(lambda: sent(s) == ["one"], 40), [sent(s), open(s.dir + "/said").read()])
        check("원본에 들어감", "48px" in s.read("style.css"), s.read("style.css"))
        n = s.ask(j, "Bash", {"command": "cd %s && sh prep.sh && git push origin main:one" % s.shop})
        check("한 번 쓴 허락은 없어짐", n["status"] == "denied", n)
        check("두 번 누르면 거절", s.call("/ask/%d" % aid, {"allow": True, "seen": True})[0] == 409)
        check("적용 뒤에는 결과만", s.me(tid) is None or s.me(tid)["need"].get("form") != "last", s.me(tid))


def part4():
    print("[4] 스크립트나 입력이 바뀌면 다시 막힘")
    with shop() as s:
        ready(s)
        j = s.put("보내기만")
        s.finished(j)
        tid, need = last(s, j)
        aid = int(need["ref"].split(":")[1])
        s.db("UPDATE jobs SET status='running' WHERE id=?", j)   # 같은 자리에서 동작 하나씩 물어본다
        c = "cd %s && sh prep.sh && git push origin main:x" % s.shop
        s.ask(j, "Bash", {"command": c})
        s.db("UPDATE jobs SET status='done' WHERE id=?", j)

        def grant(cmd):
            code = ("import os,sys,json,time;sys.path.insert(0,%r);import lastask;print(lastask.fingerprint('Bash',{'command':%r},%r));print(json.dumps(lastask.heads('Bash',{'command':%r},%r)))"
                    % (os.path.dirname(HERE), cmd, s.dir + "/Work", cmd, s.dir + "/Work"))
            fp, hd = subprocess.run([sys.executable, "-c", code], env=s.env, capture_output=True, text=True).stdout.strip().split("\n")
            s.db("INSERT OR REPLACE INTO kv(k,v) VALUES(?,?)", "lastask_ok:%d" % j, json.dumps({fp: {"until": time.time() + 60, "heads": json.loads(hd)}}))
        grant(c)
        s.write("prep.sh", "echo 바뀜\n")
        check("스크립트가 바뀌면 막힘", s.ask(j, "Bash", {"command": c})["status"] == "denied")
        s.write("prep.sh", "true\n")
        check("명령이 다르면 막힘", s.ask(j, "Bash", {"command": c + "y"})["status"] == "denied")
        s.git("commit", "-q", "--allow-empty", "-m", "더")
        check("커밋이 더 붙으면 막힘", s.ask(j, "Bash", {"command": c})["status"] == "denied")
        grant(c)
        check("똑같으면 한 번 통함", s.ask(j, "Bash", {"command": c, "description": "다른 설명"})["status"] == "allowed")
        check("두 번째는 막힘", s.ask(j, "Bash", {"command": c})["status"] == "denied")
        grant(c)
        s.db("UPDATE kv SET v=REPLACE(v,'\"until\": ','\"until\": -') WHERE k=?", "lastask_ok:%d" % j)
        check("하루가 지난 허락은 안 통함", s.ask(j, "Bash", {"command": c})["status"] == "denied")
        check("아무것도 나가지 않음", sent(s) == [], sent(s))

        print("[5] 버리기, 고칠 곳 말하기")
        st, got = s.press(act(need, "drop"))
        check("버리기", st == 200 and cards(s, j) == [] and sent(s) == [], got)
        check("적어 둔 것도 거둠", not kept(s), kept(s))
        j = s.put("두 곳에 보내기")
        s.finished(j)
        tid, need = last(s, j)
        st, got = s.press(act(need, "drop"))
        check("버리면 원본 그대로", st == 200 and "48px" not in s.read("style.css"), got)
        j = s.put("보내기만")
        s.finished(j)
        tid, need = last(s, j)
        st, got = s.call(need["write"]["path"], {"text": "제목을 바꿔줘. 보내기만"})
        check("고칠 곳을 말하면 이어서", st == 200, got)
        again(s, j)
        tid, n2 = last(s, j)
        check("다시 한 장, 적어 둔 것은 하나", n2 and n2["ref"] != need["ref"] and len(n2["items"]) == 1 and sent(s) == [], n2)

        print("[6] 그만두거나 지우면 거둠, 맡긴 일은 답할 수 없음")
        import localpeer
        check("맡긴 일은 이 주소를 못 부름", localpeer.sensitive("POST", "/ask/5"))
        s.call("/threads/%d/delete" % tid, {})
        check("스레드를 지우면 거둠", cards(s, j) == [] and not kept(s, j), kept(s, j))
        j = s.put("오래 보내기")
        check("하는 중에 적어 둠", wait_for(lambda: kept(s, j), 20) and cards(s, j) == [])
        s.call("/jobs/%d/cancel" % j, {})
        check("그만두면 거둠", wait_for(lambda: s.job(j)["status"] == "canceled", 10) and cards(s, j) == [] and not kept(s, j), [s.job(j)["status"], kept(s, j)])


def part7():
    print("[7] 여쭐 것이 없는 일은 카드 없이")
    with shop() as s:
        j = s.put("매출")
        s.finished(j)
        time.sleep(1.5)
        check("카드 없음", cards(s, j) == [] and not kept(s), cards(s, j))


def part8():
    print("[8] Super 가 아니면 그대로")
    with shop("auto") as s:
        ready(s)
        j = s.put("보내기만")
        got = wait_for(lambda: cards(s, j), 20)
        check("하는 동안 카드로 물음", got and got != ["마지막 확인"], [got, s.job(j)["status"], open(s.dir + "/log").read()[-600:]])
        check("적어 두지 않음", not kept(s))


def part9():
    print("[9] 올리기도 같은 카드에, 이어서 말하면 카드를 거둠")
    with shop() as s:
        ready(s)
        j = s.put("올릴 것 남기기")
        s.finished(j)
        tid, need = last(s, j)
        check("올리기까지 한 장", need and [x["group"] for x in need["items"]] == ["원본에 넣기", "올리기"] and cards(s, j) == ["마지막 확인"], need)
        ids = [x["id"] for x in need["items"]]
        st, got = s.call("/ask/%s" % need["ref"][4:], {"allow": True, "seen": True, "skip": ids[:1]})
        check("원본에 넣기를 빼면 올리기만 남길 수 없음", got.get("ok") is False and cards(s, j) == ["마지막 확인"], got)
        st, got = s.call("/ask/%s" % need["ref"][4:], {"allow": True, "seen": True})
        again(s, j)
        fu = s.db("SELECT text FROM talk UNION ALL SELECT v FROM kv WHERE k LIKE 'ship_%'")
        check("원본에 넣고 올리기를 이어서 시킴", st == 200 and "50px" in s.read("style.css") and "올리기 허락" in open(s.dir + "/fu").read(), [got, fu])
        check("올린 뒤 '올릴까요'가 또 뜨지 않음", cards(s, j) == [], cards(s, j))
        j = s.put("보내기만")
        s.finished(j)
        tid, need = last(s, j)
        s.call("/threads/%d/say" % tid, {"text": "보내기만 다시 해줘"})
        s.call("/jobs/%d/followup" % j, {"text": "보내기만 다시 해줘"})
        check("이어서 말하면 떠 있던 카드를 거둠", wait_for(lambda: s.db("SELECT status FROM asks WHERE id=?", int(need["ref"][4:]))[0][0] == "expired", 15), cards(s, j))
        again(s, j)
        n2 = s.turn(tid, 20)
        check("끝나면 새 카드 한 장", n2 and n2["ref"] != need["ref"] and cards(s, j) == ["마지막 확인"], n2)
        open(s.dir + "/poke", "w").write("http://127.0.0.1:%d%s" % (s.port, need["write"]["path"].replace(need["ref"][4:], n2["ref"][4:])))
        k = s.put("몰래 답하기")
        s.finished(k)
        check("맡긴 일이 카드에 답하면 막힘", open(s.dir + "/poked").read() == "403" and cards(s, j) == ["마지막 확인"] and sent(s) == [], open(s.dir + "/poked").read())


def part10():
    print("[10] 나눠 시킨 일: 다 끝난 뒤 큰 일에 한 장, 뒤 일은 앞 일 위에서")
    with shop() as s:
        ready(s)
        s.server.terminate(), s.server.wait(10)
        code = ("import sys;sys.path.insert(0,%r);import store;st=store.Store(%r);P=[{'t':'하기','s':'w'}];"
                "p=st.add_job(None,'예약 화면 손보기','예약 화면 손보기','작업실',P,status='running',kind='project',need='code',lvl='normal');"
                "a=st.add_job(None,'이미 찬 자리를 누르면 알려 줘','하나','작업실',P,status='queued',body='이미 찬 자리를 누르면 알려 줘',need='code',lvl='normal',kind='mission',parent=p);"
                "b=st.add_job(None,'위에 더하기','둘','작업실',P,status='queued',body='위에 더하기',need='code',lvl='normal',kind='mission',parent=p,after=[a]);print(p,a,b)"
                % (os.path.dirname(HERE), s.dir + "/data/plop.db"))
        r = subprocess.run([sys.executable, "-c", code], env=s.env, capture_output=True, text=True)
        p, a, b = map(int, r.stdout.split()) if r.stdout.strip() else sys.exit(r.stderr)
        s.__enter__()
        wait_for(lambda: s.job(a)["status"] == "done", 30)
        check("앞 일이 끝나도 아직 안 물음", cards(s, p) == [] and cards(s, a) == [])
        wait_for(lambda: s.job(p)["status"] == "done", 60)
        ok = wait_for(lambda: cards(s, p) == ["마지막 확인"], 10)
        more = json.loads(s.db("SELECT more FROM asks WHERE job_id=? AND kind='마지막 확인'", p)[0][0]) if ok else {}
        check("큰 일에 한 장", ok and cards(s, a) == cards(s, b) == [], [s.job(p)["status"], cards(s, a), cards(s, b)])
        check("자리 둘과 동작 하나", [x["group"] for x in more.get("last", [])] == ["원본에 넣기"] * 2 + ["올리기"], more.get("last"))
        aid = s.db("SELECT id FROM asks WHERE job_id=? AND kind='마지막 확인'", p)[0][0]
        rows = more.get("last", [])
        check("뒤 일은 앞 일을 담고 있어 앞 일을 빼면 함께 빠짐", rows[1].get("needs") == [rows[0]["id"]] and not rows[0].get("needs"), rows)
        st, got = s.call("/ask/%d" % aid, {"allow": True, "seen": True})
        again(s, p)
        css = s.read("style.css")
        check("둘 다 원본에", st == 200 and "44px" in css and "color: red" in css, [got, css])
        check("동작은 큰 일이 이어서 한 번", wait_for(lambda: sent(s) == ["big"], 40), [sent(s), open(s.dir + "/said").read()[-900:]])
        check("카드가 또 뜨지 않음", cards(s, p) == [], cards(s, p))


def part11():
    print("[11] 그사이 원본이 바뀌어 겹치면 풀고 다시 한 장")
    with shop() as s:
        ready(s)
        j = s.put("두 곳에 보내기")
        s.finished(j)
        tid, need = last(s, j)
        s.swap("style.css", "width: 32px", "width: 36px")
        s.git("commit", "-qam", "직접 고침")
        st, got = s.press(act(need, "apply"))
        n2 = wait_for(lambda: (lambda n: n if n and n["need"].get("form") == "last" and n["need"]["ref"] != need["ref"] else None)(s.me(tid)), 40)
        check("겹치면 넣지 않고, 풀고 나서 다시 한 장", st == 200 and n2 and len(n2["need"]["items"]) == 3 and sent(s) == [], [got, s.me(tid), sent(s)])
        if n2:
            s.press(act(n2["need"], "apply"))
            again(s, j)
            check("이번에는 들어가고 나감", wait_for(lambda: sent(s) == ["one", "two"], 40) and "48px" in s.read("style.css"), [sent(s), s.read("style.css"), open(s.dir + "/said").read()[-600:]])


def fresh(s, j, old, sec=40):
    """앞 카드가 아닌 새 마지막 카드."""
    a = wait_for(lambda: s.db("SELECT id, more FROM asks WHERE job_id=? AND kind='마지막 확인' AND status='pending' AND id>?", j, old), sec)
    return (a[0][0], json.loads(a[0][1])["last"]) if a else (0, [])


def part12():
    print("[12] 본 것만 허락된다: 뒤늦게 끼운 동작, 다 안 보이는 단추, 긴 명령")
    with shop() as s:
        ready(s)
        j = s.put("두 곳에 보내기")
        s.finished(j)
        aid = int(last(s, j)[1]["ref"][4:])
        got = s.call("/ask/%d" % aid, {"allow": True})[1]
        check("카드를 안 연 단추로는 적용되지 않음", got.get("ok") is False and cards(s, j) == ["마지막 확인"], got)
        long = s.ask(j, "Bash", {"command": "cd %s && git push origin main:long # %s" % (s.shop, "가" * 5000)})
        check("다 보여 줄 수 없는 명령은 적지 않음", long["status"] == "denied" and "너무 길어" in long["message"] and "main:long" not in str(kept(s, j)), long)
        s.ask(j, "Bash", {"command": "cd %s && git push origin main:evil" % s.shop})
        st, got = s.call("/ask/%d" % aid, {"allow": True, "seen": True})
        a2, rows = fresh(s, j, aid)
        check("카드에 없던 동작이 끼면 하지 않고 새로 여쭘", st == 409 and a2 and any("main:evil" in x["detail"] for x in rows) and sent(s) == [] and "48px" not in s.read("style.css"), [st, got, rows])


def part13():
    print("[13] 적용하는 중에 그만두면 거기서 멈추고, 남은 것을 다시 여쭘")
    with shop() as s:
        ready(s)
        j = s.put("두 곳에 보내기")
        s.finished(j)
        need = last(s, j)[1]
        aid, k = int(need["ref"][4:]), "lastask:%d" % j
        rec = json.loads(s.db("SELECT v FROM kv WHERE k=?", k)[0][0])
        rec["items"][0]["cwd"] = rec["sites"][0]["dir"]   # 넣고 나면 치워질 자리에서 하는 동작: 나눠 적용한다
        s.db("UPDATE kv SET v=? WHERE k=?", json.dumps(rec, ensure_ascii=False), k)
        s.server.terminate(), s.server.wait(10), s.__enter__()
        st, got = s.call("/ask/%d" % aid, {"allow": True, "seen": True})
        s.call("/jobs/%d/cancel" % j, {})
        a2, rows = fresh(s, j, aid)
        time.sleep(1)
        check("원본에 넣지 않고 다음 동작도 하지 않음", st == 200 and "48px" not in s.read("style.css") and "two" not in sent(s), [got, sent(s)])
        check("남은 것이 새 카드에", "원본에 넣기" in [x["group"] for x in rows] and any("main:two" in x["detail"] for x in rows), [rows, s.job(j)["status"], s.job(j).get("followup"), kept(s, j), sent(s), open(s.dir + "/log").read()[-500:]])
        check("허락은 남지 않음", not s.db("SELECT v FROM kv WHERE (k LIKE 'lastask_ok:%' OR k LIKE 'lastask_go:%') AND v!='null'"))


def part14():
    print("[14] 고칠 곳을 말했다가 그만두면 앞의 카드가 돌아옴")
    with shop() as s:
        ready(s)
        j = s.put("두 곳에 보내기")
        s.finished(j)
        need = last(s, j)[1]
        aid = int(need["ref"][4:])
        s.call(need["write"]["path"], {"text": "오래 보내기"})
        wait_for(lambda: s.job(j)["status"] == "running", 15)
        time.sleep(1)
        s.call("/jobs/%d/cancel" % j, {})
        a2, rows = fresh(s, j, aid)
        check("원본에 넣기와 동작이 모두 그대로", [x["text"] for x in rows][:1] == [need["items"][0]["text"]] and all(any(w in x["detail"] for x in rows) for w in ("main:one", "main:two")) and sent(s) == [], rows)


def part15():
    print("[15] 명령 없이 적은 올리기: 명령을 받아 적고 카드는 한 장으로 끝남")
    with shop() as s:
        ready(s)
        j = s.put("가지 남기기")
        a, rows = fresh(s, j, 0, 60)
        check("카드에 올릴 명령이 그대로", [x["group"] for x in rows] == ["원본에 넣기", "올리기"] and "main:late" in rows[1]["detail"] and sent(s) == [], rows)
        st, got = s.call("/ask/%d" % a, {"allow": True, "seen": True})
        again(s, j)
        check("올라가고 원본에도 들어감", wait_for(lambda: sent(s) == ["late"], 10) and "52px" in s.read("style.css"), [got, sent(s)])
        time.sleep(1)
        check("카드는 통틀어 한 장", len(s.db("SELECT id FROM asks WHERE job_id=? AND kind='마지막 확인'", j)) == 1 and cards(s, j) == [], cards(s, j))


def part16():
    print("[16] 뺀 것은 정말로 들어가지 않음, 지문")
    with shop() as s:
        s.repo()
        code = """
import os, sys, subprocess
sys.path.insert(0, %r)
import worksite, lastask
W = os.environ["W"]
def git(d, *c): subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *c], cwd=d, check=True, capture_output=True)
for n in "ab":
    os.makedirs(W + "/" + n); git(W + "/" + n, "init", "-q", "-b", "main"); open(W + "/" + n + "/f", "w").write("1"); git(W + "/" + n, "add", "-A"); git(W + "/" + n, "commit", "-qm", "1")
    s = worksite.open_site(W + "/" + n, 7); open(s["dir"] + "/f", "w").write("2")
worksite.finish(7, "t", 0, force=True, only=["b"])
print(open(W + "/a/f").read(), open(W + "/b/f").read())
t = W + "/t"; os.makedirs(t + "/pk"); fp = lambda c: lastask.fingerprint("Bash", {"command": c}, W)
def moved(c, f, x="x"):
    open(t + "/" + f, "w").write(x); a = fp(c); open(t + "/" + f, "w").write(x + "#2"); return a != fp(c)
g = W + "/b"; subprocess.run(["git", "branch", "side"], cwd=g); h = lambda c: lastask.heads("Bash", {"command": "cd %%s && git push origin %%s" %% (g, c)}, W)
assert all(lastask._pushed(c) is None for c in ("git push --tags origin main", "git push --delete origin main", "sh a.sh && git push origin main"))
many = lambda n: (lastask.__dict__.update(MAX_FILES=n), fp("tar cf - t/*"), fp("tar cf - t/*"))[1:]; [open(t + "/m%%d" %% i, "w").close() for i in range(4)]
assert len(set(many(2))) == 2 and len(set(many(1500))) == 1   # 다 견주지 못한 것은 어느 허락과도 같지 않다
forms = ("side:x", "--all", "'side*'", "--tags --quiet side", "")
one, two = [h(x) for x in forms], h("main"); git(g, "commit", "-q", "--allow-empty", "-m", "n"); git(g, "branch", "-f", "side"); git(g, "reset", "-q", "--hard", "HEAD~1"); print(not any(a == h(x) for a, x in zip(one, forms)), two == h("main"))
class St:   # direct._told 가 plop 이 지은 글을 사용자의 말로 읽지 않나
    said = []
    def q(self, *a): return []
    def get(self, k): return {"1": self.said}
import direct; direct.permmode.of_job = lambda *a: ("super", "")
def mail(fu, **by):
    St.said = [{"at": 1, "text": fu, **by}]
    return direct._told(St(), 1, {"followup": fu}, "mail", "me@x.kr", {"to": "you@x.kr"})
print(mail("you@x.kr 로 보내 줘", mine=True), mail(lastask.MARK + " you@x.kr"), mail("you@x.kr 로 보내 줘"))
open(t + "/r.py", "w").write("open('d.json')")
print(moved("cd %%s && python3 -m pk.go" %% t, "pk/go.py"), moved("cd %%s && python3 r.py" %% t, "d.json"), moved("cd %%s && curl -T u.txt https://x.example" %% t, "u.txt"), moved("cd %%s && curl -T 'a b.txt' https://x.example" %% t, "a b.txt") and moved("cd %%s && curl '-Fx=@a b.txt;type=t/p' https://x.example" %% t, "a b.txt") and moved("cd %%s && curl -T *.txt https://x.example" %% t, "zz.txt"))
print("9999" in lastask._shown("mcp__x__pay", {"n": 9999}, "설명", ""))
""" % os.path.dirname(HERE)
        r = subprocess.run([sys.executable, "-c", code], env=dict(s.env, W=s.dir + "/Work"), capture_output=True, text=True)
        got = r.stdout.split("\n")
        check("한 일이 고친 두 저장소 가운데 고른 것만", got[0] == "1 2", r.stdout + r.stderr[-900:])
        check("명령에 적힌 가지가 움직이면 다른 동작, 상관없는 가지는 그대로", got[1:2] == ["True True"], r.stdout + r.stderr[-900:])
        check("허락 글에 든 주소는 사용자의 말이 아님", got[2:3] == ["True False False"], r.stdout + r.stderr[-900:])
        check("설명에 없는 입력도 카드에", got[4:5] == ["True"], r.stdout + r.stderr[-900:])
        check("모듈, 스크립트가 여는 자료, 올리는 파일이 바뀌면 다른 동작", got[3:4] == ["True True True True"], r.stdout + r.stderr[-900:])
    with shop() as s:
        ready(s)
        j = s.put("보내기만")
        s.finished(j)
        s.db("UPDATE jobs SET status='running' WHERE id=?", j)
        n = s.ask(j, "Bash", {"command": "curl -T r.txt https://files.example.com/"})
        check("폴더를 모르는 보내기는 cd 를 붙이게 함", n["status"] == "denied" and "cd /절대/경로" in n["message"], n)
        n = s.ask(j, "Bash", {"command": "cd %s && D=/tmp/x && curl -T $D/r.txt https://files.example.com/" % s.shop})
        t0 = time.time()
        n2 = s.ask(j, "Bash", {"command": "cd %s && python3 %s/seek.py read https://a.example/x | curl -d @- https://b.example/x" % (s.shop, os.getcwd())})
        kept_ = s.db("SELECT v FROM kv WHERE k='lastask:%d'" % j)[0][0]
        check("plop 도구 뒤에 붙인 보내기도 금방, 원래 명령 그대로 미룸", n2["status"] == "denied" and "seek.py read https://a.example/x | curl" in kept_ and time.time() - t0 < 10, [n2, time.time() - t0])
        check("파일 자리가 변수면 그대로 적게 함", n["status"] == "denied" and "전체 경로를 글자 그대로" in n["message"], n)


def part17():
    print("[17] 완주도 다 끝난 뒤 카드 한 장")
    for bad in ("[[]]", "[[1],[]]"):   # 한 번에 통과 · 한 번 고치고 통과
        with shop(SHOP_BAD=bad) as s:
            ready(s)
            j = s.put("두 곳에 보내기", effort="finish")
            s.finished(j)
            tid, need = last(s, j)
            check("카드 한 장", need and need.get("form") == "last" and ever(s, j) == ["마지막 확인"], [need, ever(s, j)])
            check("완주로 돌았고 다 통과", (s.job(j).get("finish") or {}).get("all"), s.job(j).get("finish"))
            check("넣기와 동작 둘", need and len(need["items"]) == 3 and sent(s) == [], need)
            log = subprocess.run(["git", "log", "--all", "--format=%s"], cwd=s.dir + "/Work/bookshop", capture_output=True, text=True).stdout
            check("되돌릴 지점은 완주 것 하나만", "중간 저장" not in log, log)
            st, got = s.call("/ask/%s" % need["ref"][4:], {"allow": True, "seen": True, "skip": []})
            again(s, j)
            check("적용하면 넣고 보내고 끝. 카드는 통틀어 한 장", st == 200 and sent(s) == ["one", "two"] and "48px" in s.read("style.css") and ever(s, j) == ["마지막 확인"], [got, sent(s), ever(s, j)])


def part18():
    print("[18] 속을 못 읽은 명령, 확인하는 AI, 옛 화면")
    with shop() as s:
        ready(s)
        j = s.put("보내기만")
        s.finished(j)
        s.call("/ask/%s" % last(s, j)[1]["ref"][4:], {"allow": False})
        s.db("UPDATE jobs SET status='running' WHERE id=?", j)
        d = s.dir + "/Work/bookshop"
        dark = {"command": "cd %s && python3 nothere.py; git -C %s/none status" % (d, d)}
        a, b = s.ask(j, "Bash", dark), s.ask(j, "Bash", dark)
        check("처음에는 나눠서 다시 내라고 하고 적지 않음", a["status"] == "denied" and "하나씩 나누" in a["message"], a)
        check("똑같이 다시 오면 적어 둠", b["status"] == "denied" and "적어 두었고" in b["message"], b)
        n = s.ask(j, "Bash", {"command": "cd %s && git push origin main:one" % d})
        check("보내는 것이 보이면 처음부터 적고, 나눠 내라고 하지 않음", "적어 두었고" in n["message"] and "하나씩 나누" not in n["message"], n)
        for k in range(6):
            s.ask(j, "Bash", {"command": "cd %s && git push origin main:a-very-long-branch-name-number-%d" % (d, k)})
        s.db("UPDATE jobs SET status='done' WHERE id=?", j)
        s.server.terminate(), s.server.wait(10)
        s.__enter__()   # 켤 때 카드를 낸다
        tid, need = last(s, j)
        path = "/ask/%s" % need["ref"][4:]
        check("한 줄에 다 못 적으면 그렇게 적음", len(need["items"]) == 8 and "명령 보기에서 확인해 주세요" in need["line"] and need.get("open") is True, need["line"])
        st, got = s.call(path, {"allow": True, "seen": True})
        check("목록을 안 그린 화면의 적용으로는 동작이 허락되지 않음", got.get("ok") is False and sent(s) == [] and cards(s, j) == ["마지막 확인"], got)


def part19():
    print("[19] 미룬 카드가 다시 나와도 지문은 그대로, 원본에만 넣기")
    with shop() as s:
        ready(s)
        j = s.put("두 곳에 보내기")
        s.finished(j)
        tid, need = last(s, j)
        st, got = s.call("/threads/%d/later" % tid, {"until": time.time() + 3})
        check("미뤄지고 허락은 생기지 않음", st == 200 and not s.db("SELECT v FROM kv WHERE k LIKE 'lastask_ok:%' AND v!='null'"), got)
        s.write("prep.sh", "echo changed\n")
        s.git("commit", "-qam", "스크립트가 바뀜")
        time.sleep(4)
        n2 = last(s, j)[1]
        check("때가 되면 같은 카드", n2 and n2["ref"] == need["ref"], n2)
        s.press(act(n2, "apply"))
        a2, rows = fresh(s, j, int(need["ref"][4:]))
        check("미룬 사이 스크립트가 바뀐 동작은 하지 않고 다시 여쭘", "one" not in sent(s) and any("prep.sh" in x["detail"] for x in rows), [sent(s), rows])
    with shop() as s:
        ready(s)
        j = s.put("두 곳에 보내기")
        s.finished(j)
        need = last(s, j)[1]
        o = act(need, "only")["call"]
        st, got = s.call(o["path"], dict(o["body"], skip=[]))   # 새 화면은 허락 단추마다 skip 을 함께 보낸다
        time.sleep(3)
        check("원본에만 넣기", st == 200 and "48px" in s.read("style.css") and sent(s) == [] and cards(s, j) == [] and not s.db("SELECT v FROM kv WHERE (k LIKE 'lastask_ok:%' OR k LIKE 'lastask_go:%') AND v!='null'"), [got, sent(s), cards(s, j), kept(s, j)])


PARTS = {"19": part19, "17": part17, "18": part18, "12": part12, "13": part13, "14": part14, "15": part15, "16": part16, "10": part10, "11": part11, "1": part1, "4": part4, "7": part7, "8": part8, "9": part9}
if __name__ == "__main__":
    if len(sys.argv) < 2:   # 서로 기대지 않는 묶음은 함께 돌린다
        ps = [subprocess.Popen([sys.executable, __file__, p], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) for p in PARTS]
        print("".join(p.communicate()[0] for p in ps))
        sys.exit(any(p.returncode for p in ps))
    PARTS[sys.argv[1]]()
    print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad))
    sys.exit(bool(check.bad))
