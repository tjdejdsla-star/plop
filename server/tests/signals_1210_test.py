#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""signals-1210: 바깥 신호로 먼저 시작. 임시 폴더·가짜 gh·가짜 연결 AI·가짜 일꾼만 쓴다:  python3 tests/signals_1210_test.py"""
from __future__ import annotations
from _tools import check
import json, os, sys, tempfile, time, types

os.environ.setdefault("PLOP_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True


T = os.path.realpath(tempfile.mkdtemp(prefix="signals1210-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=T + "/Work", PLOP_PROBE="0",
                  PLOP_SELF_RESTART="0", PLOP_SIGNALS="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True},
           "signals": {"server": {"targets": [  # 지켜볼 서버는 설정에서 (기본은 빈 목록)
               {"id": "shop", "label": "SHOP", "url": "http://127.0.0.1:8711/", "project": "SHOP"},
               {"id": "notebook", "label": "책장", "url": "http://127.0.0.1:8700/", "project": "SHOP"}]}}},
          open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import dispatch, flow, schedule, signals, store  # noqa: E402

st = store.Store(T + "/data/plop.db")
dispatch.ensure(st)
flow.ensure(st)
signals.ensure(st)


class W:
    def __init__(self):
        self.got = []

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append((text, src, mode))
        jid = st.x("INSERT INTO jobs(title,status,created) VALUES(?,?,?)", ("신호 일", "queued", time.time()))
        return {"parts": [{"id": jid, "title": "신호 일"}]}


w = W()
signals._S.update(store=st, worker=w)
signals.wrap_flow(st)
signals.wrap_schedule()


def th(tid):
    return dispatch.thread(st, tid)


def items(tid):
    return [i for i in dispatch.thread_items(st, tid) if i.get("kind") == "talk"]


# ---------------------------------------------------------------- 서버
c = signals.conf(st)[0]["server"]
up = {"v": True}
signals.tick_server(st, c, ok=lambda u: up["v"])
check("켜져 있으면 아무 신호 없음", not st.q("SELECT 1 FROM signals"))
up["v"] = False
signals.tick_server(st, c, ok=lambda u: up["v"])
check("한 번 응답 없음은 아직 신호 아님", not st.q("SELECT 1 FROM signals"))
signals.tick_server(st, c, ok=lambda u: up["v"])
sg = [dict(r) for r in st.q("SELECT * FROM signals")]
check("두 번 잇달아 없으면 서버마다 신호(SHOP·책장)", len(sg) == 2 and all(s["source"] == "server" for s in sg), sg)
s1 = sg[0]
p = flow.phase(st, th(s1["thread"]))
check("신호 줄은 내 차례, need.kind=signal", p["phase"] == "me" and p["need"]["kind"] == "signal", p)
check("맡기기·넘어가기 단추, 믿는 곳이라 '늘 맡기기' 없음", [a["id"] for a in p["need"]["acts"]] == ["go", "skip"], p["need"]["acts"])
check("묻는 말에 서버 이름과 시각", "SHOP 서버가" in p["need"]["text"] and "쯤부터" in p["need"]["text"], p["need"]["text"])
check("줄 이름이 무엇인지 바로 보임", th(s1["thread"])["title"] == "SHOP 서버 꺼짐", th(s1["thread"]))
check("줄에 plop 말 한 줄", any("서버 · " in i["text"] for i in items(s1["thread"])), items(s1["thread"]))
check("가벼운 inbox 후보에도 들어감", s1["thread"] in [r["id"] for r in flow._candidates(st)])
d = dispatch.thread_public(st, th(s1["thread"]))
check("줄 목록 행도 내 차례", d.get("phase") == "me" and d.get("need", {}).get("kind") == "signal", d.get("phase"))
signals.tick_server(st, c, ok=lambda u: up["v"])
check("계속 꺼져 있어도 신호는 한 번만", st.q("SELECT COUNT(*) c FROM signals")[0]["c"] == 2)
up["v"] = True
signals.tick_server(st, c, ok=lambda u: up["v"])
r1 = signals.row(st, s1["id"])
check("다시 켜지면 카드가 내려감(gone)", r1["state"] == "gone" and flow.phase(st, th(s1["thread"]))["phase"] != "me", r1)
check("줄에 '다시 켜졌어요' 한 줄", any("다시 켜졌어요" in i["text"] for i in items(s1["thread"])))

up["v"] = False
signals.tick_server(st, c, ok=lambda u: up["v"]); signals.tick_server(st, c, ok=lambda u: up["v"])
again = [dict(r) for r in st.q("SELECT * FROM signals WHERE source='server' AND state='new'")]
check("하루 안에 또 꺼지면 같은 줄에 이어 쌓임", len(again) == 2 and again[-1]["thread"] in (s1["thread"], sg[1]["thread"])
      and {a["thread"] for a in again} == {s1["thread"], sg[1]["thread"]}, again)
check("다시 내 차례", flow.phase(st, th(s1["thread"]))["phase"] == "me")
up["v"] = True
signals.tick_server(st, c, ok=lambda u: up["v"])

# ---------------------------------------------------------------- GitHub
ago = lambda m: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - m * 60))


