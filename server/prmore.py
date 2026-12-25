# -*- coding: utf-8 -*-
"""PR 을 plop 안에서 끝내기 (improve2-1225): 결과 카드의 PR 한 줄, 실패한 까닭 한 줄, 고른 댓글 반영, PR 마다 켜 두는 것 둘, 합친 뒤 되돌리기.
gitpr.py 가 GitHub 과 말하고, 여기는 그것을 사람이 볼 말과 단추로 바꾼다. 주소와 답의 칸은 새 본체(Rust)와 같다.

GET  /site/N/pr/why                    → {items: [{site, number, why}]}   실패한 검사의 까닭. 같은 커밋이면 적어 둔 것을 쓴다
POST /site/N/pr/auto {merge?, fix?}    → {ok, auto: {merge, fix}}         통과하면 합치기, 실패하면 고치기. 처음에는 둘 다 꺼져 있다
POST /site/N/pr/take {ids}             → {ok, say}                        고른 댓글을 같은 일이 반영한다. GitHub 에는 보내지 않는다
POST /site/N/pr/fix                    → {ok, say}                        실패한 기록을 붙여 같은 일에 이어 맡긴다
POST /site/N/pr/revert {confirm}       → {ok, merged, number, url, say}   합친 것을 되돌리는 PR 을 만들고 합친다
GET  /links/pick                       → {items: [{url, title, number, repo, kind: issue|pr}]}   아는 저장소의 열린 이슈와 PR
"""
import os
import re
import time

import gitpr
import once
import oops
import worksite

WHY_MAX = 120
PICKS = 30
BUSY = "이 일을 지금 하고 있어요. 끝난 뒤에 다시 눌러 주세요."
REVERT = "query=mutation($id:ID!){revertPullRequest(input:{pullRequestId:$id}){revertPullRequest{number url}}}"
ROWS_SEC = 3      # 스레드를 옮긴 것은 이만큼 뒤에 보인다
_seen = once.Once(600)
_rows = {"key": None, "till": 0, "rows": {}}


# ------------------------------------------------------------ 자리의 기록
def own(s):
    return s.get("pr_own") or {}


def note(jid, s, **kv):
    now = next((x for x in gitpr.sites(jid) if x["origin"] == s["origin"]), s)
    gitpr.save_site(jid, s["origin"], pr_own=dict(own(now), **kv))


def auto_of(s):
    return {k: own(s).get(k) is True for k in ("merge", "fix")}


def mark(jid):
    """목록과 카드가 볼 PR 의 모습. 만든 PR 이 없으면 None. 기록 파일이 그대로면 다시 읽지 않는다."""
    try:
        st = os.stat(worksite.rec_path(jid))
    except OSError:
        return None
    return _seen((int(jid), st.st_mtime_ns, st.st_size), lambda: _mark(int(jid)))


def _mark(jid):
    s = next(iter(reversed(gitpr.pr_sites(jid))), None)
    if not s:
        return None
    last = s.get("pr_last") or {}
    return {"number": s["pr_number"], "url": s.get("pr"), "state": last.get("state") or "open", "checks": last.get("checks") or "none",
            "count": last.get("count") or {}, "why": (own(s).get("why") or {}).get("text") if (own(s).get("why") or {}).get("head") == last.get("head") else "",
            "back": (own(s).get("back") or {}).get("merged") is True}


def by_thread(store):
    """{스레드: 가장 나중에 만든 PR}. 목록을 그릴 때마다 부르니, 자리 기록이 있는 일만 한 번에 찾는다."""
    d = os.path.join(worksite.data_dir(), "site")
    try:
        key = os.stat(d).st_mtime_ns     # 기록은 늘 새 파일로 바꿔 넣어, 하나만 바뀌어도 폴더의 때가 달라진다
    except OSError:
        return {}
    if _rows["key"] != key or time.monotonic() > _rows["till"]:
        _rows.update(key=key, till=time.monotonic() + ROWS_SEC, rows=_by_thread(store, d))
    return _rows["rows"]


def _by_thread(store, d):
    got = {}
    for n in os.listdir(d):
        v = mark(int(n[:-5])) if n.endswith(".json") and n[:-5].isdigit() else None
        if v:
            got[n[:-5]] = v
    if not got:
        return {}
    rows = store.q("SELECT thread, ref FROM thread_items WHERE kind='job' AND ref IN (%s) ORDER BY at" % ",".join(got))
    return {r["thread"]: {k: got[str(r["ref"])][k] for k in ("number", "state", "checks")} for r in rows}


