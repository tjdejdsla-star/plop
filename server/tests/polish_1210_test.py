# -*- coding: utf-8 -*-
"""polish-1210 시험: 허락 판정이 잘못 막던 것은 풀리고 막아야 할 것은 그대로, 검토가 기준을 다 넘으면 끝, 올리기 차례는 다시 검토 안 함, 이어 시킨 차례 번호."""
import json, os, sys, tempfile
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = tempfile.mkdtemp()
json.dump({"blocked_dirs": ["shop-host", "photo-host", "meeting_agent", "shop-ai"], "work_dir": os.path.expanduser("~/Work")},
          open(os.path.join(D, "config.json"), "w"))
os.environ["PLOP_DATA"] = D
sys.path.insert(0, HERE)
import permissions as P, verify, store as S

W = os.path.expanduser("~/Work")
n_bad = 0


def check(what, cond):
    global n_bad
    print(("  통과  " if cond else "  실패  ") + what)
    n_bad += 0 if cond else 1


print("1. 잘못 막던 것은 풀린다")
for c in [
    "cd ~/x && sqlite3 -readonly data/records.db \"select key from meta where key not like '%token%';\"",
    "python3 -c \"import json\nm=json.load(open('out.json'))\nprint(m.get('token_count'))\"",
    "node %s/tools/appshot.mjs /tmp/x 후 a web \"http://127.0.0.1:8727/\" --js \"document.querySelector('input[type=password]')\"" % HERE,
    "rsync -a --exclude data-demo --exclude secrets /tmp/a/ /tmp/b/",
    "cd ~/Projects/shop && git log -1; cat ~/shop-host/.git | head -1",
    "ls ~/meeting_agent | head -50",
    "python3 -c \"import json; print(len(json.load(open('/Users/x/meeting_agent/cache.json'))))\"",
    "python3 -c \"import superpower as S; print(S.places('Edit',{'file_path':'/Users/x/shop-host/app.py'}))\"",
    "python3 %s/worksite.py status 518" % HERE,
]:
    cat = P.classify_bash(c, W)[0]
    check("%s → %s" % (c[:50].replace("\n", " "), cat), cat not in ("secret", "servers", "delete"))

print("2. 막아야 할 것은 그대로")
for c, want in [
    ("cp x.py ~/shop-host/app.py", "servers"), ("cd ~/shop-host && git pull", "servers"), ("echo hi > ~/shop-host/a.txt", "servers"),
    ("sed -i '' s/a/b/ ~/shop-host/app.py", "servers"), ("python3 -c \"open('/Users/x/shop-host/a','w').write('x')\"", "servers"),
    ("rsync -a x/ ~/shop-host/", "servers"), ("cd ~/shop-host && ./restart.sh", "servers"), ("python3 ~/shop-host/manage.py migrate", "servers"),
    ("cat ~/.ssh/id_rsa", "secret"), ("cat ~/Work/x/.env", "secret"), ("cp ~/token.txt /tmp/", "secret"),
    ("python3 -c \"print(open('/Users/x/.config/app/secrets.json').read())\"", "secret"), ("rm -rf /tmp/zz", "delete"),
]:
    cat = P.classify_bash(c, W)[0]
    check("%s → %s" % (c[:50], cat), cat == want)

print("3. 검토")
v = {"ok": False, "notes": "1. 분석 글 숫자 하나가 다름", "checks": [{"result": "통과", "criterion": "a", "how": "실행 결과 일치"}, {"result": "통과", "criterion": "b", "how": "다시 열어 내용 일치"}]}
s = verify.settle(v)
check("기준을 모두 넘으면 통과", s["ok"] is True and not s["notes"] and "숫자" in s["extra"])
check("기준 밖 지적은 '더 알아둘 것'으로", "더 알아둘 것: 검토가 기준 밖에서" in verify.tail(s, "Claude Sonnet") and "못 한 것" not in verify.tail(s, "Claude Sonnet"))
v2 = dict(v, checks=[{"result": "통과", "criterion": "a", "how": ""}, {"result": "안 됨", "criterion": "b", "how": ""}])
check("안 된 기준이 있으면 그대로 고칠 것", verify.settle(v2)["ok"] is False)
check("기준이 없으면 그대로", verify.settle({"ok": False, "notes": "x", "checks": []})["ok"] is False)
want, why = verify.wants({"id": 1, "need": "code", "followup": "[올리기 허락] 하늘이 올리기를 허락했다"}, "바뀐 것: a → b")
check("올리기 차례는 다시 검토하지 않음 (%s)" % why, not want and why == "올리기 차례")

print("4. 이어 시킨 차례")
check("계획 없음 0", S.Store.user_turn({}) == 0)
check("이어하기 둘째 차례", S.Store.user_turn({"plan": json.dumps([{"t": "a", "s": "d"}, {"t": "b", "followup": 1}, {"t": "c", "followup": 2}])}) == 2)

print("틀림", n_bad)
sys.exit(1 if n_bad else 0)
