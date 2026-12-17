#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""sched2-1211: 격주·n째 주·시간 구간·다른 나라 시각(475·476), 프로젝트(477), 조용한 같은 줄(479), 횟수·언제까지(480),
돌리기 전 살피기(483), 차례 기록(486), 일·줄 머리(487), 안 도는 까닭(488), Mac 정기 작업(491), 답 없는 물음 건너뛰기(499).
진짜 AI·바깥·launchd 없음. python3 tests/sched2_1211_test.py"""
import json, os, plistlib, sys, tempfile, threading, time, types
from datetime import datetime, timedelta, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="sched2-1211-"))
os.makedirs(T + "/data")
os.makedirs(T + "/LA")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SITE_FETCH="0",
                  HUB_SCHED_TICK="3600", HUB_SCHED_ASK_SKIP="60", HUB_LAUNCH_DIR=T + "/LA")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store, dispatch, schedule, when  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


print("1. 때 읽기 (475·476)")
now = datetime(2026, 12, 11, 10, 0)   # 금요일
h = when.find("격주 월요일 오전 9시에 주간 회의록 정리해 줘", now)
check("격주 읽기", h and h["rule"]["type"] == "weekly" and h["rule"].get("every") == 2 and h["rest"] == "주간 회의록 정리해 줘", h)
n1 = h["next"]
n2 = when.next_after(h["rule"], n1)
check("격주 다음 차례는 14일 뒤", n1 == datetime(2026, 12, 14, 9, 0) and n2 - n1 == timedelta(days=14), (n1, n2))
check("격주 말", h["say"] == "격주 월요일 오전 9시", h["say"])
h = when.find("3주마다 수요일 10시에 백업 점검해 줘", now)
check("3주마다", h and h["rule"].get("every") == 3 and when.next_after(h["rule"], h["next"]) - h["next"] == timedelta(days=21), h)
h = when.find("매달 셋째 주 금요일 오후 3시에 월간 보고서 써 줘", now)
check("매달 셋째 주 금요일", h and h["rule"] == {"type": "monthly", "nth": 3, "wd": 4, "at": "15:00"} and h["next"] == datetime(2026, 12, 18, 15, 0), h)
check("n째 주 말", h["say"] == "매달 셋째 주 금요일 오후 3시", h["say"])
h2 = when.next_after(h["rule"], h["next"])
check("다음 달 셋째 주 금요일", h2 == datetime(2027, 1, 15, 15, 0), h2)
h = when.find("매달 마지막 주 금요일 오후 5시에 회고 정리해 줘", now)
check("마지막 주 금요일", h and h["next"] == datetime(2026, 12, 25, 17, 0), h)
h = when.find("평일 9시부터 18시까지 30분마다 서버 상태 확인해 줘", now)
check("시간 구간 읽기", h and h["rule"].get("win") == ["09:00", "18:00"] and h["rule"].get("days") == [0, 1, 2, 3, 4] and h["rest"] == "서버 상태 확인해 줘", h)
check("구간 말", h["say"] == "평일 오전 9시~오후 6시 30분마다", h["say"])
fri_late = datetime(2026, 12, 11, 17, 50)
check("구간 끝나면 다음 평일 아침", when.next_after(h["rule"], fri_late) == datetime(2026, 12, 14, 9, 0), when.next_after(h["rule"], fri_late))
check("구간 안이면 그대로", when.next_after(h["rule"], datetime(2026, 12, 11, 10, 0)) == datetime(2026, 12, 11, 10, 30))
check("구간 앞이면 시작에", when.next_after(h["rule"], datetime(2026, 12, 14, 6, 0)) == datetime(2026, 12, 14, 9, 0))
h = when.find("매일 오후 1시부터 5시까지 1시간마다 메일 확인해 줘", now)
check("오후 1시부터 5시(끝은 오후로)", h and h["rule"].get("win") == ["13:00", "17:00"], h)
h = when.find("뉴욕 시간 매일 오전 9시에 시장 요약해 줘", now)
check("다른 나라 시각 읽기", h and h["rule"].get("tz") == "America/New_York" and h["rest"] == "시장 요약해 줘", h)
from zoneinfo import ZoneInfo  # noqa: E402
there = h["next"].astimezone(ZoneInfo("America/New_York"))
check("뉴욕 오전 9시에 맞춤", (there.hour, there.minute) == (9, 0) and h["next"] > now, (h["next"], there))
check("다른 나라 말", h["say"] == "매일 오전 9시 (뉴욕 시간)", h["say"])
h = when.find("UTC 기준 내일 9시에 서버 로그 정리해 줘", now)
u = h and h["next"].astimezone(timezone.utc)
check("한 번짜리도 UTC 로", h and h["rule"]["type"] == "once" and (u.hour, u.minute) == (9, 0) and "UTC 시간 오전 9시" in h["say"], h)
check("보통 말은 그대로", when.find("내일 아침 8시에 메일 정리해 줘", now)["say"].startswith("내일"))
check("때 없는 격주는 예약 아님", when.find("격주로 회의록 정리하는 법 알려 줘", now) is None)
check("read 도 격주", when.read("격주 화요일 10시", now)["rule"].get("every") == 2)
check("평일 30분마다 (구간 없이)", when.find("평일 30분마다 빌드 확인해 줘", now)["rule"].get("days") == [0, 1, 2, 3, 4])

print("2. 예약: 횟수·언제까지·프로젝트·조용히 (477·479·480)")
st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)
dispatch.add_project(st, "플롭")


class FakeWorker:
    def __init__(self):
        self.lock = threading.Lock()
        self.active = {}
        self.wake = threading.Event()
        self.got = []
        self.cancelled = []

    def _capture_tasks(self, text, pieces, src, want=None, note=None):
        eid = st.add_entry(text, src)
        parts = []
        for raw in pieces:
            jid = st.add_job(eid, raw, raw[:30], "work", [], status="queued", want=want)
            parts.append({"id": jid, "raw": raw, "title": raw[:30], "cat": "work"})
        return parts

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append(text)
        return {"parts": self._capture_tasks(text, [text], src, want)}

    def cancel(self, jid):
        self.cancelled.append(jid)
        st.update_job(jid, status="cancelled")


W = FakeWorker()
sent = []
st.notify = lambda *a, **k: sent.append(a)
routes = []
Bad = type("Bad", (Exception,), {"__init__": lambda self, c, m: Exception.__init__(self, c, m)})
sch = schedule.install(st, W, routes, Bad, tick=3600)
import workmore  # noqa: E402  진짜처럼 workmore(횟수·끝·같은 줄·차례 기록)를 감쌈
schedule.Scheduler.fire = workmore._fire(schedule.Scheduler.fire)
schedule.Scheduler.public = workmore._public(schedule.Scheduler.public)
R = {(p_, m_): f for p_, m_, f in routes}
time.sleep(0.3)


class H:
    def __init__(self, d=None):
        self.d = d or {}

    def body(self):
        return dict(self.d)


got = sch.handle("매일 오전 9시에 뉴스 요약해 줘, 3번만")
it = got["schedule"][0]
check("3번만 → max_runs(workmore 칸)", it.get("max_runs") == 3 and it["left"] == 3 and "3번" not in it["text"], it)
check("만든 말에 3번만", "3번만" in got["say"], got["say"])
got = sch.handle("매주 월요일 9시에 주간 보고 써 줘 다음 달까지")
it = got["schedule"][0]
check("다음 달까지 → until", it.get("until") and "다음 달" not in it["text"], it)
got = sch.handle("매일 9시에 2주 동안 운동 기록 정리해 줘")
check("2주 동안 → until", got["schedule"][0].get("until"), got)
got = sch.handle("내일 9시까지 보고서 써 줘")
check("한 번짜리 마감은 예약 아님(그대로)", got is None, got)
got = sch.handle("매일 오전 10시에 플롭 프로젝트에서 테스트 돌려 줘")
pj = got["schedule"][0]
check("프로젝트 읽기", pj.get("project") == "플롭" and "플롭 프로젝트에서" in got["say"], got)
got = sch.handle("매일 오전 11시에 사이트 새 글 살펴 줘, 바뀐 게 없으면 조용히")
qt = got["schedule"][0]
check("조용히 읽기", qt.get("quiet") is True, qt)

print("3. 차례 돌리기: 횟수 끝·조용히·같은 줄·프로젝트 새 줄 (477·479·480)")
sid = sch.handle("매일 오전 8시에 하루 계획 써 줘, 2번만")["schedule"][0]["id"]
for i in range(2):
    st.x("UPDATE sched SET next=? WHERE id=?", (time.time() - 5, sid))
    st.x("UPDATE jobs SET status='done' WHERE status='queued'")
    sch._due(sch.row(sid), time.time())
r = sch.row(sid)
check("2번 하고 끝", r["runs"] == 2 and r["status"] == "done", dict(r))
n0 = len(W.got)
sch.fire(sch.row(pj["id"]))
pr = sch.row(pj["id"])
jid = json.loads(pr["last_ref"])["jobs"][0]
tid = dispatch.mapped(st, "job", jid)
check("프로젝트 예약은 그 프로젝트 새 줄로", tid and dispatch.thread(st, tid)["project"] == "플롭", (jid, tid))
check("프로젝트 예약은 줄을 잇지 않음(차례마다 새 줄)", not pr["thread"])
sch.fire(sch.row(qt["id"]))
check("조용한 예약은 '변화 없음' 부탁을 붙임", W.got[-1].endswith(schedule.QUIET_TAIL), W.got[-1])
qjid = json.loads(sch.row(qt["id"])["last_ref"])["jobs"][0]
mo = sch._more(qt["id"])
check("조용한 예약은 첫 차례 줄에 이어 감(workmore thread)", mo.get("thread") is True and mo.get("thread_id") == dispatch.mapped(st, "job", qjid), mo)
st.notify = lambda *a, **k: sent.append(a)
st._sched_quiet = None
sch._wrap_quiet()
n_sent = len(sent)
st.notify("done", "사이트 새 글", "변화 없음", {"id": qjid})
check("변화 없음이면 알리지 않음", len(sent) == n_sent and "알리지 않음" in sch.row(qt["id"])["last_note"], sent[-1:])
st.notify("done", "사이트 새 글", "새 글 3개를 찾았어요", {"id": qjid})
check("달라졌으면 알림", len(sent) == n_sent + 1)
st.notify("done", "다른 일", "변화 없음", {"id": 999999})
check("예약 아닌 일은 그대로 알림", len(sent) == n_sent + 2)

print("4. 돌리기 전 살피기·건너뛴 차례는 횟수에 안 셈 (483·480)")
fp = T + "/watch.txt"
open(fp, "w").write("a")
ck = sch.handle("매일 오전 7시에 %s 파일이 바뀌었으면 요약해 줘, 3번만" % fp)["schedule"][0]
check("파일 살피기 읽기", ck.get("checks") == {"file": fp} and fp in ck["text"], ck)
n0 = len(W.got)
sch.fire(sch.row(ck["id"]))
check("처음은 한다", len(W.got) == n0 + 1)
st.x("UPDATE jobs SET status='done' WHERE status='queued'")
note = sch.fire(sch.row(ck["id"]))
check("안 바뀌면 건너뜀", len(W.got) == n0 + 1 and "바뀐 것이 없어" in note, note)
time.sleep(0.05)
open(fp, "w").write("bb")
os.utime(fp, (time.time() + 5, time.time() + 5))
sch.fire(sch.row(ck["id"]))
check("바뀌면 한다", len(W.got) == n0 + 2)
st.x("UPDATE jobs SET status='done' WHERE status='queued'")
check("건너뛴 차례는 횟수에 안 셈", sch.row(ck["id"])["runs"] == 2 and sch.row(ck["id"])["status"] == "on")
up = T + "/page.html"
open(up, "w").write("v1")
uk = sch.handle("매일 오후 2시에 https://example.com/price 페이지가 바뀌면 알려 줘")["schedule"][0]
check("주소 살피기 읽기", uk.get("checks") == {"url": "https://example.com/price"}, uk)
sid_u = sch.add("가격 페이지 살펴 줘", {"type": "daily", "at": "14:00"}, datetime.now() + timedelta(hours=1), "매일 오후 2시")["id"]
sch.extend(sid_u, checks={"url": "file://" + up})
n0 = len(W.got)
sch.fire(sch.row(sid_u))
sch.fire(sch.row(sid_u))
check("주소 안 바뀌면 건너뜀", len(W.got) == n0 + 1)
open(up, "w").write("v2")
sch.fire(sch.row(sid_u))
check("주소 바뀌면 한다", len(W.got) == n0 + 2)

print("5. 차례 기록·까닭·머리 (486·487·488)")
runs = R[(r"/schedule/(\d+)/runs", "GET")](H(), {}, str(ck["id"]))
items = runs["items"]
check("차례 기록(workmore 꼴 + 상태)", len(items) == 3 and items[1].get("skipped") and items[-1]["jobs"] and runs["retry"].endswith("/run")
      and runs["runs"] == items and runs["max_runs"] == 3 and runs["count"] == 3, runs)
check("기록에 일 상태", items[-1]["jobs"][0]["status"] == "done" and items[-1]["ok"], items[-1])
sch.set_status(ck["id"], "paused")
why = R[(r"/schedule/(\d+)/why", "GET")](H(), {}, str(ck["id"]))
check("멈춘 까닭", "멈춰 둔" in why["say"], why)
sch.set_status(ck["id"], "on")
why = sch.why_not(ck["id"])
check("켜져 있으면 다음 차례", "다음 차례" in why["say"], why)
st.x("UPDATE sched SET status='done', next=NULL WHERE id=?", (sid,))
check("횟수 끝난 까닭", "2번을 다 해서" in sch.why_not(sid)["say"], sch.why_not(sid))
check("말로 묻기", "다음 차례" in sch.command("%d번 예약 왜 안 돌아?" % ck["id"]), sch.command("%d번 예약 왜 안 돌아?" % ck["id"]))
jlast = json.loads(sch.row(ck["id"])["last_ref"])["jobs"][0]
pub = st.job_public(st.job(jlast))
check("일 머리 '3번 예약 · 매일 …'", pub.get("sched", {}).get("id") == ck["id"] and pub["sched"]["say"].startswith("%d번 예약 · 매일" % ck["id"]), pub.get("sched"))
tq = sch._more(qt["id"])["thread_id"]
tp = dispatch.thread_public(st, dispatch.thread(st, tq))
check("줄 머리", tp.get("sched", {}).get("id") == qt["id"], tp.get("sched"))

print("6. 답 없는 물음은 그 차례만 건너뜀 (499)")
sid9 = sch.add("서버 점검해 줘", {"type": "daily", "at": "06:00"}, datetime.now() + timedelta(hours=1), "매일 오전 6시")["id"]
sch.fire(sch.row(sid9))
j9 = json.loads(sch.row(sid9)["last_ref"])["jobs"][0]
aid = st.x("INSERT INTO asks(job_id,kind,title,status,created) VALUES(?,?,?,?,?)", (j9, "perm", "허락", "pending", time.time() - 120))
sch._ask_timeout()
a = st.q("SELECT status FROM asks WHERE id=?", (aid,))[0]
check("물음 닫고 일 멈춤", a["status"] != "pending" and j9 in W.cancelled, (dict(a), W.cancelled))
check("까닭을 기록", "답이 없어" in sch.row(sid9)["last_note"] and sch.runs(sid9)[0].get("skipped"))
s10 = sch.add("한 번 정리해 줘", {"type": "once"}, datetime.now() + timedelta(hours=1), "곧")["id"]
sch.fire(sch.row(s10))
j10 = json.loads(sch.row(s10)["last_ref"])["jobs"][0]
st.x("INSERT INTO asks(job_id,kind,title,status,created) VALUES(?,?,?,?,?)", (j10, "perm", "허락", "pending", time.time() - 120))
sch._ask_timeout()
check("한 번짜리는 기다림", j10 not in W.cancelled)

print("7. API: times·quiet·checks·project (477·479·480·483)")
nw = R[(r"/schedule", "POST")](H({"text": "매일 아침 9시에 서버 살펴 줘", "quiet": True, "project": "플롭"}), {})
check("만들 때 칸", nw["item"]["quiet"] and nw["item"]["project"] == "플롭", nw)
ed = R[(r"/schedule/(\d+)", "POST")](H({"quiet": False, "project": None, "checks": {"url": "https://example.com", "x": 1}}), {}, str(nw["item"]["id"]))
check("고칠 때 떼기·살피기", not ed["item"].get("quiet") and ed["item"]["project"] is None
      and ed["item"]["checks"] == {"url": "https://example.com"}, ed)
for bad_body, code in (({"project": "없는프로젝트"}, 404), ({"checks": {"url": "ftp://x"}}, 400)):
    try:
        R[(r"/schedule/(\d+)", "POST")](H(bad_body), {}, str(nw["item"]["id"]))
        check("막기 %s" % bad_body, False)
    except Bad as e:
        check("막기 %s" % bad_body, e.args[0] == code, e.args)

print("8. Mac 정기 작업 (491)")
plistlib.dump({"Label": "app.plop.tidy", "ProgramArguments": ["/usr/bin/python3", "/x/tools/tidy.py"], "StartCalendarInterval": {"Hour": 3, "Minute": 0}},
              open(T + "/LA/app.plop.tidy.plist", "wb"))
plistlib.dump({"Label": "app.plop.server", "ProgramArguments": ["/bin/sh", "/x/run.sh"], "KeepAlive": True}, open(T + "/LA/app.plop.server.plist", "wb"))
plistlib.dump({"Label": "app.plop.netwatch", "ProgramArguments": ["/x/netwatch.sh"], "StartInterval": 600}, open(T + "/LA/app.plop.netwatch.plist", "wb"))
plistlib.dump({"Label": "local.other", "Program": "/x"}, open(T + "/LA/local.other.plist", "wb"))
calls = []


def fake_lc(args):
    calls.append(list(args))
    out = "PID\tStatus\tLabel\n123\t0\tapp.plop.server\n-\t0\tapp.plop.tidy\n" if args[0] == "list" else ""
    return types.SimpleNamespace(returncode=0, stdout=out, stderr="")


schedule.LAUNCHCTL = fake_lc
items = R[(r"/schedule/mac", "GET")](H(), {})["items"]
lab = {x["label"]: x for x in items}
check("plop 쪽만 셋", set(lab) == {"app.plop.tidy", "app.plop.server", "app.plop.netwatch"}, list(lab))
check("때·상태 말", lab["app.plop.tidy"]["say"] == "매일 오전 3시" and lab["app.plop.tidy"]["on"] and lab["app.plop.netwatch"]["say"] == "10분마다"
      and not lab["app.plop.netwatch"]["on"] and lab["app.plop.server"]["running"] and lab["app.plop.server"]["keep"], items)
check("무엇은 파일 이름만", lab["app.plop.tidy"]["what"] == "tidy.py", lab["app.plop.tidy"])
try:
    R[(r"/schedule/mac", "POST")](H({"label": "app.plop.server", "action": "pause"}), {})
    check("plop 자신은 못 멈춤", False)
except Bad as e:
    check("plop 자신은 못 멈춤", e.args[0] == 403)
calls.clear()
out = R[(r"/schedule/mac", "POST")](H({"label": "app.plop.tidy", "action": "pause"}), {})
check("멈추기 = disable + bootout", out["ok"] and [c[0] for c in calls if c[0] != "list"] == ["disable", "bootout"], calls)
calls.clear()
out = R[(r"/schedule/mac", "POST")](H({"label": "app.plop.netwatch", "action": "resume"}), {})
check("다시 켜기 = enable + bootstrap", out["ok"] and [c[0] for c in calls if c[0] != "list"] == ["enable", "bootstrap"]
      and calls[-1][-1].endswith("app.plop.netwatch.plist"), calls)
try:
    R[(r"/schedule/mac", "POST")](H({"label": "local.other", "action": "pause"}), {})
    check("다른 작업은 없음", False)
except Bad as e:
    check("다른 작업은 없음", e.args[0] == 404)

print("통과 %d" % ok_n)