# ------------------------------------------------------------ 말
def told(v):
    """검사 3개 통과 · 댓글 1개"""
    n, checks = v.get("count") or {}, v.get("checks")
    jobs = {"fail": "검사 %d개 실패" % max(1, n.get("fail") or 0), "running": "검사 %d개 도는 중" % max(1, n.get("running") or 0),
            "pass": "검사 %d개 통과" % n["pass"] if n.get("pass") else ""}.get(checks, "")
    return " · ".join(x for x in (jobs, "댓글 %d개" % n["talk"] if n.get("talk") else "") if x)


def say(v):
    """(줄의 그림, 한마디)"""
    if v["state"] == "merged":
        return ("off", "GitHub에서 되돌렸어요") if v.get("back") else ("in", "GitHub에서 PR을 합쳤어요")
    if v["state"] == "closed":
        return "off", "PR을 닫았어요"
    return {"fail": ("held", "PR의 검사가 실패했어요"), "running": ("run", "PR의 검사가 돌고 있어요")}.get(v["checks"], ("in", "GitHub에 PR을 올렸어요"))


def line_for(store, j, running=False, need=""):
    """결과 카드의 PR 한 줄. 누르면 바뀐 것 화면의 PR 자리가 열린다."""
    import landed
    jid, v = next(((i, v) for i in reversed(landed.pieces(store, j)) for v in (mark(i),) if v), (0, None))
    if not v:
        return None
    state, text = say(v)
    asked = need.startswith("signal:")      # 검사가 실패했다는 것은 내 차례 카드가 말하고 있다
    if state == "held" and asked:
        state, text = "in", "GitHub에 PR을 올렸어요"
    fix = state == "held" and not running
    return {"id": "pr", "job": jid, "url": v["url"], "state": state, "text": text, "note": "#%d" % v["number"], "open": "pr", "line": v["why"] if fix else "",
            "acts": [{"id": "fix", "label": "고치기", "call": {"path": "/site/%d/pr/fix" % jid, "body": {}}}] if fix else []}


def make_button(store, j):
    """아직 PR 이 없고 낼 수 있을 때의 단추. 누르는 것이 허락이다."""
    if gitpr.gh_state().get("state") != "ready" or mark(j["id"]):
        return None
    ss = [s for s in gitpr.sites(j["id"]) if s.get("state") in ("open", "held", "merged") and gitpr.remote(s["origin"])["host"] == "github.com"]
    if not ss or gitpr.pr_rule(store, j["id"]) == "never":
        return None
    return {"id": "x_pr", "label": "PR 만들기", "do": "post", "url": "/site/%d/pr" % j["id"], "body": {"confirm": True}, "place": "row"}


# ------------------------------------------------------------ 실패한 까닭
def _plain(log):
    """AI 가 답하지 못하면 기록에서 가장 까닭 같은 줄."""
    rows = [r.rsplit("\t", 1)[-1].strip() for r in log.splitlines() if r.strip()]
    return next((r for r in reversed(rows) if re.search(r"(?i)error|expected|fail", r)), rows[-1] if rows else "")


def why(jid, s, tail=None):
    """실패한 검사의 까닭 한 줄. 같은 커밋이면 적어 둔 것."""
    head, kept = (s.get("pr_last") or {}).get("head"), own(s).get("why") or {}
    if kept.get("text") and kept.get("head") == head:
        return kept["text"]
    import diffx
    import signals
    log = gitpr.failed_detail(s, None).get("tail") if tail is None else tail
    if not log:
        return ""
    said = ""
    with oops.quiet():
        said = diffx.ask_light(jid, "아래는 GitHub 의 검사가 실패한 기록이에요. 코딩을 모르는 사람도 알아듣게, 무엇이 왜 실패했는지 쉬운 한국어 해요체 한 문장(40자 안팎)으로만 답해 주세요. "
                               "따옴표나 목록 기호 없이요.\n%s\n----- 검사 기록 -----\n%s\n----- 끝 -----" % (signals.DATA_NOTE, gitpr._outward(jid, log)[-4000:])) or ""
    if said.lstrip()[:1] in ("{", "[", "`", "<"):   # 문장이 아니라 자료나 코드로 답했으면 쓰지 않는다
        said = ""
    text = (" ".join(said.split()) or _plain(log))[:WHY_MAX]
    note(jid, s, why={"head": head, "text": text})
    return text