def ci(n, how, branch="main", m=90, name="CI", **kw):
    """m 분 전에 끝난 실행 하나. how 가 없으면 도는 중."""
    return dict({"id": n, "status": "completed" if how else "in_progress", "conclusion": how or None, "name": name, "head_branch": branch,
                 "event": "push", "head_sha": "c%06d" % n, "updated_at": ago(m), "html_url": "https://github.com/x/actions/runs/%d" % n}, **kw)


runs = {"me/app": [ci(1, "failure")], "other/lib": []}
pushed = {}   # 저장소마다 마지막으로 무엇이 올라온 때(몇 분 전). 없으면 두 시간 전


def gh(args):
    a = args[0]
    if a == "user":
        return {"login": "me"}
    if a.startswith("user/repos"):
        return [{"full_name": k, "default_branch": "main", "pushed_at": ago(pushed.get(k, 120))} for k in runs]
    if a.startswith("search/"):   # sig3-1211(492) 새 종류(이슈·배정·리뷰)는 이 시험에서 없음
        return {"items": []}
    if "/issues" in a or a.startswith("issues?"):
        return []
    assert "runs?branch=main&" in a, a
    return {"workflow_runs": runs[a.split("repos/")[1].split("/actions")[0]]}


check("새로 깐 plop 은 GitHub 지켜보기가 꺼진 채", st.get("born") and signals.conf(st)[0]["github"]["on"] is False)
_born = st.get("born")
st.x("DELETE FROM kv WHERE k='born'")   # 예전 판이 만든 자료
check("설정을 저장한 적 없는 예전 plop 은 켜진 채", signals.conf(st)[0]["github"]["on"] is True)
_again = store.Store(T + "/data/plop.db")
check("예전 자료를 다시 열어도 새것으로 보지 않음", _again.get("born", None) is None and signals.conf(_again)[0]["github"]["on"] is True)
st.set("born", _born)
signals.set_source(st, "github", on=True)
check("새로 깐 plop 도 켜면 켜짐", signals.conf(st)[0]["github"]["on"] is True)
gc = signals.conf(st)[0]["github"]
signals.tick_github(st, gc, gh=gh)
check("처음 볼 때는 옛 실패로 울리지 않음(기준만)", not st.q("SELECT 1 FROM signals WHERE source='github'"))
runs["me/app"].insert(0, ci(2, ""))
signals.tick_github(st, gc, gh=gh)
check("도는 중인 실행은 기다림", not st.q("SELECT 1 FROM signals WHERE source='github'"))
runs["me/app"][0] = ci(2, "failure", head_sha="abcdef123", html_url="https://github.com/me/app/actions/runs/2")
runs["other/lib"].append(ci(3, "failure", name="Build"))
signals.tick_github(st, gc, gh=gh)
g = {r["who"]: dict(r) for r in st.q("SELECT * FROM signals WHERE source='github'")}
check("새 실패 둘이 신호로", set(g) == {"me/app", "other/lib"}, g)
check("묻는 까닭도 함께", "app 저장소의 원본(main)에서 'CI' 실행이 실패했는데 1시간 넘게 아무도 손대지 않았어요" in g["me/app"]["ask"], g["me/app"]["ask"])
check("내 저장소는 믿는 곳, 남의 저장소는 아님", g["me/app"]["trusted"] == 1 and g["other/lib"]["trusted"] == 0, g)
n2 = signals.need_of(g["other/lib"])
check("남의 저장소 카드엔 '늘 맡기기'와 설명", [a["id"] for a in n2["acts"]] == ["go", "skip", "trust"] and n2.get("note"), n2)
check("맡길 일 글에 저장소·가지·커밋·주소, 이미 고치는 곳이 있는지부터", all(x in g["me/app"]["task"] for x in ("me/app", "main", "abcdef1", "runs/2", "이미 고치고 있는지")), g["me/app"]["task"])
signals.tick_github(st, gc, gh=gh)
check("같은 실패로 또 울리지 않음", st.q("SELECT COUNT(*) c FROM signals WHERE source='github'")[0]["c"] == 2)

