"""talkthread-1203 시험: 대화 말풍선에 이어진 줄이 붙는가. 쓰기: python3 test_talkthread.py <plop 폴더> <db 경로>"""
import sys, json, os, tempfile
PLOP = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)
import store as S, dispatch as D
if len(sys.argv) > 2:
    st = S.Store(sys.argv[2])
else:   # polish5-1210: 인자 없이 돌리면 임시 DB 에 줄·일·말을 만들어 혼자 돈다
    st = S.Store(os.path.join(tempfile.mkdtemp(prefix="talkthread-"), "plop.db"))
    D.ensure(st)
    _t = D.new_thread(st, "시험 줄")
    _tid = _t["id"] if isinstance(_t, dict) else int(_t)
    D.attach(st, "talk", st.add_talk("me", "줄에 붙은 앞 말"), _tid)
    D.attach(st, "job", st.add_job(None, "시험 일", "시험 일", "code", []), _tid)
ok = fail = 0
def check(c, what):
    global ok, fail
    print(("PASS " if c else "FAIL ") + what)
    ok += bool(c); fail += (not c)

D.ensure(st)
lst = st.talk_list(60)
with_th = [d for d in lst if d.get("thread")]
check(len(with_th) > 0, "최근 대화 %d개 가운데 %d개에 줄이 붙음" % (len(lst), len(with_th)))
d = with_th[-1]
check(set(d["thread"]) == {"id", "title", "project"}, "줄 모양 {id,title,project}: %r" % d["thread"])
# 붙지 않은 말은 thread 가 없다
tid0 = st.add_talk("me", "시험 말풍선(줄 없음)")
d0 = [x for x in st.talk_list(5) if x["id"] == tid0][0]
check("thread" not in d0, "줄에 안 붙은 말은 thread 없음")
# 줄에 붙이면 talk_thread 사건이 나가고 목록에도 붙는다
evs = []
st.emitters.append(lambda e, x: evs.append((e, x)))
th = st.q("SELECT id, title, project FROM threads ORDER BY id DESC LIMIT 1")[0]
D.attach(st, "talk", tid0, th["id"])
check(any(e == "talk_thread" and x["id"] == tid0 and x["thread"]["id"] == th["id"] for e, x in evs), "붙일 때 talk_thread 사건")
d1 = [x for x in st.talk_list(5) if x["id"] == tid0][0]
check(d1.get("thread", {}).get("id") == th["id"], "붙인 뒤 목록에 줄")
# set_talk 사건에도 줄
evs.clear()
st.set_talk(tid0, "고친 글", done=True, quiet=True)
check(any(e == "talk" and x.get("thread", {}).get("id") == th["id"] for e, x in evs), "set_talk 사건에 줄")
# 일을 가리키는 알림(trace.jobs)은 그 일의 줄
j = st.q("SELECT ref, thread FROM thread_items WHERE kind='job' ORDER BY rowid DESC LIMIT 1")[0]
tid2 = st.add_talk("hub", "일로 맡겼어요 · 시험", extra={"trace": {"to": "task", "jobs": [{"id": j["ref"], "title": "x"}]}})
d2 = [x for x in st.talk_list(5) if x["id"] == tid2][0]
check(d2.get("thread", {}).get("id") == j["thread"], "일로 맡김 알림은 그 일의 줄")
json.dumps(st.talk_list(60), ensure_ascii=False)
check(True, "목록 JSON 으로 보낼 수 있음")
print("%d 통과, %d 실패" % (ok, fail))
sys.exit(1 if fail else 0)
