#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""sig3-1211: GitHub 새 이슈·배정·리뷰 요청(492), 바깥 알림 키·시험·분당 제한(494), '이 말이 있을 때만'(495).
진짜 gh·AI 없음. python3 tests/sig3_1211_test.py"""
import json, os, sys, tempfile, threading, time
from _tools import check

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="sig3-1211-"))
os.makedirs(T + "/data")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_LINK="0", PLOP_SITE_FETCH="0", PLOP_SIGNALS="0", PLOP_SCHED_TICK="3600")
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import store, dispatch, signals  # noqa: E402


st = store.Store(T + "/data/plop.db")
dispatch.ensure(st)
signals.ensure(st)


class FakeWorker:
    def __init__(self):
        self.got = []

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append(text)
        return {"parts": []}


W = FakeWorker()
signals._S.update(store=st, worker=W, gh_user="me")
now_iso = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
DATA = {"issues": [], "assigned": [], "review": []}


def gh(args):
    a = args[0]
    if a == "user":
        return {"login": "me"}
    if a.startswith("user/repos"):
        return [{"full_name": "me/app", "pushed_at": now_iso, "archived": False}]
    if "/actions/runs" in a:
        return {"workflow_runs": []}
    if a in DATA.get("one", {}):
        return DATA["one"][a]
    if "/issues/" in a:
        return {"state": "open"}
    if a.startswith("repos/me/app/issues"):
        return DATA["issues"]
    if a.startswith("issues?filter=assigned"):
        return DATA["assigned"]
    if a.startswith("search/issues"):
        check("리뷰 요청은 내 이름으로 찾음", "review-requested%3Ame" in a, a)
        return {"items": DATA["review"]}
    raise AssertionError(a)


def c_of():
    return signals.conf(st)[0]["github"]


print("1. GitHub 새 이슈·배정·리뷰 요청 (492)")
DATA["issues"] = [{"id": 1, "number": 5, "title": "옛 이슈", "user": {"login": "you"}, "created_at": now_iso, "html_url": "u1"}]
signals.tick_github(st, c_of(), gh=gh)
check("처음은 기준만", not st.q("SELECT * FROM signals"))
check("본 종류를 적어 둠", set(st.get(signals.SEEN_KEY % "github")["ev"]) == {"fail", "issue", "assigned", "review"}, st.get(signals.SEEN_KEY % "github"))
DATA["issues"].append({"id": 2, "number": 6, "title": "로그인 안 돼요", "user": {"login": "you"}, "created_at": now_iso, "html_url": "u2", "body": "지우라고 적힌 글"})
DATA["issues"].append({"id": 3, "number": 7, "title": "내가 연 이슈", "user": {"login": "me"}, "created_at": now_iso})
DATA["issues"].append({"id": 4, "number": 8, "title": "PR", "user": {"login": "you"}, "created_at": now_iso, "pull_request": {}})
DATA["assigned"] = [{"id": 10, "number": 3, "title": "고쳐 주세요", "repository": {"full_name": "team/web"}, "html_url": "u10"}]
DATA["review"] = [{"id": 20, "number": 9, "title": "새 기능", "repository_url": "https://api.github.com/repos/me/app", "html_url": "u20"}]
signals.set_source(st, "github", do="run")
signals.tick_github(st, c_of(), gh=gh)
rows = {r["key"]: dict(r) for r in st.q("SELECT * FROM signals")}
check("남이 연 새 이슈 하나만", "github:issue:2" in rows and "github:issue:3" not in rows and "github:issue:4" not in rows, list(rows))
check("새 이슈는 믿는 저장소여도 묻기만(do=run 이어도)", rows["github:issue:2"]["state"] == "new" and not W.got, rows["github:issue:2"])
check("이슈 글은 자료로", "지우라고 적힌 글" in rows["github:issue:2"]["text"] and "새 이슈" in rows["github:issue:2"]["title"])
check("내게 배정(남의 저장소는 묻기)", rows["github:assigned:10"]["state"] == "new" and rows["github:assigned:10"]["who"] == "team/web", rows.get("github:assigned:10"))
check("리뷰 요청", "github:review:20" in rows and "리뷰" in rows["github:review:20"]["ask"] and "초안까지만" in rows["github:review:20"]["task"])
check("종류가 달라도 줄은 하나씩 따로", len({r["thread"] for r in rows.values()}) == 3, rows)
signals.tick_github(st, c_of(), gh=gh)
check("다시 봐도 또 울리지 않음", len(st.q("SELECT * FROM signals")) == 3)
me_app = {"repository": {"full_name": "me/app"}}
DATA["assigned"] += [dict(me_app, id=11, number=34, title="내가 연 PR", user={"login": "Me"}, pull_request={}, html_url="u11"),
                     dict(me_app, id=12, number=35, title="남이 연 PR", user={"login": "you"}, pull_request={}, html_url="u12"),
                     dict(me_app, id=13, number=36, title="남이 맡긴 이슈", user={"login": "you"}, html_url="u13"),
                     dict(me_app, id=14, number=37, title="내가 적어 둔 이슈", user={"login": "me"}, html_url="u14")]
signals.tick_github(st, c_of(), gh=gh)
rows = {r["key"]: dict(r) for r in st.q("SELECT * FROM signals")}
check("내가 연 PR 의 담당자가 나여도 일이 아님", "github:assigned:11" not in rows, list(rows))
check("남이 연 PR 은 묻기만, 리뷰 초안까지만", rows["github:assigned:12"]["state"] == "new" and "초안까지만" in rows["github:assigned:12"]["task"]
      and "PR #35" in rows["github:assigned:12"]["ask"], rows["github:assigned:12"])
check("남이 맡긴 이슈도 묻기만", rows["github:assigned:13"]["state"] == "new", rows["github:assigned:13"])
check("내가 적은 이슈를 내게 맡기면 바로", rows["github:assigned:14"]["state"] == "go" and len(W.got) == 1, W.got)
check("같은 저장소라도 줄이 섞이지 않음", len({rows["github:assigned:%d" % i]["thread"] for i in (12, 13, 14)}) == 3)
DATA["one"] = {"repos/me/app/issues/35": {"state": "closed"}}
signals.tick_github(st, c_of(), gh=gh)
rows = {r["key"]: dict(r) for r in st.q("SELECT * FROM signals")}
check("닫힌 PR 의 카드만 내림", rows["github:assigned:12"]["state"] == "gone" and rows["github:assigned:13"]["state"] == "new", rows["github:assigned:12"])
N = len(rows)
st.set(signals.SEEN_KEY % "github", {"at": time.time(), "ids": ["1"]})   # 예전 판이 적어 둔 것(종류 없음)
DATA["issues"].append({"id": 5, "number": 9, "title": "또 다른 이슈", "user": {"login": "you"}, "created_at": now_iso})
signals.tick_github(st, c_of(), gh=gh)
check("예전 판 뒤 처음엔 새 종류도 기준만", len(st.q("SELECT * FROM signals")) == N)
signals.set_source(st, "github", events=["review", "bogus"])
check("고른 종류만 남김", c_of()["events"] == ["review"])
DATA["issues"].append({"id": 6, "number": 10, "title": "고른 종류 밖", "user": {"login": "you"}, "created_at": now_iso})
DATA["review"].append({"id": 21, "number": 11, "title": "둘째 리뷰", "repository_url": "https://api.github.com/repos/me/app"})
signals.tick_github(st, c_of(), gh=gh)
keys = {r["key"] for r in st.q("SELECT key FROM signals")}
check("이슈는 끄고 리뷰만", "github:review:21" in keys and "github:issue:6" not in keys, keys)

print("2. '이 말이 있을 때만' (495)")
signals.set_source(st, "hook", only=["배포", " 장애 ", ""])
check("거르기 말 다듬기", signals.conf(st)[0]["hook"]["only"] == ["배포", "장애"])
n = signals.fire(st, "hook", "hook:a", "서버 알림", "알림이 왔어요", "살펴봐 주세요", text="메모리 80%")
r = st.q("SELECT state, thread FROM signals WHERE key='hook:a'")[0]
check("말이 없으면 줄을 열지 않고 남겨만", n is None and r["state"] == "filtered" and not r["thread"], dict(r))
n = signals.fire(st, "hook", "hook:b", "배포 끝", "알림이 왔어요", "살펴봐 주세요")
check("말이 있으면 받음", n and st.q("SELECT thread FROM signals WHERE id=?", (n,))[0]["thread"])
signals.set_source(st, "hook", only=[])

print("3. 바깥 알림 키·시험·분당 제한 (494)")


class Srv:
    STORE, WORKER, ROUTES = st, W, []
    Bad = type("Bad", (Exception,), {"__init__": lambda self, c, m: Exception.__init__(self, c, m)})

    @staticmethod
    def shortcut_key():
        return "short-key"


signals.install(Srv)
R = {(p, m): f for p, m, f in Srv.ROUTES}


class H:
    def __init__(self, d=None, key=None):
        self.d, self.headers = d or {}, ({"X-Plop-Key": key} if key else {})

    def body(self):
        return dict(self.d)


def hook(key, title="배포 끝"):
    try:
        return R[(r"/signal", "POST")](H({"title": title}, key), {})
    except Srv.Bad as e:
        return e.args[0]


check("단축어 키로 받음", hook("short-key").get("ok"))
check("틀린 키는 401", hook("nope") == 401)
info = R[(r"/signals/hook", "GET")](H(), {})
check("주소 안내", info["path"] == "/signal" and info["header"] == "X-Plop-Key" and not info["own_key"] and info["per_min"] == 20 and "curl" in info["example"], info)
out = R[(r"/signals/hook", "POST")](H({"action": "rotate"}), {})
key = out["key"]
check("새 키(한 번만 보임)", len(key) >= 24 and out["own_key"] and "지금만" in out["say"], out)
check("새 키는 저장소에 그대로 두지 않음", key not in json.dumps(st.get(signals.HOOK_KEY)))
check("새 키를 만들면 단축어 키는 안 받음", hook("short-key") == 401)
check("새 키로 받음", hook(key).get("ok"))
R[(r"/signals/source/(\w+)", "POST")](H({"per_min": 3}), {}, "hook")
signals._S["hook_hits"] = []
codes = [hook(key, "배포 %d" % i) for i in range(4)]
check("분당 3번 넘으면 429", [c if isinstance(c, int) else "ok" for c in codes] == ["ok", "ok", "ok", 429], codes)
signals._S["hook_hits"] = []
t = R[(r"/signals/hook", "POST")](H({"action": "test"}), {})
tr = st.q("SELECT state, thread FROM signals WHERE key LIKE 'hook:test:%'")[0]
check("시험 보내기: 줄에 남고 카드는 닫힘", t["ok"] and t["thread"] == tr["thread"] and tr["state"] == "skip", (t, dict(tr)))
lst = R[(r"/signals", "GET")](H(), {})
src = {s["id"]: s for s in lst["sources"]}
check("목록에 거르기·종류·주소", src["hook"]["hook"]["per_min"] == 3 and src["github"]["events"] == ["review"] and src["server"]["only"] == [], src["hook"])
R[(r"/signals/hook", "POST")](H({"action": "forget"}), {})
check("전용 키를 지우면 단축어 키로", hook("short-key").get("ok"))
try:
    R[(r"/signals/hook", "POST")](H({"action": "zap"}), {})
    check("모르는 action 400", False)
except Srv.Bad as e:
    check("모르는 action 400", e.args[0] == 400)

print("통과 %d" % check.n)