# ---------------------------------------------------------------- 맡기기·넘어가기·늘 맡기기
out = signals.go(st, g["me/app"]["id"])
text, src, mode = w.got[-1]
check("맡기기 = 그 줄에 일로(src signal, task)", out and out["job"] and src == "signal" and mode == "task", (out, src, mode))
check("바깥 글은 자료로 감싸 지시를 따르지 않게", signals.DATA_NOTE in text and "----- 바깥 글 -----" in text, text[:300])
tid = g["me/app"]["thread"]
check("일이 그 줄에 묶임", dispatch.mapped(st, "job", out["job"]) == tid)
check("맡긴 뒤엔 신호 카드가 아님", (flow.phase(st, th(tid)).get("need") or {}).get("kind") != "signal")
check("두 번 눌러도 한 번만", signals.go(st, g["me/app"]["id"]) is None and len(w.got) == 1)
sk = signals.fire(st, "hook", "hook:skip", "알림 하나", "알림이 왔어요.", "살펴보기", who="hook")
out = signals.skip(st, sk)
check("넘어가기 = 카드 내림 + 한 줄", out and signals.row(st, sk)["state"] == "skip"
      and any("맡기지 않았어요" in i["text"] for i in items(signals.row(st, sk)["thread"])))
check("이미 풀린 신호(서버 다시 켜짐)는 넘어가기도 없음", signals.skip(st, s1["id"] + 1) is None)
out = signals.trust(st, g["other/lib"]["id"])
check("늘 맡기기 = 목록에 넣고 맡김", out and "other/lib" in signals.conf(st)[1]["github"] and signals.trusted(st, "github", "other/lib"), signals.conf(st)[1])

# ---------------------------------------------------------------- 메일·캘린더
mails = {"v": [{"id": "m1", "from": "옛 메일", "addr": "old@x.com", "subject": "옛것"}]}
ask = lambda kind, prompt, model="haiku": json.dumps(mails["v"] if kind == "mail" else cal["v"], ensure_ascii=False)
mc = signals.conf(st)[0]["mail"]
check("메일·캘린더는 꺼진 채로 시작(사용량)", not mc["on"] and not signals.conf(st)[0]["calendar"]["on"])
signals.tick_mail(st, mc, ask=ask)
check("메일도 처음엔 기준만", not st.q("SELECT 1 FROM signals WHERE source='mail'"))
mails["v"] = [{"id": "m2", "from": "김교감", "addr": "boss@school.kr", "subject": "회의 자료 부탁", "gist": "금요일까지 자료"}]
signals.tick_mail(st, mc, ask=ask)
m = dict(st.q("SELECT * FROM signals WHERE source='mail'")[0])
check("새 메일 신호, 목록 밖이라 믿지 않음", m["trusted"] == 0 and "김교감" in m["ask"] and "초안" in m["ask"], m)
check("메일 일은 보내지 않고 초안까지만", "보내지는 않아요" in m["task"])
signals.set_allow(st, "mail", "@school.kr")
check("@도메인 으로 목록에 넣으면 그 도메인은 믿음", signals.trusted(st, "mail", "boss@school.kr") and not signals.trusted(st, "mail", "x@y.kr"))
cal = {"v": [{"id": "e1", "title": "팀 회의", "start": "14:00", "where": "사무실", "organizer": "me@x"}]}
signals.tick_calendar(st, signals.conf(st)[0]["calendar"], ask=ask)
cg = dict(st.q("SELECT * FROM signals WHERE source='calendar'")[0])
check("곧 있는 일정 신호", "14:00 팀 회의" in cg["ask"] and cg["trusted"] == 1, cg)
said = []
signals.tick_calendar(st, signals.conf(st)[0]["calendar"], ask=lambda kind, prompt, model="haiku": said.append(prompt) or "[]")
check("기본 캘린더만이 아니라 내 캘린더를 모두 본다", "120분 안에" in said[0] and "나머지 캘린더도" in said[0] and "reader" in said[0], said)
signals.tick_calendar(st, signals.conf(st)[0]["calendar"], ask=ask)
check("같은 일정은 한 번만", st.q("SELECT COUNT(*) c FROM signals WHERE source='calendar'")[0]["c"] == 1)
try:
    signals._json_list('[{"error": "MCP server needs to be connected in claude.ai"}]')
    raised = ""