# ------------------------------------------------------------ 켜 두는 것 둘
def run_auto(jid, s, v):
    """새로 보고 온 것에 맞춰 켜 둔 것을 한다. 고친 것을 저절로 올리지는 않는다(올리는 것은 늘 사람이 누른다). 고치기를 맡겼으면 True."""
    if v["state"] != "open":
        return False
    on = auto_of(s)
    if on["fix"] and v["checks"] == "fail":
        if own(s).get("fixed") == v["head"]:
            return True
        if fix(jid):
            note(jid, s, fixed=v["head"])
            gitpr.say(jid, "실패한 검사를 고치고 있어요 · PR #%d" % v["number"])
            return True
    if on["merge"] and v["checks"] == "pass" and v["review"] != "changes" and v["mergeable"] is True and not gitpr._fresh(s):
        err = gitpr.merge(jid, s)
        if err:
            note(jid, s, merge=False)
        gitpr.say(jid, ("검사는 통과했는데 저절로 합치지 못했어요 · PR #%d" if err else "검사를 통과해서 합쳤어요 · PR #%d") % v["number"])
    return False


# ------------------------------------------------------------ 같은 일에 이어 맡기기
def _hand(jid, task, given):
    import signals
    return gitpr.continue_job(jid, "%s GitHub 에 올리거나 답하지는 마세요(사람이 단추로 해요).\n\n%s\n----- 바깥 글 -----\n%s\n----- 끝 -----" % (task, signals.DATA_NOTE, given))


def fix(jid):
    """실패한 기록을 붙여 같은 일에게 이어서 시킨다. 맡겼으면 True, 지금 하는 중이면 False, 실패한 검사가 없으면 None."""
    s = next((s for s in gitpr.pr_sites(jid) if (s.get("pr_last") or {}).get("checks") == "fail"), None)
    if not s:
        return None
    log = gitpr.failed_detail(s, None).get("tail") or "(기록을 받지 못했어요. 이 컴퓨터에서 같은 검사를 돌려 까닭을 찾아 주세요.)"
    if not _hand(jid, "이 일의 PR #%d (%s) 검사가 실패했어요. 아래 기록을 보고 원인을 고쳐 가지에 커밋해 주세요." % (s["pr_number"], s["pr_repo"]), log):
        return False
    gitpr.drop_cards(jid, "fix")
    return True


def taken(store, jid):
    return store.get("pr_taken:%d" % int(jid), None) or {}


def take(store, jid, ids):
    """고른 댓글을 같은 일이 반영한다. 찾은 것이 없으면 None."""
    for s in gitpr.pr_sites(jid):
        got = [c for c in gitpr.comments(s) if c["id"] in ids]
        if not got:
            continue
        rows = "\n".join("- %s%s: %s" % (c["who"], " (%s %s번째 줄)" % (c["path"], c["line"]) if c.get("path") else "", c["body"][:2000]) for c in got)
        if not _hand(jid, "이 일의 PR #%d 에 달린 댓글 가운데 사용자가 고른 %d개를 반영해 고치고 가지에 커밋해 주세요. 고치지 않는 편이 나으면 고치지 말고 까닭을 적어 주세요." % (s["pr_number"], len(got)), rows):
            return False
        store.set("pr_taken:%d" % int(jid), dict(taken(store, jid), **{c["id"]: round(time.time(), 1) for c in got}))
        return True
    return None


# ------------------------------------------------------------ 되돌리기
def revert(jid):
    s = next((s for s in reversed(gitpr.pr_sites(jid)) if (s.get("pr_last") or {}).get("state") == "merged" and not (own(s).get("back") or {}).get("merged")), None)
    if not s:
        return None
    new = own(s).get("back")
    if not new:
        pr = gitpr.gh_json(["pr", "view", str(s["pr_number"]), "--repo", s["pr_repo"], "--json", "id"], timeout=40) or {}
        got = gitpr.gh_json(["api", "graphql", "-f", REVERT, "-f", "id=%s" % (pr.get("id") or "")], timeout=60) or {}
        new = ((got.get("data") or {}).get("revertPullRequest") or {}).get("revertPullRequest") or {}
        if not new.get("number"):
            raise RuntimeError("GitHub 이 되돌리는 PR 을 만들어 주지 않았어요")
    done = not gitpr.merge_at(new["number"], s["pr_repo"], s["origin"])
    note(jid, s, back={"number": new["number"], "url": new.get("url"), "merged": done})
    return {"ok": True, "merged": done, "number": new["number"], "url": new.get("url"),
            "say": ("GitHub에서 되돌렸어요 · PR #%d" if done else "되돌리는 PR #%d을 만들었어요. 검사가 끝나면 다시 눌러 주세요") % new["number"]}


