"""plopfix-199: 일이 앱 코드를 고치고 끝나면 '새 판' 카드로 언제 넣을지 묻고, 고른 대로 설치 파일을 돌려 결과를 알린다.
가짜 앱 폴더와 가짜 설치 파일로 돌린다(진짜 아이폰·맥에는 넣지 않음)."""
import os, sys, tempfile, time
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from store import Store
import appupdate
appupdate.QUIET = 0   # 원본이 조용해질 때까지 기다리기는 맨 아래 12-03 시험에서 따로 본다


class W:   # worker 대신: 본문이 [플롭 고치기] 로 시작하면 고치기 일
    def is_fix(self, j):
        return bool(j) and str(j.get("body") or "").startswith("[플롭 고치기] ")


def msgs(s):
    return [r for r in s.q("SELECT * FROM msgs WHERE agent='update' AND dir='in' ORDER BY id")]


def wait_idle(up):
    for _ in range(100):
        if not up.busy:
            return
        time.sleep(0.05)
    raise AssertionError("설치가 끝나지 않음")


with tempfile.TemporaryDirectory() as d:
    s = Store(os.path.join(d, "data", "plop.db"))
    app = os.path.join(d, "app"); os.makedirs(app)
    res = os.path.join(d, "result.txt")
    ok_sh = os.path.join(d, "ok.sh")
    with open(ok_sh, "w") as f:
        f.write('echo "4/4 아이폰에 넣었어요." > "%s"\n' % res)
    bad_sh = os.path.join(d, "bad.sh")
    with open(bad_sh, "w") as f:
        f.write('printf "plop 아이폰 앱 설치\\n앱을 만들다 멈췄어요. 이유:\\n  - 아이폰을 못 찾음\\n" > "%s"\n' % res)
    T = lambda sh: [{"key": "a", "name": "가짜 앱", "phone": True, "dirs": [app], "cmd": ["/bin/bash", sh],
                     "result": res, "ok": "4/4 아이폰에 넣었어요", "hold": os.path.join(d, "hold"), "lock": os.path.join(d, "lock")}]
    up = appupdate.Updater(s, W(), targets=T(ok_sh), wait=600)

    def job(title, body="", status="done", t0=None):
        t0 = t0 or time.time() - 5
        jid = s.x("INSERT INTO jobs(title,body,status,created,started) VALUES(?,?,?,?,?)", (title, body, status, t0, t0))
        s.x("INSERT INTO asks(job_id,kind,title,what,frm,status,tool_name,tool_input,created) VALUES(?,?,?,?,?,?,?,?,?)",
            (jid, "파일", "고치기", "", title, "allowed", "Edit", '{"file_path": "%s/A.swift"}' % app, t0))   # 일이 앱 파일을 다룬 기록 (2026-12-01)
        return jid

    def touch(name):
        with open(os.path.join(app, name), "w") as f:
            f.write(str(time.time()))

    # 1. 앱 코드를 고친 일이 끝남 → 20초 뒤 카드 하나
    j1 = job("말풍선 고치기"); touch("A.swift"); up.job_done(j1)
    assert up.st()["pending"]["a"]["jobs"] == ["말풍선 고치기"]
    assert os.path.exists(os.path.join(d, "hold")) is False
    up.tick(time.time()); assert not msgs(s), "20초 안에는 묻지 않음"
    # 고치기 일이 아직 돌면 기다린다
    run = job("다른 고치기", body="[플롭 고치기] x", status="running")
    up.tick(time.time() + 30); assert not msgs(s), "고치기 일이 도는 동안은 묻지 않음"
    s.x("UPDATE jobs SET status='done' WHERE id=?", (run,))
    up.tick(time.time() + 30)
    m = msgs(s); assert len(m) == 1 and "말풍선 고치기" in m[0]["text"] and "가짜 앱" in m[0]["text"], m
    assert '"지금 넣기"' in m[0]["options"] and m[0]["status"] == "waiting"
    assert os.path.exists(os.path.join(d, "hold")), "묻는 동안 자동 설치를 막는 표시"

    # 2. 사람이 [지금 넣기] → 설치 파일이 돌고 넣었다고 알림
    s.msg_reply("update", "지금 넣기", reply_to=m[0]["id"], option=0)
    up.tick(); wait_idle(up)
    last = msgs(s)[-1]["text"]; assert "가짜 앱에 새 판을 넣었어요" in last and "바뀐 것: 「말풍선 고치기」" in last, last
    assert "running" not in up.st()

    # 3. 안 고르면 10분 뒤 저절로 넣음 (카드가 끝나면 지금 넣기로 침)
    j2 = job("두 번째"); touch("B.swift"); up.job_done(j2)
    up.tick(time.time() + 30)
    mid = msgs(s)[-1]["id"]
    s.x("UPDATE msgs SET expires=? WHERE id=?", (time.time() - 1, mid))
    up.tick(); wait_idle(up)
    assert "새 판을 넣었어요" in msgs(s)[-1]["text"]

    # 4. [오늘 밤] → 23시까지 미뤄 둠
    j3 = job("세 번째"); touch("C.swift"); up.job_done(j3)
    up.tick(time.time() + 30); mid = msgs(s)[-1]["id"]
    s.msg_reply("update", "오늘 밤", reply_to=mid, option=2)
    up.tick()
    later = up.st()["later"]; assert len(later) == 1 and later[0]["when"] >= time.time() - 1, later
    assert "오늘 밤 23시" in msgs(s)[-1]["text"]
    up.tick(later[0]["when"] + 1); wait_idle(up)
    assert "새 판을 넣었어요" in msgs(s)[-1]["text"] and not up.st()["later"]

    # 5. [폰 안 쓸 때] → 아이폰 앱이 붙어 있는 동안은 기다리고, 닫히면 넣음
    j4 = job("네 번째"); touch("D.swift"); up.job_done(j4)
    up.tick(time.time() + 30); mid = msgs(s)[-1]["id"]
    up.phone_open = 1
    s.msg_reply("update", "폰 안 쓸 때", reply_to=mid, option=1)
    up.tick(); up.tick(); assert up.st()["later"][0]["when"] == "idle" and not up.busy
    up.phone_open, up.phone_seen = 0, time.time() - 200
    up.tick(); wait_idle(up)
    assert "새 판을 넣었어요" in msgs(s)[-1]["text"]

    # 6. [늘 바로] → 다음부터는 묻지 않고 바로 넣고, [다음부터 묻기] 로 되돌림
    j5 = job("다섯 번째"); touch("E.swift"); up.job_done(j5)
    up.tick(time.time() + 30); mid = msgs(s)[-1]["id"]
    s.msg_reply("update", "늘 바로", reply_to=mid, option=3)
    up.tick(); wait_idle(up); assert up.st()["always"] == ["a"]
    n = len(msgs(s))
    j6 = job("여섯 번째"); touch("F.swift"); up.job_done(j6)
    up.tick(time.time() + 30); wait_idle(up)
    news = msgs(s)[n:]
    assert "늘 바로" in news[0]["text"] and '"다음부터 묻기"' in news[0]["options"], news[0]["text"]
    s.msg_reply("update", "다음부터 묻기", reply_to=news[0]["id"], option=0)
    up.tick(); assert up.st()["always"] == []

    # 7. 넣기 실패 → 까닭과 [다시 해 보기], 누르면 다시 넣음
    up.targets = {t["key"]: t for t in T(bad_sh)}
    j7 = job("일곱 번째"); touch("G.swift"); up.job_done(j7)
    up.tick(time.time() + 30); s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0)
    up.tick(); wait_idle(up)
    fail = msgs(s)[-1]; assert "넣지 못했어요" in fail["text"] and "멈췄어요" in fail["text"] and '"다시 해 보기"' in fail["options"], fail["text"]
    up.targets = {t["key"]: t for t in T(ok_sh)}
    s.msg_reply("update", "다시 해 보기", reply_to=fail["id"], option=0)
    up.tick(); wait_idle(up)
    assert "새 판을 넣었어요" in msgs(s)[-1]["text"]

    # 7-2. 바로 넣기가 안 되면 TestFlight 로 올리고 그렇게 알린다, 둘 다 안 되면 두 까닭을 다
    tfres = os.path.join(d, "tf.txt")
    tf_ok = os.path.join(d, "tf_ok.sh"); open(tf_ok, "w").write('echo "올렸어요. 10~20분 뒤" > "%s"\n' % tfres)
    tf_bad = os.path.join(d, "tf_bad.sh"); open(tf_bad, "w").write('echo "앱을 만들다 멈췄어요. archive.log" > "%s"\n' % tfres)
    def with_tf(sh):
        t = T(bad_sh)
        t[0]["fallback"] = {"cmd": ["/bin/bash", sh], "result": tfres, "ok": "올렸어요", "done": "TestFlight 로 올렸어요."}
        return {x["key"]: x for x in t}
    up.targets = with_tf(tf_ok)
    j10 = job("여덟 번째"); touch("I.swift"); up.job_done(j10)
    up.tick(time.time() + 30); s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0)
    up.tick(); wait_idle(up)
    last = msgs(s)[-1]["text"]; assert "가짜 앱: TestFlight 로 올렸어요." in last and "「여덟 번째」" in last, last
    up.targets = with_tf(tf_bad)
    j11 = job("아홉 번째"); touch("J.swift"); up.job_done(j11)
    up.tick(time.time() + 30); s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0)
    up.tick(); wait_idle(up)
    last = msgs(s)[-1]["text"]; assert "넣지 못했어요" in last and "바로 넣기: 앱을 만들다 멈췄어요" in last and "TestFlight: 앱을 만들다 멈췄어요" in last, last
    assert up.st()["what"]["a"] == ["아홉 번째"], "다시 해 보기 때 다시 알릴 것을 남김"
    up.targets = {t["key"]: t for t in T(ok_sh)}

    # 8. 앱 코드를 안 고친 일, 사본(.bak)만 만든 일은 묻지 않음
    n = len(msgs(s))
    later_t = time.time() + 0.01; time.sleep(0.05)
    j8 = job("글만 쓴 일", t0=later_t); up.job_done(j8)
    with open(os.path.join(app, "H.swift.bak-plopfix-1"), "w") as f:
        f.write("x")
    j9 = job("사본만", t0=later_t); up.job_done(j9)
    up.tick(time.time() + 30); assert len(msgs(s)) == n and not up.st()["pending"]

    # 9. 넣던 중 플롭이 다시 켜졌고 결과가 없으면 다시 넣는다
    st = up.st(); st["running"] = {"key": "a", "at": time.time() + 100}; up.save(st)
    up2 = appupdate.Updater(s, W(), targets=T(ok_sh)); up2.resume()
    assert up2.st()["queue"] == ["a"] and "running" not in up2.st()
    up2.tick(); wait_idle(up2); assert "새 판을 넣었어요" in msgs(s)[-1]["text"]

    # 10. (plopfix-335) 줄 서서 기다리는 고치기 일은 묻기를 막지 않는다. 도는 일이 있어도 ASK_MAX 를 넘기면 묻는다.
    n = len(msgs(s))
    q = job("줄 선 고치기", body="[플롭 고치기] q", status="queued")
    j12 = job("열 번째"); touch("K.swift"); up.job_done(j12)
    up.tick(time.time() + 30); assert len(msgs(s)) == n + 1 and "열 번째" in msgs(s)[-1]["text"], "줄 선 일 때문에 미루지 않음"
    s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0); up.tick(); wait_idle(up)
    s.x("UPDATE jobs SET status='running' WHERE id=?", (q,))
    n = len(msgs(s))
    j13 = job("열한 번째"); touch("L.swift"); up.job_done(j13)
    up.tick(time.time() + 30); assert len(msgs(s)) == n, "도는 고치기 일이 있으면 잠깐 기다림"
    up.tick(time.time() + appupdate.ASK_MAX + 1); assert "열한 번째" in msgs(s)[-1]["text"], "너무 오래 돌면 기다리지 않고 묻는다"
    s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0); up.tick(); wait_idle(up)
    s.x("UPDATE jobs SET status='done' WHERE id=?", (q,))

    # 11. 설치 멈춤(.install-hold)이 걸리면 카드에 그렇게 적고, 안 고르면 넣지 않고, 고르면 멈춤을 넘어(PLOP_OWNER=1) 넣는다
    owner_sh = os.path.join(d, "owner.sh")
    open(owner_sh, "w").write('[ "$PLOP_OWNER" = 1 ] && echo "4/4 아이폰에 넣었어요." > "%s"\n' % res)
    up.targets = {t["key"]: t for t in T(owner_sh)}
    open(os.path.join(d, "lock"), "w").write("x")
    j14 = job("열두 번째"); touch("M.swift"); up.job_done(j14)
    up.tick(time.time() + 30); ask = msgs(s)[-1]
    assert "멈춰 두었어요" in ask["text"] and "분 뒤 바로 넣어요" not in ask["text"], ask["text"]
    s.x("UPDATE msgs SET expires=? WHERE id=?", (time.time() - 1, ask["id"]))
    up.tick(); assert not up.busy and not up.st()["queue"], "멈춤 중엔 저절로 넣지 않음"
    re_ = msgs(s)[-1]; assert "넣지 않았어요" in re_["text"] and '"지금 넣기"' in re_["options"], re_["text"]
    s.msg_reply("update", "지금 넣기", reply_to=re_["id"], option=0)
    up.tick(); wait_idle(up)
    last = msgs(s)[-1]["text"]; assert "새 판을 넣었어요" in last and "열두 번째" in last, last
    os.remove(os.path.join(d, "lock"))

    # 15. (12-03) 컴파일러 글은 쉬운 말로, 다른 길로 새 판이 들어가면 실패 카드는 저절로 닫힘
    code_sh = os.path.join(d, "code.sh")
    with open(code_sh, "w") as f:
        f.write("printf \"앱을 만들다 멈췄어요. 이유: type 'MacActions' has no member 'find'\\n\" > \"%s\"\n" % res)
    up.targets = {t["key"]: t for t in T(code_sh)}
    j15 = job("열세 번째"); touch("N.swift"); up.job_done(j15)
    up.tick(time.time() + 30); s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0)
    up.tick(); wait_idle(up)
    card = msgs(s)[-1]
    # (12-03 owner) 코드 오류는 '다시 해 보기' 없이 조용한 알림. 다시 해도 같은 데서 멈추고 앱 담당 작업과 부딪치므로
    assert "MacActions" not in card["text"] and "맞지 않는 곳" in card["text"] and "저절로 넣어요" in card["text"], card["text"]
    assert card["status"] != "waiting" and not card["options"], card
    assert not up.st()["retry"] and [x["when"] for x in up.st()["later"]] == ["fixed"]
    up.tick(); assert not up.busy and not up.st()["queue"], "원본이 다시 고쳐지기 전에는 다시 넣지 않음"
    time.sleep(2.1)
    with open(res, "w") as f:
        f.write("4/4 아이폰에 넣었어요.")   # 손으로 돌린 설치가 됨
    up.tick()
    assert not up.st()["later"], "다른 길로 새 판이 들어가면 그만 기다림"

    # 16. (12-03) 앱 담당 표시(.owner-editing)가 살아 있으면 넣기를 시작하지 않고, 지우면 차례대로 넣는다
    owner = os.path.join(d, "owner-editing")
    tt = T(ok_sh)
    for t in tt:
        t["owner"] = owner
    up.targets = {t["key"]: t for t in tt}
    open(owner, "w").write(str(time.time()))
    j16 = job("열네 번째"); touch("O.swift"); up.job_done(j16)
    up.tick(time.time() + 30); s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0)
    up.tick(); assert not up.busy and up.st()["queue"] == ["a"], "앱 담당이 고치는 중이면 줄에서 기다림"
    note = msgs(s)[-1]; assert "앱 담당" in note["text"] and not note["options"], note["text"]
    n0 = len(msgs(s)); up.tick(); assert len(msgs(s)) == n0, "기다린다는 알림은 한 번만"
    old_t = time.time() - appupdate.OWNER_STALE - 5
    os.utime(owner, (old_t, old_t))
    assert not up.owner_busy("a"), "오래 새로 쓰이지 않은 표시는 낡은 것"
    open(owner, "w").write(str(time.time()))
    os.remove(owner)
    up.tick(); wait_idle(up)
    last = msgs(s)[-1]["text"]; assert "새 판을 넣었어요" in last, last
    # 코드 오류가 아니어도 앱 담당이 고치는 중에 실패하면 단추 없이
    open(owner, "w").write(str(time.time()))
    up.busy = "a"; up._report("a", time.time(), False, "앱을 만들다 멈췄어요. 이유: 아이폰을 못 찾음")
    last = msgs(s)[-1]; assert "앱 담당이 원본을 고치는 중" in last["text"] and not last["options"], last["text"]
    os.remove(owner)
    # 앱 담당이 아닐 때 코드 오류 아닌 실패는 예전처럼 '다시 해 보기'
    up.busy = "a"; up._report("a", time.time(), False, "앱을 만들다 멈췄어요. 이유: 아이폰을 못 찾음")
    last = msgs(s)[-1]; assert '"다시 해 보기"' in (last["options"] or ""), last

    # 17. (12-03 사용자 "지금 넣기 하면 꼬일 때가 있다")
    mark = os.path.join(d, "installed")
    same_sh = os.path.join(d, "same.sh")
    with open(same_sh, "w") as f:
        f.write('echo "이미 최신 판이 들어 있어요(판 1). 다시 넣지 않았어요." > "%s"\n' % res)
    mark_sh = os.path.join(d, "mark.sh")   # 넣고 표시를 남기는 설치(짓기 시작한 때로)
    with open(mark_sh, "w") as f:
        f.write('t=$(date +%%s); sleep 2.5; echo "4/4 아이폰에 넣었어요." > "%s"; echo 1 > "%s"; touch -t $(date -r $t +%%Y%%m%%d%%H%%M.%%S) "%s"\n' % (res, mark, mark))
    def use(sh):
        tt = T(sh)
        for t in tt:
            t["mark"] = mark; t["same"] = "이미 최신 판이 들어 있어요"
        up.targets = {t["key"]: t for t in tt}
    for box in ("retry", "asks"):
        st = up.st(); st[box] = {}; up.save(st)
    st = up.st(); st["later"] = []; up.save(st)
    # 17a. 원본이 막 바뀌는 중이면 조용해질 때까지 기다린다
    use(ok_sh); appupdate.QUIET = 60
    j17 = job("열다섯 번째"); touch("Q.swift"); up.job_done(j17)
    up.tick(time.time() + 30); s.msg_reply("update", "지금 넣기", reply_to=msgs(s)[-1]["id"], option=0)
    up.tick(); assert not up.busy and up.st()["queue"] == ["a"], "막 바뀐 원본은 기다림"
    up.tick(time.time() + 61); wait_idle(up)
    assert "새 판을 넣었어요" in msgs(s)[-1]["text"]
    appupdate.QUIET = 0
    # 17b. 같은 원본이 이미 들어 있으면 "이미 최신 판"으로 알리고 성공으로 친다(못 넣었어요·다시 해 보기 없음)
    use(same_sh)
    st = up.st(); up._enqueue(st, ["a"]); up.save(st)
    up.tick(); wait_idle(up)
    last = msgs(s)[-1]; assert "이미 최신 판이 들어 있어서 다시 넣지 않았어요" in last["text"] and not last["options"], last["text"]
    # 17c. 넣는 동안 또 고친 것이 생기면 묻지 않고 한 번 더 넣는다(AGAIN_MAX 번까지)
    use(mark_sh)
    st = up.st(); up._enqueue(st, ["a"]); up.save(st)
    up.tick()
    time.sleep(1.8); touch("R.swift")            # 짓는 중에 고침
    j17c = job("넣는 중에 끝난 일"); up.job_done(j17c)
    wait_idle(up)
    up.tick(time.time() + 30)
    assert not [m for m in msgs(s) if m["status"] == "waiting" and "넣는 중에 끝난 일" in m["text"]], ("넣는 중인 앱은 다시 묻지 않음", up.st(), [m["text"] for m in msgs(s)[-3:]], open(mark).read(), os.path.getmtime(mark), os.path.getmtime(os.path.join(app, "R.swift")))
    assert up.st()["queue"] == ["a"] or up.busy == "a", (up.st()["queue"], up.busy)
    up.tick(); wait_idle(up)
    assert not up.st()["queue"], "바뀐 것이 없으면 그만"
    # 17d. 묻는 동안 같은 원본이 이미 들어갔으면 카드를 닫는다
    j17d = job("이미 들어간 일"); touch("S.swift"); up.job_done(j17d)
    up.tick(time.time() + 30)
    card = msgs(s)[-1]; assert card["status"] == "waiting", card["text"]
    time.sleep(1.1)
    open(mark, "w").write("2")                      # 앱 담당이 손으로 넣음(그 뒤 원본 안 바뀜)
    up.tick()
    card = s.q("SELECT * FROM msgs WHERE id=?", (card["id"],))[0]
    assert card["status"] == "expired" and not up.st()["asks"], card["status"]
    assert "이미 들어가 있어요" in msgs(s)[-1]["text"]
    # 17e. 같은 앱을 묻는 카드가 둘이면 하나에 답하면 다른 하나는 닫힌다
    use(ok_sh)
    st = up.st()
    m1 = up.say("카드1", appupdate.ASK); m2 = up.say("카드2", appupdate.ASK)
    st["asks"] = {str(m1): ["a"], str(m2): ["a"]}; up.save(st)
    s.msg_reply("update", "지금 넣기", reply_to=m1, option=0)
    up.tick(); wait_idle(up)
    assert s.q("SELECT status FROM msgs WHERE id=?", (m2,))[0]["status"] == "expired" and not up.st()["asks"]

assert appupdate.reason("a\n앱을 만들다 멈췄어요. 이유:\n  - x\n자주") == "앱을 만들다 멈췄어요. 이유: - x"
print("appupdate_test ok")