except RuntimeError as e:
    raised = str(e)
check("연결이 풀렸다는 답은 '없음'이 아니라 오류로(다시 연결 안내)", "다시 연결" in raised, raised)
check("이상한 답(JSON 아님)은 조용히 넘어감", signals._json_list("없어요") == [] and signals._json_list('앞말 [{"id":"a"}] 뒷말') == [{"id": "a"}])

# 같은 읽기 계정의 사용 한도는 자동 확인만 늦춘다. 설정을 읽는 동안에는 모델을 부르지 않는다.
from unittest.mock import Mock, patch
import connectors, diag, engines

engine = Mock(type="claude_code")
engine.start.return_value.events.side_effect = [
    [{"t": "result", "ok": False, "fail": "limit", "text": "Retry in 2 hours"}],
    [{"t": "result", "ok": True, "text": "[]"}],
    [{"t": "result", "ok": True, "text": '[{"error":"HTTP 401"}]'}],
]
kinds = ("calendar", "mail")
read_tools = {s: {"tools": ["mcp__%s__list_items" % s]} for s in kinds}
clock = time.time()
with patch.object(connectors, "_load", return_value={"at": clock, "engines": {"test": read_tools}, "off": [], "error": None}), \
     patch.object(engines, "get", return_value=engine), patch.dict(signals.TICKS, {k: signals.TICKS[k] for k in kinds}, clear=True), \
     patch.object(signals, "_now", return_value=clock) as now, patch.object(connectors, "refresh_if_old") as again:
    before_mail = st.get(signals.SEEN_KEY % "mail")
    for kind in kinds:
        signals.once(st, force=kind)
    status = {r["kind"]: r["state"] for r in connectors.status()["items"]}
    notes = [p for p in diag.check_links() if p["id"].endswith(kinds)]
    check("두 연결은 유지되고 한도는 자동 확인 대기로 표시", all(status[k] == "on" for k in kinds)
          and len(notes) == 2 and all(p["kind"] == "usage" and "연결됨" in p["say"] for p in notes))
    sources = {r["id"]: r for r in signals.listing(st)["sources"]}
    check("지켜보기 목록에서도 연결 오류를 표시하지 않음", all(sources[k]["error"] is None for k in kinds))
    check("같은 한도에는 한 번만 조회하고 메일 확인 위치를 유지", engine.start.call_count == 1 and st.get(signals.SEEN_KEY % "mail") == before_mail)
    now.return_value += 3600
    signals.once(st, force="mail")
    check("안내받은 두 시간이 지나기 전에는 추가 요청 없음", engine.start.call_count == 1)
    now.return_value += 3601
    signals.once(st, force="mail")
    check("한도 만료 후 다음 확인이 성공하면 대기 안내 해제", engine.start.call_count == 2 and "mail" not in signals._S["err"])
    looked = again.call_count
    signals.once(st, force="calendar")
    check("읽지 못한 때에만 연결을 다시 알아봄", (looked, again.call_count) == (3, 4), (looked, again.call_count))
    check("실제 인증 실패는 연결 문제로 표시", any(p["id"] == "link:signal:calendar" and "401" in p["say"] for p in diag.check_links()))
    with patch.object(w, "cool", {"test": now.return_value + 600}, create=True):
        signals.once(st, force="mail")
        check("이미 알려진 계정 한도에는 첫 요청도 보내지 않음", engine.start.call_count == 3 and signals._S["err"]["mail"]["kind"] == "quota")
        signals.once(st, force="calendar")
        check("확인을 건너뛰어도 앞서 확인한 인증 오류는 유지", "401" in signals._S["err"]["calendar"]["text"])
    signals.set_source(st, "mail", on=False)
    check("자동 확인을 끄면 대기 문구도 해제", "mail" not in signals._S["err"])