# ------------------------------------------------------------ 저장소와 이슈
def repos(store):
    """이 컴퓨터가 아는 폴더 가운데 GitHub 저장소."""
    known = [f.get("path") for f in (store.get("folders:choices:v1", None) or {}).values() if isinstance(f, dict)]
    d, out = os.path.join(worksite.data_dir(), "site"), {}
    with oops.quiet(OSError):
        names = [n for n in os.listdir(d) if n.endswith(".json") and n[:-5].isdigit()]
        for n in sorted(names, key=lambda n: -int(n[:-5]))[:100]:
            known += [s.get("origin") for s in worksite.load(int(n[:-5])).get("sites") or []]
    for p in dict.fromkeys(p for p in known if p and os.path.isdir(p)):
        r = gitpr.remote(p)
        if r["host"] == "github.com":
            out.setdefault(r["path"], {"repo": r["path"], "name": os.path.basename(p)})
    return list(out.values())


def picks(store):
    rs = [r["repo"] for r in repos(store)][:8]
    if not rs or gitpr.gh_state().get("state") != "ready":
        return []
    from urllib.parse import quote
    q = quote("is:open " + " ".join("repo:" + r for r in rs))
    got = gitpr.gh_json(["api", "search/issues?q=%s&sort=updated&per_page=%d" % (q, PICKS)], timeout=30) or {}
    out = []
    for x in got.get("items") or []:
        m = re.match(r"https://github\.com/([\w.-]+/[\w.-]+)/(issues|pull)/(\d+)$", str(x.get("html_url") or ""))
        if m:
            out.append({"url": m[0], "title": str(x.get("title") or "")[:160], "number": int(m[3]), "repo": m[1], "kind": "pr" if m[2] == "pull" else "issue"})
    return out


# ------------------------------------------------------------ 주소
def install(srv):
    if gitpr.SRV is None:   # gitpr 를 꺼 두었다
        return False
    Bad, store = srv.Bad, srv.STORE

    def one(jid):
        ss = gitpr.pr_sites(int(jid))
        if not ss:
            raise Bad(404, "이 일에는 만든 PR 이 없어요.")
        return ss

    def handed(got, none, text):
        if not got:
            raise Bad(*((404, none) if got is None else (409, BUSY)))
        store.changed()
        return {"ok": True, "say": text}

    def r_why(h, qs, jid):
        rows = [{"site": s.get("name"), "number": s["pr_number"], "why": why(int(jid), s)} for s in one(jid) if (s.get("pr_last") or {}).get("checks") == "fail"]
        return {"items": [r for r in rows if r["why"]]}

    def r_auto(h, qs, jid):
        d = h.body()
        given = {k: d[k] for k in ("merge", "fix") if isinstance(d.get(k), bool)}
        if not given:
            raise Bad(400, "merge 나 fix 를 주세요.")
        for s in one(jid):
            note(int(jid), s, **given)
        store.changed()
        return {"ok": True, "auto": auto_of(one(jid)[-1])}

    def r_take(h, qs, jid):
        ids = [str(x) for x in h.body().get("ids") or []][:20]
        one(jid)
        return handed(take(store, int(jid), ids), "그 댓글을 찾지 못했어요.", "댓글을 반영하고 있어요")

    def r_fix(h, qs, jid):
        h.body(), one(jid)
        return handed(fix(int(jid)), "실패한 검사가 없어요.", "실패한 검사를 고치고 있어요")

    def r_revert(h, qs, jid):
        d = h.body()
        if d.get("confirm") is not True:
            raise Bad(400, "PR 되돌리기 은 한 번 묻고 해요(confirm 이 없어요).")
        no = gitpr.other_number(d, one(jid))
        if no:
            raise Bad(409, no)
        try:
            got = revert(int(jid))
        except RuntimeError as e:
            raise Bad(409, "되돌리지 못했어요: %s" % str(e)[:160])
        if not got:
            raise Bad(409, "되돌릴 PR 이 없어요.")
        store.note(int(jid), got["say"], quiet=True)
        store.changed()
        return got

    def r_picks(h, qs):
        try:
            return {"items": picks(store)}
        except RuntimeError as e:
            raise Bad(502, "GitHub 에서 받지 못했어요: %s" % str(e)[:160])

    srv.ROUTES += [(r"/site/(\d+)/pr/why", "GET", r_why), (r"/site/(\d+)/pr/auto", "POST", r_auto), (r"/site/(\d+)/pr/take", "POST", r_take),
                   (r"/site/(\d+)/pr/fix", "POST", r_fix), (r"/site/(\d+)/pr/revert", "POST", r_revert), (r"/links/pick", "GET", r_picks)]
    return True