signals._S["err"].clear()

# ---------------------------------------------------------------- 켜고 끄기·바로 맡기기
import notice
night = patch.object(notice, "quiet_now", return_value=False).start()   # 시험을 돌리는 시각과 상관없게
signals.set_source(st, "calendar", on=True)
check("켜기", signals.conf(st)[0]["calendar"]["on"] is True)
called = []
signals.TICKS["calendar"] = lambda s, c: called.append(1)
signals._S["last"].clear()
for k in ("server", "github", "mail"):
    signals.TICKS[k] = lambda s, c: None
signals.once(st)
check("켜진 것만 돈다", called == [1])
signals.once(st)
check("차례(every) 전엔 다시 돌지 않음", called == [1])
signals._S["last"].clear()
night.return_value = True
signals.once(st)
check("방해 금지 시간에는 AI 로 읽는 확인을 쉰다", called == [1])
signals.once(st, force="calendar")
check("지금 보라고 하면 그때도 본다", called == [1, 1])
signals._S["last"].clear()
night.return_value = False
signals.once(st)
check("방해 금지 시간이 끝나면 바로 이어서 본다", called == [1, 1, 1])
signals.set_source(st, "mail", on=False)
check("끄기", signals.conf(st)[0]["mail"]["on"] is False)
signals.set_source(st, "hook", do="run")
n0 = len(w.got)
nid = signals.fire(st, "hook", "hook:t1", "택배 도착", "택배 알림이 왔어요.", "택배 확인", who="hook")
check("믿는 곳 + 바로 맡기기(do=run)면 묻지 않고 맡김", len(w.got) == n0 + 1 and signals.row(st, nid)["state"] == "go")
signals.set_source(st, "mail", do="run")
nid = signals.fire(st, "mail", "mail:t2", "모르는 메일", "모르는 이에게서 메일이 왔어요.", "초안", who="stranger@evil.com")
check("목록 밖이면 바로 맡기기여도 묻기만", len(w.got) == n0 + 1 and signals.row(st, nid)["state"] == "new")

# ---------------------------------------------------------------- 예약은 꺼진 채로
sch = schedule.Scheduler(st, w)
from datetime import datetime, timedelta  # noqa: E402
nxt = datetime.now() + timedelta(hours=1)
r = sch.add("보고서 정리", {"type": "once"}, nxt, "1시간 뒤", src="signal")
check("사람이 아닌 곳에서 생긴 예약은 멈춤으로 시작", r["status"] == "paused" and "꺼 둔" in (r["last_note"] or ""), dict(r))
check("그 안내가 답에도", "꺼 둔 채로" in sch._made_text(r))
r = sch.add("보고서 정리", {"type": "once"}, nxt, "1시간 뒤", src="hub")
check("내가 직접 한 예약은 그대로 켜짐", r["status"] == "on")
check("신호 글은 예약으로 읽지 않음", sch.handle("내일 아침 8시에 보고서 보내", src="signal") is None
      and sch.handle("내일 아침 8시에 보고서 정리해 줘", src="hub") is not None)

# ---------------------------------------------------------------- 남이 하는 일에 끼어들지 않기
import subprocess  # noqa: E402
import guard, workfolders  # noqa: E402


def look(repo, *new, last_push=120, do="ask"):
    """새 실행을 얹고 한 번 본 뒤, 그 저장소의 카드 [(실행, 상태)]."""
    runs.setdefault(repo, [])[:0] = new
    pushed[repo] = last_push
    signals.tick_github(st, dict(gc, do=do), gh=gh)
    return [(json.loads(r["detail"])["run"], r["state"]) for r in st.q("SELECT * FROM signals WHERE who=? ORDER BY id", (repo,))]


signals.set_source(st, "github", do="run")
n_got = len(w.got)
got = look("me/other", ci(41, "failure", "claude/window-app"), ci(42, "failure", "codex/fix"), ci(43, "failure", "feature"), do="run")
check("다른 AI 나 사람의 가지가 실패해도 가만히", got == [] and len(w.got) == n_got, got)
got = look("me/other", ci(44, "failure", event="pull_request"))
check("남의 저장소의 main 에서 온 PR 은 원본이 아님", got == [], got)
got = look("me/busy", ci(51, "failure"), last_push=10, do="run")
check("원본이 깨져도 누가 조금 전에 올렸으면 기다림", got == [] and len(w.got) == n_got, got)
got = look("me/busy", last_push=59, do="run")
check("한 시간이 안 됐으면 아직", got == [], got)
got = look("me/busy", last_push=61, do="run")
check("한 시간 동안 아무도 손대지 않으면 그때(바로 맡기기면 맡김)", got == [("51", "go")] and len(w.got) == n_got + 1, got)
check("맡긴 일이 하는 중이면 또 깨져도 가만히", look("me/busy", ci(52, "failure"), do="run") == [("51", "go")] and len(w.got) == n_got + 1)
st.x("UPDATE jobs SET status='done' WHERE id=?", (st.q("SELECT job FROM signals WHERE who='me/busy'")[0]["job"],))
got = look("me/busy", do="run")
check("일이 끝났는데 새로 올라온 것도 깨졌으면 다시", got == [("51", "go"), ("52", "go")], got)
st.x("UPDATE jobs SET status='done' WHERE id IN (SELECT job FROM signals WHERE who='me/busy')")
got = look("me/busy", ci(53, "failure", event="schedule", head_sha="c%06d" % 52), do="run")
check("올라온 것 없이 되풀이한 실행이 또 깨진 것은 새 일이 아님", got == [("51", "go"), ("52", "go")], got)
signals.set_source(st, "github", do="ask")
got = look("me/new", ci(61, "failure", m=20), last_push=30)
check("깨진 지 얼마 안 됐으면 기다림", got == [], got)
runs["me/new"][0]["updated_at"] = ago(80)
check("그대로면 묻기", look("me/new", last_push=90) == [("61", "new")])
check("같은 실행이 되풀이해 깨져도 카드는 하나", look("me/new", ci(62, "failure", m=5)) == [("61", "new")])

folder = T + "/Work/mine"
os.makedirs(folder)
sh = lambda *a, **env: subprocess.run(["git", "-C", folder] + list(a), check=True, capture_output=True, env=dict(os.environ, **env))
sh("init", "-q", "-b", "main")
open(folder + "/a.txt", "w").write("1")
sh("add", ".")
sh("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "1", GIT_COMMITTER_DATE=ago(600), GIT_AUTHOR_DATE=ago(600))
hour = lambda: time.time() - 3600
keep = guard.ai_cwds, workfolders.clones
guard.ai_cwds = lambda: []
check("손댄 곳 없음", not guard.in_use([folder], hour()) and not guard.in_use([], hour()) and not guard.in_use([T], hour()))
guard.ai_cwds = lambda: [os.path.realpath(folder)]
check("그 폴더에서 AI 가 돌고 있음", guard.in_use([folder], hour()))
guard.ai_cwds = lambda: []
open(folder + "/a.txt", "w").write("2")
check("조금 전에 고친 파일", guard.in_use([folder], hour()))
workfolders.clones = lambda full: [folder] if full == "me/local" else []
check("이 Mac 의 사본을 손보는 중이면 기다림", look("me/local", ci(71, "failure")) == [])
sh("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "2")
check("조금 전에 저장한 커밋", guard.in_use([folder], hour()))
sh("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--amend", "-m", "2", GIT_COMMITTER_DATE=ago(500))
check("조용해지면 묻기", look("me/local") == [("71", "new")])
guard.ai_cwds, workfolders.clones = keep

st.x("INSERT INTO signals(source,key,title,who,state,thread,at,updated,detail) VALUES('github','github:81','옛 카드','me/old','new',?,?,?,?)",
     (tid, time.time(), time.time(), json.dumps({"url": "u", "run": "81", "of": "CI claude/x"})))
check("모든 가지를 보던 예전 카드는 내림", look("me/old") == [("81", "gone")])

# ---------------------------------------------------------------- 이미 풀린 빌드 실패
got = look("me/ok", ci(23, "success"), ci(22, "failure"))
check("뒤에 성공한 실패는 울리지 않음", got == [], got)
got = look("me/ok", ci(25, "", m=0), ci(24, "failure"))
check("새 실행이 도는 중이면 기다림", got == [], got)
runs["me/ok"][0] = ci(25, "failure")
check("그것도 깨지면 카드 하나", look("me/ok") == [("25", "new")])
check("멈춘 실행은 나은 것이 아님", look("me/ok", ci(26, "cancelled")) == [("25", "new")])
runs["me/ok"][1] = ci(25, "success")
check("같은 실행을 다시 돌려 성공해도 카드를 내림", look("me/ok") == [("25", "gone")])
got = look("me/ok", ci(27, "failure"))
check("성공한 뒤에 다시 실패하면 울림", got == [("25", "gone"), ("27", "new")], got)
signals.skip(st, st.q("SELECT id FROM signals WHERE who='me/ok' AND state='new'")[0]["id"])
got = look("me/ok", ci(28, "failure"))
check("괜찮다고 한 실패는 다시 성공할 때까지 묻지 않음", got == [("25", "gone"), ("27", "skip")], got)
got = look("me/ok", ci(30, "failure"), ci(29, "success"))
check("성공했다가 다시 깨지면 새 일", got[-1] == ("30", "new"), got)

# ---------------------------------------------------------------- 메일을 읽을 AI 가 한도면 다음 AI
import connectors, engines  # noqa: E402
asked = []


def ai(name, *results):
    left = list(results)

    def start(req):
        asked.append(name)
        return types.SimpleNamespace(events=lambda: [dict(left.pop(0), t="result")])
    return types.SimpleNamespace(type=name, available=lambda: True, start=start)


full = {"ok": False, "fail": "limit", "text": "Resets in 2h"}
box = {"one": ai("one", full), "two": ai("two", {"ok": True, "text": "[]"}, full)}
keep = connectors.engines_for, connectors.tools, engines.get
connectors.engines_for, connectors.tools, engines.get = lambda kind: list(box), lambda *a: ["read"], box.get
check("앞 AI 가 한도면 같은 연결이 있는 다음 AI 에게", signals._ask_link("mail", "새 메일") == "[]" and asked == ["one", "two"], asked)
for want in (["one", "two", "two"], ["one", "two", "two"]):   # 두 번째는 풀릴 때까지 아무에게도 묻지 않는다
    try:
        signals._ask_link("mail", "새 메일")
        rest = False
    except signals._PollLimited:
        rest = True
    check("모두 한도면 쉼", rest and asked == want, asked)
connectors.engines_for, connectors.tools, engines.get = keep

# ---------------------------------------------------------------- API
routes = []
srv = types.SimpleNamespace(STORE=st, WORKER=w, Bad=type("Bad", (Exception,), {"__init__": lambda self, c, m: Exception.__init__(self, c, m)}),
                            ROUTES=routes, shortcut_key=lambda: "k1", H=None)
os.environ["PLOP_SIGNALS"] = "0"
signals.install(srv)
R = {(p, m): f for p, m, f in routes}


class H:
    def __init__(self, body, key=None):
        self._b, self.headers = body, {"X-Plop-Key": key} if key else {}

    def body(self, *a):
        return self._b


lst = R[("/signals", "GET")](H({}), {})
check("GET /signals 에 다섯 가지와 목록", [s["id"] for s in lst["sources"]] == ["server", "github", "calendar", "mail", "hook"] and "allow" in lst, lst["sources"])
try:
    R[("/signal", "POST")](H({"title": "알림"}, key="틀림"), {})
    bad = False
except Exception as e:
    bad = e.args[0] == 401
check("열쇠 없이 POST /signal 은 401", bad)
out = R[("/signal", "POST")](H({"title": "NAS 디스크 경고", "text": "90% 찼어요", "id": "nas-1"}, key="k1"), {})
check("열쇠가 맞으면 줄이 열림", out["id"] and signals.row(st, out["id"])["thread"])
out2 = R[("/signal", "POST")](H({"title": "NAS 디스크 경고", "id": "nas-1"}, key="k1"), {})
check("같은 id 는 한 번만", out2["id"] is None)
check("state.signals 에 답 기다리는 수", (st.state_fns[-1]() if hasattr(st, "state_fns") else st.state())["signals"]["new"] >= 1)

print("\n모두 통과 %d" % check.n)
