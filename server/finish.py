# -*- coding: utf-8 -*-
"""완주: 노력의 맨 끝. 만들고, 만들지 않은 다른 AI 가 기준마다 직접 해 보고, 안 되는 것만 고쳐서 모두 통과할 때까지 한다.

무엇을 할지는 loop.py(순수 계산)가 기록만 보고 고르고, 이 파일은 고른 것을 돌려 결과를 기록에 적는다.
기록(표 finish_log)은 한 줄씩 더하기만 한다. 어디서 꺼지거나 멈춰도 다시 시작하면 기록을 읽어 그 자리에서 잇는다.

  만들기     일을 맡은 AI 의 대화 하나. 하는 법은 묶지 않고 끝의 기준만 준다
  확인       만들지 않은 새 대화 둘(되도록 다른 회사의 AI)이 서로 모른 채, 만든 AI 의 설명 없이 결과만 보고 기준마다 직접 해 본다
  고치기     안 된 것만 같은 대화로. 나아지지 않으면 노력을 올려 새 대화로, 그래도면 다른 AI 로, 그래도면 막힘
  마지막 답  다 끝난 뒤에 따로 묻는다. 답의 꼴은 일하는 동안 지고 있지 않게 한다

멈추는 까닭은 셋이다. 저절로 풀리는 것(한도·연결)은 풀리면 잇고, 사용자가 하실 일(로그인·저장 공간)은 되면 잇고,
사용자가 멈춘 것과 plop 이 스스로 풀지 못한 것은 사용자가 눌러야만 다시 움직인다(jobctl.held).

GET  /jobs/N/finish                    기준마다 지금 어떤지와 증거, 지금 하는 것, 누를 수 있는 것(public). 결과 카드에는 같은 것이 fin 으로 붙는다(onecard)
GET  /jobs/N/finish/shot/K             K번 기준을 확인하며 찍은 화면
POST /jobs/N/finish {"act": "enough"}  지금 결과로 마치기. "fine" 은 직접 보셔야 하는 것까지 보고 좋다고 하신 것
"""
from __future__ import annotations
import hashlib
import json
import os
import re
import shutil
import threading
import time
import unicodedata
import weakref

import config
import drafts
import hooks
import leanprompt
import loop
import model_harness as harness
import oops
import outgate
import route
import safefile
import shipgate
import usage
import verify

MOST = 8                            # 기준은 하신 말씀까지 이만큼
KEEP = {"five": 20, "week": 10}     # 대화에 남겨 두는 몫(%): 확인과 고치기는 여기까지 오면 다른 AI 로 하거나 쉰다
FILES, BYTES = 200, 200_000_000     # 판으로 담아 두는 파일의 수와 크기
KEEP_DAYS = 14                      # 담아 둔 판을 두는 날
LONG = 3 * 3600                     # 이만큼 걸리면 한 번만 조용히 알린다
LOOKING = threading.Lock()          # 램이 모자랄 때는 직접 해 보는 확인을 한 번에 완주 하나씩
LOOK_GB = .5                        # 확인하는 AI 하나가 곧 잡을 램: 본체는 Claude 도 Gemini 도 0.2GB 쯤(12-25), 나머지는 화면을 여는 브라우저 몫
UPLOAD, LAST, REDO = "[올리기 허락]", "[마지막 확인]", "바뀐 모델과 노력으로"   # 앞의 둘은 허락받은 동작만 하는 차례다


def on(j):
    """이 일을 완주로 할까. 검토, 미션 묶음, 가벼운 부탁, 올리기만 하는 차례는 보통대로 한다."""
    return bool(j) and j.get("effort") == route.FINISH and j.get("kind") not in ("review", "project", "quick") \
        and not str(j.get("followup") or "").lstrip().startswith((UPLOAD, LAST))


def words_of(j):
    """이번 차례에 사용자가 보탠 말. plop 이 스스로 적은 이어 하기 말이면 ""."""
    t = str(j.get("followup") or "").strip()
    return "" if not shipgate.user_followup(j) or t.startswith(REDO) else t.split("[바뀐 요청]\n", 1)[-1].strip()


# ------------------------------------------------------------ 기록
class Book:
    """일 하나의 완주 기록과 그 기록으로 만든 표. 줄을 먼저 적고 표에 더한다."""

    def __init__(self, store, jid):
        self.store, self.jid, self.lock = store, int(jid), threading.RLock()
        self.t, self.n, self.last, self.brief = loop.new(), 0, "", None
        self.text, self.why, self.odd = {}, {}, {}      # 기준의 글, 기준마다 마지막 증거, 두 AI 의 판정이 갈린 것
        self.made, self.disk = {}, None                 # 판마다 담아 둔 것 {"snap", "said"}, 지금 파일들이 있는 판
        self.better, self.tries, self.looks = [], [], []
        self.arg, self.maker, self.heard, self.until, self.final = None, "", None, None, ""
        self.up, self.undone, self.also = False, False, False      # 만드는 대화가 노력을 올린 대화인가, 고치기 전에 파일을 되돌렸나, 고치면서 다듬기도 맡겼나
        self.pushed, self.long = False, False           # 사용자가 이어서 하기를 눌렀나, 오래 걸린다고 알렸나
        self.words, self.since = {"0"}, 0               # 하신 말씀인 기준, 마지막으로 말씀하신 때
        for r in store.q("SELECT n, at, data FROM finish_log WHERE job_id=? ORDER BY n", (self.jid,)):
            self._take(r["n"], r["at"], json.loads(r["data"]))

    def add(self, t, **e):
        with self.lock:
            line, now = json.dumps(dict(e, t=t), ensure_ascii=False), time.time()
            self.store.x("INSERT INTO finish_log(job_id,n,at,data) VALUES(?,?,?,?)", (self.jid, self.n + 1, now, line))
            self._take(self.n + 1, now, json.loads(line))     # 다시 읽을 때와 같은 꼴로
            s, do = self.t, (self.t["step"] or {}).get("do") or ""
            ok, all_ = self.tally()
            brief = json.dumps({"ok": ok, "all": all_, "round": s["rounds"], "do": "words" if do == "fix" and self.unheard(self.arg[0]) else do, "end": s["end"] or ""})
            if brief != self.brief:                           # 목록에 보일 한 줄
                self.brief = brief
                self.store.update_job(self.jid, finish=brief)

    def _take(self, n, at, e):
        t, step, had = e["t"], self.t["step"], set(self.t["crits"])
        self.n, self.last = n, t
        if t in ("done", "fault") and (not step or (e.get("gen"), e.get("id")) != (self.t["gen"], step["id"])):
            return                                       # 멈춘 뒤에 늦게 온 답
        self.t = loop.apply(self.t, e)
        self.text.update({k: x for k, x in (e.get("text") or {}).items() if k in self.t["crits"] and (t == "say" or k not in had)})
        if t in ("more", "done"):
            self.until = e.get("until") or self.until
        if t in ("plan", "say") and not e.get("ok"):
            self.since, self.long = at, False
        if t == "say" and e.get("ok"):
            self.why.update({k: {"r": "pass", "how": "직접 보고 좋다고 하셨어요", "who": []} for k in e["ok"]})
        elif t == "say":
            self.heard, self.final, self.better = e.get("heard") or self.heard, "", []
            for k, _ in e.get("add") or ():
                self.words.add(k)
                self.why.pop(k, None)
        elif t == "open":
            self.final = ""
        elif t == "long":
            self.long = True
        elif t == "go":
            self.pushed = self.pushed or e.get("by") == "user"
        elif t == "begin":
            self.arg, self.also = e.get("arg"), bool(e.get("notes"))
            if e["do"] in loop.WORK:
                self.disk, self.undone = None, bool(e.get("undone"))      # 고치는 동안의 파일은 어느 판도 아니다
                self.up, self.maker = bool(e.get("up")) if e["who"] != self.maker else self.up, e["who"]
        elif t == "put":
            self.disk = e["ver"]
        if e.get("snap") is not None:
            self.made[e["ver"]], self.disk = {"snap": e["snap"], "said": e.get("said") or ""}, e["ver"]
        if t == "done" and step["do"] == "look":
            self.why.update(e.get("why") or {})
            self.odd = e.get("odd") or {}
            self.better = e.get("better") or self.better
            self.looks.append({"ver": self.t["ver"], "at": at, "who": e.get("who") or [], "saw": e.get("saw") or []})
        elif t == "done" and step["do"] == "fix":
            self.tries.append(e.get("did") or "")
        elif t in ("done", "final") and e.get("final"):
            self.final = e["final"]

    def rows(self):
        """기준마다 (번호, 이름, 글, 표의 줄). 1번은 늘 하신 말씀이다. 다른 AI 가 덧붙였다가 말씀과 어긋나 뺀 기준은 없다."""
        keys = [k for k in sorted(self.t["crits"], key=int) if k in self.words or (self.why.get(k) or {}).get("r") != "wrong"]
        return [(n + 1, k, self.text.get(k) or "", self.t["crits"][k]) for n, k in enumerate(keys)]

    def tally(self):
        """(통과한 기준의 수, 모두 몇 개)"""
        rows = self.rows()
        return sum(c["claim"] == "pass" for _, _, _, c in rows), len(rows)

    def new_key(self, more=0):
        return str(max([int(k) for k in self.t["crits"]] or [0]) + 1 + more)

    def no(self, key):
        """화면과 AI 에게 보일 번호."""
        return next(n for n, k, _, _ in self.rows() if k == key)

    def unheard(self, keys):
        """아직 해 본 적 없는, 새로 하신 말씀뿐인가. 그러면 고칠 것이 아니라 할 것이다."""
        return all(k not in self.why for k in keys)

    def yours(self):
        """사용자가 직접 봐야 아는 기준."""
        return [k for _, k, _, c in self.rows() if c["claim"] == "human"]


def book(store, jid):
    """같은 일의 기록은 일꾼과 화면이 하나를 함께 본다."""
    with store.lock:
        books = store.__dict__.setdefault("_finish_books", weakref.WeakValueDictionary())
        b = books.get(int(jid))
        if b is None:
            b = books[int(jid)] = Book(store, jid)
        return b


# ------------------------------------------------------------ 말
def _mod():
    import worker                                        # worker 가 이 파일을 먼저 부르므로 쓸 때 부른다
    return worker


def _say(part, **put):
    return re.sub(r"\{(\w+)\}", lambda m: str(put.get(m.group(1), m.group(0))), _mod().prompt_parts("finish.md")[part])


def _name(eng, model):
    return ("%s %s" % (eng.label, route.model_label(model) if model else "")).strip()


def _crits(b, keys=None, how=False):
    """번호를 붙인 기준들. 1번(하신 말씀)은 바로 위에 원문이 있어 되풀이하지 않는다."""
    out = []
    for n, k, text, c in b.rows():
        if keys is not None and k not in keys:
            continue
        line = "%d. %s" % (n, "사용자의 말에 든 것이 빠짐없이 되고, 원래 되던 것이 그대로다" if k == "0" else " ".join(text.split()))
        got = b.why.get(k)
        out.append(line + ("" if not how else "\n   해 보니: %s" % got["how"] if got else "\n   방금 새로 하신 말씀이라 아직 하지 않았다."))
    return "\n".join(out)


def _list(rows):
    return "\n".join("- " + x for x in rows if x)


def _first(text):
    """답의 첫 문장. 먼저 보여 주는 요약으로 쓴다."""
    lines = [l.strip(" #*->`") for l in str(text or "").splitlines()]
    return re.split(r"(?<=[.!?。])\s", next((l for l in lines if l), ""))[0][:160]


def _split(text):
    """답 → (본문, 끝맺는 줄). 끝맺는 줄은 마지막 `요약:` 부터다. 그 뒤에 다른 글이 더 있으면 본문 속의 요약이다."""
    at = [m.start() for m in re.finditer(r"^\s*요약\s*[:：]", text or "", re.M)][-1:] or [len(text or "")]
    ends = str(text or "")[at[0]:]
    if any(not (outgate._PASS_ROW.match(l) or outgate._ITEM_ROW.match(l)) for l in ends.splitlines()):
        return text.strip(), ""
    return str(text or "")[:at[0]].strip(), ends.strip()


# ------------------------------------------------------------ 결과물의 판
def _box(jid, *more):
    return os.path.join(_mod().DATA, "finish", str(int(jid)), *more)


def _paths(w, jid, text=""):
    """git 자리 밖에서 이 일이 만든 파일들: 쓰는 도구가 고친 것, 답(text)에 적은 결과 파일, 이 일의 이름으로 둔 결과물. 확인하느라 찍은 사진은 결과물이 아니다."""
    worker = _mod()
    out = {r["file_path"] for r in w.store.tool_calls(jid, 1000)
           if r["file_path"] and re.search(r"write|edit|replace|patch|file_change", r["tool"], re.I)}
    out |= {x for x in ((w.store.job(jid) or {}).get("path"), w._result_of(text)[1]) if x}      # 명령이나 스크립트로 만든 것
    top, name = os.path.join(worker.WORK_DIR, config.drafts()), "플롭-%d-" % int(jid)
    shot = re.compile(re.escape(name) + r"(?:검토\b|(?:전|후|전후)\b.*\.(?:png|jpe?g|webp|gif|mp4|mov)$)", re.I)
    with oops.quiet(OSError):
        for f in os.listdir(top):
            nfc = unicodedata.normalize("NFC", f)
            if nfc.startswith(name) and not shot.match(nfc):
                out |= {os.path.join(top, f)} | {os.path.join(d, x) for d, _, fs in os.walk(os.path.join(top, f)) for x in fs}
    if worker.fixws:
        changed, _gone = worker.fixws.changes(worker.HERE, jid)
        out |= {os.path.join(worker.fixws.work_dir(worker.HERE, jid), r) for r in changed}
    out = {os.path.realpath(os.path.join(worker.WORK_DIR, x)) for x in out if not shot.match(unicodedata.normalize("NFC", os.path.basename(x)))}
    return sorted(p for p in out if os.path.isfile(p))


def snap(w, jid, text=""):
    """지금 결과물의 모습을 담는다. git 자리는 나무 하나로(가지와 기록은 그대로), 나머지 파일은 내용 이름으로 한 벌씩."""
    import worksite
    sites = {s["name"]: {"dir": s["dir"], "tree": worksite.tree(s["dir"])} for s in worksite.open_sites(jid)}
    inside, files, size = [os.path.realpath(s["dir"]) + os.sep for s in sites.values()], {}, 0
    for p in _paths(w, jid, text):
        if len(files) >= FILES or any(p.startswith(d) for d in inside):
            continue
        with oops.quiet(OSError):
            size += os.path.getsize(p)
            if size > BYTES:
                break
            with open(p, "rb") as f:
                body = f.read()
            files[p] = name = hashlib.sha256(body).hexdigest()[:32]
            if not os.path.exists(_box(jid, name)):
                os.makedirs(_box(jid), exist_ok=True)
                safefile.write_bytes(_box(jid, name), body)
    return {"sites": sites, "files": files}


def _same(a, b):
    return a == b and all(s["tree"] for s in a["sites"].values())


def _was(jid, p):
    """이 일이 손대기 전의 내용이 든 파일. 이 일이 새로 만든 파일이면 "", 있던 파일인지 알 수 없으면 None."""
    worker = _mod()
    if worker.fixws:
        rel = os.path.relpath(p, os.path.realpath(worker.fixws.work_dir(worker.HERE, jid)))
        if not rel.startswith(".."):
            was = os.path.join(worker.fixws.box(worker.HERE, jid), "base", rel)
            return was if os.path.isfile(was) else ""
    mine = os.path.join(os.path.realpath(os.path.join(worker.WORK_DIR, config.drafts())), "플롭-%d-" % int(jid))
    return "" if unicodedata.normalize("NFC", p).startswith(unicodedata.normalize("NFC", mine)) else None


def put_back(jid, want, now, last=None):
    """앞선 판(want)으로 되돌린다. now 는 방금 담은 모습, last 는 AI 가 마지막으로 만든 모습이다. 그 뒤에 다른 손이 바꾼 파일은 건드리지 않는다. → 되돌리지 못한 것"""
    import worksite
    start, left = {s["name"]: s.get("base") for s in worksite.open_sites(jid)}, []
    for name, cur in now["sites"].items():
        to = (want["sites"].get(name) or {}).get("tree") or start.get(name)      # 그 판 뒤에 연 자리는 처음 모습으로
        if to != cur["tree"] and not (to and worksite.tree(cur["dir"], to)):
            left.append(name)
    for p, body in now["files"].items():
        old = want["files"].get(p)
        if old == body:
            continue
        old = _box(jid, old) if old else _was(jid, p)
        if old is None or last and last["files"].get(p) != body:
            left.append(os.path.basename(p))
        elif old:
            shutil.copyfile(old, p)
        else:                                            # 뒤에 새로 만든 파일: 지우지 않고 옆으로 치워 둔다
            os.makedirs(_box(jid, "aside"), exist_ok=True)
            shutil.move(p, _box(jid, "aside", "%s-%s" % (body[:8], os.path.basename(p))))
    for p in set(want["files"]) - set(now["files"]):
        os.makedirs(os.path.dirname(p), exist_ok=True)
        shutil.copyfile(_box(jid, want["files"][p]), p)
    return left


def sweep(store):
    """끝난 지 오래된 일의 담아 둔 판을 치운다."""
    top = os.path.dirname(_box(0))
    for n in os.listdir(top) if os.path.isdir(top) else ():
        j = store.job(int(n)) if n.isdigit() else None
        if j is None or j["status"] in ("done", "canceled") and (j.get("finished") or 0) < time.time() - KEEP_DAYS * 86400:
            shutil.rmtree(os.path.join(top, n), ignore_errors=True)


# ------------------------------------------------------------ 누가 맡나
def strong(eng, model="", req=None):
    """이 AI 에서 완주를 맡을 모델: 고른 것이 맡을 만하면 그대로, 아니면 그보다 센 것 가운데 가장 가까운 것. 없으면 ""."""
    model, rest = str(model or ""), (req or {}).get("resting") or ()
    if route.finishes(model) and "%s:%s" % (eng.name, model) not in rest:
        return model if model.lower().endswith(("-xhigh", "-max")) else route.apply_effort_model(eng, model, "high")
    have = harness.awake(eng, req)
    steps = [str(s.get("model") or "") for s in (route.alloc_table(eng) or {}).get("steps") or []]
    for name in steps + route.ladder(eng)[::-1] + list(have or ()):
        if route.finishes(name) and "%s:%s" % (eng.name, name) not in rest:
            hit = name if have is None or name in have else next((m for m in have if name.lower() in m.lower()), "")
            if hit:
                return route.apply_effort_model(eng, hit, "high")
    return ""


def eased(eng, model):
    """확인만 할 때 Gemini 는 노력을 가운데로. 일부러 넣은 잘못을 잡는 수가 높음과 같고 시간은 절반이다(12-25, 다섯 가지 일을 둘씩). 더 높게 골라 둔 것은 그대로."""
    easy = route.apply_effort_model(eng, model, "medium") if model.endswith("-high") else ""
    return easy if easy.endswith("-medium") else model


def only_strong(order, req=None):
    """일을 맡을 차례에서 완주를 맡을 만한 것만. 가벼운 모델이 뽑혀 있으면 그 AI 의 센 모델로 바꾼다."""
    return [(e, m) for e, m in ((e, strong(e, m, req)) for e, m in order) if m]


def choose(w, j, out):
    """고른 차례(worker._choose_job)에서 센 AI 만 남긴다. 모두 쉬는 중이면 깨기를 기다리게 쉬는 것을 둔다. 하나도 없으면 그대로(보통 일로 한다)."""
    order, chain, pick = out
    req = w._job_req(j)
    rows = only_strong(order, req) or only_strong(w._candidates("work", size=j.get("size"), cat=j.get("cat"))[1], req)
    if not rows:
        return out
    return rows, chain, pick if pick and order and rows[0][0].name == order[0][0].name else route.fixed(rows[0][0], "finish")


def asleep(w, j):
    """맡을 만한 센 AI 가 모두 쉬는 중이면 가장 먼저 깨는 때, 아니면 0. 쉬는 동안 가벼운 모델에 대신 맡기지 않는다."""
    if not on(j):
        return 0
    req, now = w._job_req(j), time.time()
    ready, cooled, _ = w._candidates("work", size=j.get("size"), cat=j.get("cat"))
    if only_strong(ready, req):
        return 0
    names = {e.name for e, _ in ready}
    return min([w.cool.get(e.name, 0) for e, _ in only_strong(cooled, req)]
               + [t for k, t in w.mcool.items() if t > now and k.partition(":")[0] in names and route.finishes(k.partition(":")[2])], default=0)


def over(w, eng):
    """확인과 고치기가 대화에 남겨 둘 몫까지 왔으면 그 한도가 새로 차는 때, 아니면 0."""
    if eng.type == "claude_code":
        wins = [(w.store.get(usage.limit_key(k, eng.name)) or {}, keep) for k, keep in KEEP.items()]
    else:
        wins = [(x, KEEP["week"]) for x in ((w.store.get("ai_usage") or {}).get(eng.name) or {}).get("windows") or () if not x.get("group")]
    return max((x["reset"] for x, keep in wins if (x.get("reset") or 0) > time.time() and (x.get("pct") or 0) >= 100 - keep), default=0)


def eyes(w, j, maker, saw=(), pushed=False):
    """결과를 직접 해 볼 (AI, 모델) 의 차례. 만든 AI 와 다른 회사가 먼저고, 이 판을 덜 본 AI 가 먼저다. 모자라면 만든 AI 의 새 대화가 맡는다.
    → (차례, 아무도 없으면 할 수 있게 되는 때, 까닭)"""
    req = w._job_req(j)
    ready, cooled, _ = w._candidates("work", size=j.get("size"), cat=j.get("cat"))
    rows = only_strong(ready, req)
    rows = [c for c in rows if getattr(c[0], "isolated_verify", False)] or rows      # 가둔 채 직접 돌려 볼 수 있는 AI 먼저
    spare = [c for c in rows if pushed or not over(w, c[0])]
    spare.sort(key=lambda c: (c[0].type == maker.type, sum(x.startswith(c[0].name + ":") for x in saw)))
    if spare:
        return spare * (3 if len(spare) == 1 else 2), 0, ""
    wake = [over(w, c[0]) for c in rows] or [w.cool.get(e.name, 0) for e, _ in only_strong(cooled, req)]
    return [], min((t for t in wake if t), default=0) or asleep(w, j), "share" if rows else "eyes"


# ------------------------------------------------------------ 끊긴 까닭
SHOTS = (".png", ".jpg", ".jpeg", ".webp", ".gif")
NUMBERED = re.compile(r"(?:플롭-\d+[-\s][전후][-\s])?(\d{1,2})[-_.\s]")      # "3-빈 장바구니.png", 화면 찍기 도구로 찍은 "플롭-12-후-3-빈 장바구니.jpg"
NET = re.compile(r"overloaded|\b5(?:00|02|03|04|29)\b|ECONN|ETIMEDOUT|ENOTFOUND|EAI_AGAIN|socket hang up|fetch failed|"
                 r"(?:stream|connection) (?:closed|error|reset|refused|disconnected)", re.I)
UNFIT = re.compile(r"\s*기준이\s*틀림\s*[:：]?\s*")
FULL = re.compile(r"ENOSPC|no space left on device|disk (?:is )?full", re.I)
LOST = re.compile(r"\bno (?:conversation|session|thread|rollout) found|\b(?:conversation|session|thread) not found", re.I)


def trouble(r):
    """잘 끝나지 못한 실행 → 끊긴 까닭. 모르는 것은 모두 "crash"(다시 해 보고, 다른 AI 로, 그래도면 멈춤). "lost" 는 이으려던 대화가 남아 있지 않은 것."""
    text = str(r.get("text") or "")
    blob = "%s %s" % (text if len(text) < 600 else "", r.get("stderr") or "")      # 긴 글은 오류가 아니라 하던 말이다
    if r.get("fail") in ("limit", "login"):
        return r["fail"]
    if FULL.search(blob):
        return "disk"
    if LOST.search(blob):
        return "lost"
    if r.get("offline") or not (r.get("idle") or r.get("mute") or r.get("circle")) and NET.search(blob):
        return "net"
    return "crash"


class Circle:
    """같은 명령을 같은 결과로 되풀이하는지 본다. 기다리며 지켜보는 것(진행 보기, 잠들기)은 세지 않는다."""
    SAME = 5
    WAIT = re.compile(r"output|task|wait|sleep|watch|poll|status|monitor", re.I)

    def __init__(self):
        self.asked, self.last, self.n, self.hit = {}, None, 0, ""

    def see(self, ev):
        """실행의 소식 하나를 본다. → 되풀이로 끊어야 하면 True (한 번만)"""
        if ev["t"] == "tool":
            self.asked[str(ev.get("id") or "")] = (str(ev.get("name") or ""), json.dumps(ev.get("input"), sort_keys=True, ensure_ascii=False, default=str), ev.get("input"))
        if ev["t"] != "tool_result" or self.hit:
            return False
        name, what, raw = self.asked.pop(str(ev.get("id") or ""), ("", "", None))
        seen = (name, what, str(ev.get("text") or ""))
        self.n, self.last = self.n + 1 if seen == self.last else 1, seen
        if self.n < self.SAME or not name or not seen[2] or self.WAIT.search(name + what):
            return False
        self.hit = _mod().tool_brief(name, raw, 160) or name
        return True


# ------------------------------------------------------------ 본 것 모으기
def read_look(text, keys, ran):
    """검토 글 → ({기준: (판정, 해 본 것)}, 더 좋게 할 것). keys 는 {"no": {번호: 기준}, "text": {기준: 글}}. 실제로 해 본 것이 없으면 통과로 치지 않는다."""
    v, got = verify.parse(text), {}
    names = {" ".join(t.split())[:20]: k for k, t in keys["text"].items() if t}
    for row in v["checks"]:
        m = re.match(r"\s*(\d+)\s*[.)번:]?\s*(.*)", row["criterion"])
        k = keys["no"].get(int(m.group(1))) if m else None
        k = k or names.get((m.group(2) if m else row["criterion"])[:20])
        r, how = {"통과": "pass", "안 됨": "fail"}.get(row["result"], "unsure"), row["how"]
        if r == "unsure" and UNFIT.match(how):
            r = "wrong"
        if r == "pass" and not ran:
            r, how = "unsure", "직접 해 본 기록이 없어요."
        if not k:
            if r != "fail":
                continue
            k, how = "0", "%s: %s" % (row["criterion"], how)      # 기준에는 없지만 돌리다 드러난 고장
        if got.get(k, ("",))[0] != "fail":
            got[k] = (r, how[:400])
    return got, [b.strip()[:200] for b in re.findall(r"^\s*더 좋게\s*[:：]\s*(.+)$", text or "", re.M) if not re.match(r"없", b.strip())][:3]


def photos(top, since, nos):
    """확인하며 찍은 사진들 → {기준: 길}. 사진 이름은 그 기준의 번호로 시작한다(prompts/finish.md 의 look). 같은 번호면 마지막에 찍은 것."""
    out = {}
    with oops.quiet(OSError):
        for at, name in sorted((os.path.getmtime(os.path.join(top, f)), f) for f in os.listdir(top)):
            m = NUMBERED.match(unicodedata.normalize("NFC", name))
            if m and at >= since and int(m.group(1)) in nos and name.lower().endswith(SHOTS):
                out[nos[int(m.group(1))]] = os.path.join(top, name)
    return out


def weigh(looks, keys, odd=(), words=()):
    """본 AI 들의 판정을 모은다. looks: [{"who", "label", "got", "pics"}]. odd 는 앞서 판정이 갈려 이번 한 명이 가르는 기준, words 는 하신 말씀인 기준.
    → {"got", "eyes", "why", "odd"}. 통과와 안 됨이 갈리면 아직 정하지 않고 다른 AI 가 한 번 더 본다."""
    out = {"got": {}, "eyes": {}, "why": {}, "odd": {}}
    for k in list(keys) + sorted({k for l in looks for k in l["got"]} - set(keys)):
        saw = [(l,) + tuple(l["got"].get(k, ("unsure", "판정이 빠졌어요."))) for l in looks]
        ok, bad = [x for x in saw if x[1] == "pass"], [x for x in saw if x[1] == "fail"]
        pick = bad or ok or [x for x in saw if x[1] == "wrong"] or saw
        if k not in keys and not bad:
            continue
        _l, r, how = pick[0]
        if r == "wrong" and k in words:                  # 하신 말씀이 틀렸다고는 하지 못한다: 까닭만 남기고 볼 길이 없는 것으로
            r, how = "unsure", UNFIT.sub("", how)
        out["why"][k] = {"r": r, "how": how, "who": list(dict.fromkeys(x[0]["label"] for x in pick)), "shot": next((x[0]["pics"][k] for x in pick if x[0]["pics"].get(k)), "")}
        if ok and bad and k not in odd:
            out["odd"][k] = {"how": how, "ok": [x[0]["who"] for x in ok]}
            out["why"][k]["r"] = "odd"
            continue
        out["got"][k] = r
        if r == "pass":
            out["eyes"][k] = [x[0]["who"] for x in ok] + (odd[k]["ok"] if k in odd else [])
    return out


def find_more(w, b, j, maker):
    """하신 말씀에서 빠진 기준과 끝낼 때를 다른 AI 가 찾는다. 못 찾거나 못 물었으면 있는 기준으로 한다. → more 줄에 적을 것"""
    room, got, says = MOST - len(b.t["crits"]), {}, b.t["says"]
    ask = _say("more", words="%s\n\n%s" % (j.get("title") or "", (j.get("body") if j.get("parent") else "") or j.get("raw") or ""),
               crits=_crits(b), n=room, now=time.strftime("%Y-%m-%d %H:%M"))
    for eng, model in eyes(w, j, maker, pushed=True)[0][:2] if room > 0 else ():
        with oops.quiet():
            got = outgate._json(w.ask_once(eng, route.apply_effort_model(eng, model, "medium"), ask, kind="criteria", limit=150, jid=b.jid, effort="medium").get("text"))
            break
    out = {"add": [], "text": {}, "until": None, "says": says}
    for x in (got.get("add") if isinstance(got, dict) else None) or ():
        text = " ".join(str(x.get("text") or "").split())[:180] if isinstance(x, dict) else ""
        if len(text) >= 4 and len(out["add"]) < room:
            k = b.new_key(len(out["add"]))
            out["add"].append([k, "human" if x.get("kind") == "human" else "eye"])
            out["text"][k] = text
    with oops.quiet(ValueError, TypeError, AttributeError):
        until = time.mktime(time.strptime(str(got.get("until") or ""), "%Y-%m-%d %H:%M")) if got.get("until") else 0
        out["until"] = until if until > time.time() + 60 else None
    return out


# ------------------------------------------------------------ 하는 차례
WHO = {"stuck": "고쳐도 나아지지 않아", "crash": "답 없이 멈춰", "limit": "한도에 닿아"}      # 다른 AI 에게 넘긴 까닭
WRONG = re.compile(r"^\s*틀린 기준\s*[:：]\s*(\d+)", re.M)
SAME = re.compile(r"^\s*고친 것\s*[:：]\s*없", re.M)
SIGNS = re.compile(r"^\s*(?:\[(?:단계\s*\d+|검토)\]|\[이어 계획\].*|(?:틀린 기준|고친 것)\s*[:：].*)\s*$\n?", re.M)      # plop 에게만 하는 말
ASKED = re.compile(r"^\s*확인할 것\s*[:：].*$\n?", re.M)      # 사용자에게 봐 달라는 줄


def drive(w, jid, eng, model, more, go, entry, resume=False, adopt=False, began=0):
    """이 일을 이 AI 로 이어 한다(worker._run_one 이 부른다). → (끝났나, 값)
    끝났으면 값은 go() 와 같은 꼴의 결과이고, 아니면 _run_one 이 그대로 돌려줄 값이다("next" 면 다음 AI 가 이어받는다)."""
    return Run(w, jid, eng, model, more, go, entry, resume, adopt, began).drive()


class Run:
    """일꾼이 이 일을 한 번 잡고 있는 동안. do_… 는 기록이 고른 할 일 하나이고, 나가야 하면 drive 와 같은 값을, 더 할 것이 있으면 None 을 돌려준다."""

    def __init__(self, w, jid, eng, model, more, go, entry, resume, adopt, began):
        self.w, self.st, self.jid, self.eng, self.model, self.more = w, w.store, jid, eng, str(model or ""), more
        self.go, self.adopt, self.began = go, adopt, began
        self.b, self.j = book(w.store, jid), w.store.job(jid)
        self.sid = self.j.get("session_id") if resume else None
        same = (resume or adopt) and self.b.maker.startswith(eng.name + ":")
        self.who = self.b.maker if same else "%s:%s/%d" % (eng.name, self.model, self.b.n + 1)      # 대화마다 다른 이름
        self.finder, self.found, self.clock, self.circle, self.sick = None, {}, None, "", None
        heard = [self.st.user_turn(self.j), words_of(self.j)]
        self.new = heard if heard[1] and heard != self.b.heard else None
        fu = str(self.j.get("followup") or "")
        if fu.startswith(shipgate.RESUME) or fu and resume and not self.new and words_of(self.j):
            entry = entry.replace("[이어서 시키는 말]\n" + fu, "", 1).strip()      # 이미 들은 말이나 "이어서 해 줘"를 새 말로 읽지 않게
        self.entry = entry

    def drive(self):
        out = self.enter()
        while out is None and not self.halted():
            do, arg = loop.decide(self.b.t)
            again = do == "again"
            if again:
                do, arg = arg, self.b.arg
                self.b.add("start")
            out = getattr(self, "do_" + do)(arg, again)
            self.tell_long()
        if self.clock:
            self.clock.cancel()
        return out if out is not None else self.leave()

    # ---- 들고 나기
    def enter(self):
        b, j = self.b, self.j
        if not b.t["crits"]:
            texts = dict(enumerate([""] + verify.checks_for(self.st, _mod().DATA, j)))
            b.add("plan", crits=[[str(n), "eye"] for n in texts], text={str(n): x for n, x in texts.items()})
            if j.get("report") and j.get("result_text"):     # 이미 나온 결과가 있는 일: 만들기를 건너뛰고 확인부터
                b.add("have", ver=1, who=self.who if self.sid else "%s:%s/0" % (j.get("engine") or "claude", j.get("model") or ""),
                      snap=snap(self.w, self.jid), said=j["result_text"])
        hold, step = b.t["hold"], b.t["step"]
        if hold:                                             # 여기까지 왔다는 것은 까닭이 풀렸거나 사용자가 눌렀다는 뜻이다
            b.add("go", **({"by": "user"} if hold["why"] in loop.ONLY_YOU else {"why": hold["why"]}))
        elif step and not self.adopt and b.last in ("begin", "start"):
            b.add("fault", gen=b.t["gen"], id=step["id"], kind="crash")      # 하던 중에 plop 까지 함께 꺼졌다
            if b.t["hold"]:
                return self.park()
        text, end = str(j.get("followup") or "").lstrip(), b.t["end"]
        if shipgate.AUTO.match(text) and end:                # 원본에 합치려다 막혔다: 풀고 나서 다시 확인한다
            if end in ("stuck", "enough"):
                return (True, self.result()) if self.ask(_say("merge"))[3].get("ok") else None
            b.add("open")
            self.begin("merge")
            return self.work(_say("merge"), False)
        if self.new:
            k = b.new_key()
            b.add("say", add=[[k, "eye"]], text={k: self.new[1][:6000]}, heard=self.new, undone=True, cut=True)
        elif end and text.startswith(REDO):                  # 다른 모델·노력으로 다시: 같은 말씀을 처음부터 더 낫게
            b.add("say", add=[["0", "eye"]], undone=True)
        if not b.t["full"] and not b.t["end"]:
            self.finder = threading.Thread(target=self.find, daemon=True)
            self.finder.start()
            if not b.t["ver"] and not self.adopt:
                self.finder.join(20)                         # 만들기 전에 알면 만드는 AI 에게도 함께 준다
                if self.found:
                    b.add("more", **self.found)
        self.watch_clock()

    def find(self):
        self.found = find_more(self.w, self.b, self.j, self.eng)

    def watch_clock(self):
        """"7시까지"처럼 끝낼 때를 말씀하셨으면 그때 지금 결과로 마친다."""
        left = (self.b.until or 0) - time.time()
        if left > 0 and not self.clock:
            self.clock = threading.Timer(left, late, args=(self.w, self.jid))
            self.clock.daemon = True
            self.clock.start()

    def tell_long(self):
        b = self.b
        if not b.long and not b.t["end"] and time.time() - b.since > LONG:
            b.add("long")
            self.st.note(self.jid, "세 시간 넘게 하고 있어요. 기준 %d개 가운데 %d개가 통과했어요. 지금 결과로 마칠 수도 있어요." % b.tally()[::-1])

    def halted(self):
        return self.w.stopping or self.w._cancelled(self.jid)

    def leave(self):
        """바깥에서 끊었다. 하던 단계는 그대로 두고, 저절로 이을지 사용자가 이을지를 적는다."""
        mine = self.w.stopping or self.jid in self.w.amends or self.jid in self.w.switches
        self.b.add("hold", why="restart" if mine else "user")
        return (False, None) if self.w.stopping else (True, ({"ok": False, "text": "", "usage": {}, "fail": "other"}, False, time.time(), {"ok": False}))

    def park(self, why=None):
        """줄에 세운 채 쉰다. 까닭이 풀리면 일꾼이 다시 꺼낸다(jobctl.held). why: 표에는 한도로 적었지만 알릴 까닭이 다를 때."""
        import jobctl
        hold, now, eng = self.b.t["hold"] or {"why": "net", "until": None, "wait": self.b.t["step"]["again"]}, time.time(), self.sick or self.eng
        why = why or hold["why"]
        jobctl.hold(self.st, self.jid, why, hold["until"] or (now + hold["wait"] if hold["wait"] else None), who=eng.label, engine=eng.name)
        line, title = jobctl.why(self.st.job(self.jid)), self.j["title"]
        if why == "login":
            self.st.add_ask("Mac에서 직접", "Mac 에서 %s 로그인이 필요해요" % eng.label, eng.login_hint or "다시 로그인", title, mac=True, job_id=self.jid, blocking=False, timeout=0)
        elif why == "disk":
            self.st.add_ask("Mac에서 직접", "Mac 의 저장 공간을 비워 주세요", line, title, mac=True, job_id=self.jid, blocking=False, timeout=0)
        elif why in jobctl.YOURS:
            self.st.notify("failed", title, line, {"id": self.jid, "level": 3, "open": "job:%d" % self.jid, "nid": "failed-%d" % self.jid})
        self.st.note(self.jid, line, quiet=True)
        return False, None

    def begin(self, do, **e):
        self.b.add("begin", do=do, **(dict(e, who=self.who) if do in loop.WORK else e))
        self.show(do)

    def at(self):
        return self.b.t["gen"], self.b.t["step"]["id"]

    def gone(self, at):
        """그사이 멈췄거나, 말씀이 바뀌었거나, 지금 결과로 마치기로 했다: 방금 받은 답은 쓰지 않는다."""
        return self.halted() or not self.b.t["step"] or self.at() != at

    ROWS = {"look": ("look", "다른 AI 가 직접 확인"), "fix": ("fix", "고치고 다시 확인"), "polish": ("fix", "조금 더 다듬고 확인"),
            "merge": ("fix", "원본과 합치고 다시 확인")}

    def show(self, do):
        """화면의 단계 줄. 만드는 동안은 보통 일과 같고, 그 뒤로 확인, 고치기, 마무리 줄이 하나씩 붙는다."""
        j, now, turn = self.st.job(self.jid), time.time(), self.st.user_turn(self.st.job(self.jid))
        plan = [dict(p) for p in j["plan"] or []]
        mine = [p for p in plan if int(p.get("followup") or 0) == turn]
        fin = {p["fin"]: p for p in mine if p.get("fin")}
        if do in ("make", "plan") or do == "fix" and not fin:      # 새로 하신 말씀을 하는 것은 만들기다
            return
        kind, text = self.ROWS.get(do, ("end", "마무리"))
        kind = "fix" if kind == "look" and "fix" in fin else kind   # 고친 뒤 다시 보는 것까지 한 줄로
        row = fin.get(kind)
        if row is None:
            row = dict({"t": text, "who": "다른 AI" if kind == "look" else self.eng.label, "s": "w", "fin": kind}, **({"followup": turn} if turn else {}))
            plan.insert([p is fin["end"] for p in plan].index(True) if "end" in fin else len(plan), row)
        if do in ("fix", "polish", "merge"):
            row["t"] = text + (" · %d번째" % self.b.t["rounds"] if do == "fix" and self.b.t["rounds"] > 1 else "")
        at = [p is row for p in plan].index(True)
        for p in plan[:at]:
            if p.get("s") != "d":
                p.update(s="d", finished=now)
                if p.get("started"):
                    p["dur_ms"] = int((now - p["started"]) * 1000)
        for p in plan[at + 1:]:
            p["s"] = "w"
        if row["s"] != "c":
            row.update(s="c", started=now)
            for k in ("finished", "dur_ms"):
                row.pop(k, None)
        self.st.update_job(self.jid, plan=plan, step=3 if do == "look" or kind == "end" else 2)

    # ---- 만드는 AI
    def ask(self, text, again=False):
        """만드는 대화에 한 번 시킨다. 이 대화가 아직 일을 모르면 일 전체를 앞에 붙인다."""
        if self.circle:
            text, self.circle = "%s\n\n%s" % (_say("circle", what=self.circle), text), ""
        elif again and (self.entry is None or self.sid):
            text = "%s\n\n%s" % (_say("again"), text)
        if self.entry is not None:
            text = self.entry + "\n\n" + text
            if not self.sid and not self.adopt:
                self.st.update_job(self.jid, quiet=True, session_id=None)      # 앞선 AI 의 대화 번호로 이으려 하지 않게
        r = self.go(text, self.sid, "followup" if self.sid else "work", hard=self.harder() if self.b.up else "", plain=True)
        self.unask()
        self.sid, self.adopt = (self.st.job(self.jid) or {}).get("session_id") or self.sid, False
        self.entry = None if self.sid else self.entry
        return r

    def unask(self):
        """도구를 쓰려고 묻다가 끊긴 카드를 거둔다. 답을 기다리는 AI 가 이제 없다."""
        for r in self.st.q("SELECT id FROM asks WHERE job_id=? AND status='pending' AND blocking=1 AND tool_name IS NOT NULL", (self.jid,)):
            self.st.decide(r["id"], False, status="expired")

    def harder(self):
        """지금 노력보다 한 칸 위."""
        fits, now = self.w.efforts(self.eng, self.model), self.w._job_effort(self.j, self.eng, self.model)
        return next(iter(fits[fits.index(now) + 1:]), now) if now in fits else now

    def work(self, text, again, touched=()):
        """만드는 대화에 시키고, 나온 것을 새 판으로 담는다. 바뀐 것이 없으면 같은 판이다."""
        at, b = self.at(), self.b
        r = self.ask(text, again)
        if self.gone(at):
            return None
        raw = (r[0].get("text") or "").strip()
        if not r[3].get("ok") or not raw:
            return self.failed(at, r)
        now, old, nos = snap(self.w, self.jid, raw), b.made.get(b.t["ver"]), {str(n): k for n, k, _, _ in b.rows()}
        last = (r[0].get("last") or "").strip()      # 결과가 파일이면 하면서 한 말은 빼고 마지막 말만 보인다
        said = SIGNS.sub("", last if last and raw.endswith(last) and (now["sites"] or now["files"]) else raw).strip()
        same = bool(old) and _same(old["snap"], now) and bool(SAME.search(raw) or said == old["said"])
        b.add("done", gen=at[0], id=at[1], ver=b.t["ver"] if same else max(b.made, default=0) + 1, touched=touched, snap=now,
              said=old["said"] if same else said, did=_first(said), wrong=[nos[n] for n in WRONG.findall(raw) if n in nos])
        if not same:
            self.w._show_early(self.jid, self.j, "요약: %s\n\n%s" % (_first(said), said))

    def failed(self, at, r):
        """만드는 AI 가 끝까지 못 갔다. 까닭마다 할 일이 다르다."""
        b, res, moved = self.b, r[0], self.b.t["ai"]
        kind, until, self.circle = trouble(res), None, res.get("circle") or ""
        if kind == "crash" and harness.rejected(res) and not res.get("acted"):
            b.add("hold", why="restart")
            return True, r                                   # 모델을 열지 못했다: 같은 AI 의 다른 모델로 바로
        if kind == "lost" and self.sid:
            b.add("hold", why="restart")
            return self.move("same", "crash")                # 고장이 아니다: 지금까지 한 것을 넘김 파일로 받아 새 대화로 잇는다
        if kind == "limit":
            blob = "%s %s" % (res.get("text") or "", res.get("stderr") or "")
            if not self.w._model_limit(self.eng, self.model, r[2], blob):
                self.w._cool(self.eng, blob)
            until = asleep(self.w, self.j) or self.w.cool.get(self.eng.name) or None
        b.add("fault", gen=at[0], id=at[1], kind="crash" if kind == "lost" else kind, until=until)
        hold = b.t["hold"]
        if hold and (hold["why"] == "limit" and strong(self.eng, "", self.w._job_req(self.j)) and self.w.cool.get(self.eng.name, 0) <= time.time()
                     or hold["why"] in ("limit", "login") and self.more and self.others()):
            return True, r                                   # 같은 AI 의 다른 센 모델이나 다른 AI 로: 보통 일과 같은 길이다
        if hold or kind == "net":
            return self.park()
        return self.move("ai", "crash") if b.t["ai"] > moved else None

    def others(self):
        """지금 이어받을 수 있는 다른 AI. 사용자가 AI 를 골랐으면 바꾸지 않는다."""
        j = self.st.job(self.jid)
        return [] if config.who(j.get("want")) else [c for c in self.w._choose_job(dict(j, session_id=None, followup=None))[0]
                                                     if c[0].name != self.eng.name and self.w.cool.get(c[0].name, 0) <= time.time()]

    def move(self, way, why):
        """이 대화로는 더 나아가지 못한다. "ai" 는 다른 AI 에게, 없거나 "way" 면 같은 AI 의 새 대화로 노력을 올려서, "same" 은 그대로. 지금까지 한 것은 넘김 파일로 전한다."""
        others = self.others() if way == "ai" and self.more else []
        said = (self.b.made.get(self.b.t["ver"]) or {}).get("said")
        self.w._handoff_write(self.jid, self.j, self.eng, self.model, {"text": said}, self.began, fail=why)
        self.st.update_job(self.jid, quiet=True, session_id=None, followup=None)
        if others:
            with self.w.lock:
                self.w.active[self.jid]["fail"] = WHO[why]
            return False, "next"
        up, ladder = self.model if way == "same" else route.apply_effort_model(self.eng, self.model, "xhigh"), [m for m in route.ladder(self.eng) if route.finishes(m)]
        if way == "ai" and self.model in ladder and not config.who(self.j.get("want")):
            up = ladder[max(0, ladder.index(self.model) - 1)]      # 넘길 AI 가 없으면 이 AI 의 더 센 모델로
        return False, self.w._run_one(self.jid, self.eng, up, self.more, before=None)

    def share(self):
        """대화에 남겨 둘 몫까지 왔으면 다른 AI 에게 넘기거나 새로 찰 때까지 쉰다. 사용자가 이어서 하기를 눌렀으면 끝까지 쓴다."""
        until = 0 if self.b.pushed else over(self.w, self.eng)
        if until and self.more and any(not over(self.w, e) for e, _ in self.others()):
            return self.move("ai", "limit")
        if until:
            self.b.add("hold", why="limit", until=until)
            return self.park("share")

    # ---- 할 일
    def do_make(self, arg, again):
        if not again:
            self.begin("make")
        return self.work(_say("make", crits=_crits(self.b)), again, touched=None)

    def do_plan(self, arg, again):
        if not again:
            self.begin("plan")
        at = self.at()
        if self.finder:
            self.finder.join()
        if self.found.get("says") != self.b.t["says"]:       # 아직 안 찾았거나, 찾는 사이에 말씀이 더해졌다
            self.find()
        if not self.gone(at):
            self.b.add("done", gen=at[0], id=at[1], **self.found)
            self.watch_clock()

    def do_fix(self, arg, again):
        (bad, way, ver), b = arg, self.b
        if not again:
            out = self.share() or (self.move(way, "stuck") if way != "same" and self.who in b.t["makers"] else None)
            if out:
                return out
            also = way == "same" and b.better and not b.t["polished"] and not b.unheard(bad)
            self.begin("fix", arg=arg, up=way != "same", undone=self.restore(ver), **({"notes": len(b.better)} if also else {}))
            self.w.note_redo(self.jid, "fix")
        new = b.unheard(bad)
        if not new:                                          # 새 말씀을 하는 동안은 앞 차례의 결과를 "고치는 중"으로 보이지 않는다
            self.w._early_mark(self.jid, "fix")
        text = _say("words", crits=_crits(b)) if new else _say("fix", bad=_crits(b, bad, how=True)) + ("\n" + _say("also", notes=_list(b.better)) if b.also else "")
        if way != "same":
            text = _say("way", n=b.t["stall"], tries=_list(b.tries[-4:])) + "\n\n" + text
        if self.entry is not None and not self.sid and not new:
            text = "[끝났다고 볼 기준]\n%s\n\n%s" % (_crits(b), text)
        return self.work((_say("undone") + "\n\n" if b.undone else "") + text, again)

    def do_polish(self, n, again):
        if not again:
            out = self.share()
            if out:
                return out
            self.begin("polish", arg=n)
        return self.work(_say("polish", notes=_list(self.b.better)), again)

    def do_merge(self, arg, again):
        return self.work(_say("merge"), again)

    def do_back(self, ver, again):
        self.restore(ver)
        self.b.add("back", ver=ver)

    def do_wait(self, why, again):
        return self.park()

    def restore(self, ver):
        """파일을 그 판으로 되돌린다. → 되돌렸나"""
        b = self.b
        if b.disk == ver or ver not in b.made:
            return False
        left = put_back(self.jid, b.made[ver]["snap"], snap(self.w, self.jid), b.made[b.disk]["snap"] if b.disk else None)
        b.add("put", ver=ver)
        if left:
            self.st.note(self.jid, "앞선 판으로 되돌리지 못한 것이 있어요: " + ", ".join(left[:3]), quiet=True)
        return True

    # ---- 확인
    def do_look(self, keys, again):
        b, t = self.b, self.b.t
        odd = {k: v for k, v in b.odd.items() if k in keys}
        part = len(keys) < len(loop._need(t["crits"])) and any(t["crits"][k]["claim"] is None for k in keys)
        n = 1 if part or len(odd) == len(keys) else max(
            loop.eyes(t, k) - (len(c["by"]) if c["ver"] == t["ver"] else 0) for k, c in t["crits"].items() if k in keys)      # 고친 곳만 다시 볼 때와 갈린 것을 가를 때는 한 명
        order = eyes(self.w, self.j, self.eng, [x for l in b.looks if l["ver"] == t["ver"] for x in l["who"]], b.pushed)[0]
        if not again:
            self.begin("look", arg=keys, ai=n)
        self.w._early_mark(self.jid, "check")
        at, looks, bad, turn, gate, held = self.at(), [], {}, False, _mod().ramgate, []
        if order:
            try:
                while self.w._ram()[0] != "ok" and not turn:     # 램이 넉넉하면 여러 완주가 함께 보고, 모자라면 한 번에 하나씩
                    turn = LOOKING.acquire(timeout=2)
                    if self.gone(at):
                        return None
                each = [threading.Thread(target=self.look, args=(i, order, keys, odd, looks, bad, at), daemon=True) for i in range(n)]
                for x in each:
                    held += [gate.note_start(LOOK_GB)] if gate else []      # 막 부른 AI 가 곧 잡을 램을 미리 센다
                    x.start()
                    while x.is_alive() and self.w._ram()[0] != "ok":
                        x.join(2)                            # 램이 모자라면 날 때까지 한 명씩
                for x in each:
                    x.join()
            finally:
                for x in held:
                    gate.note_end(x)
                if turn:
                    LOOKING.release()
                self.unask()
                shutil.rmtree(os.path.join(_mod().DATA, "verify", "box-%d" % self.jid), ignore_errors=True)
        if self.gone(at):
            return None
        if not looks:                                        # 아무도 못 봤다. 확인을 건너뛰지 않는다
            rest, wake, why = eyes(self.w, self.j, self.eng, (), b.pushed)
            kind = next((x for x in bad if x != "limit"), "crash") if rest else "limit"
            self.sick = bad.get("login") if kind == "login" else None
            b.add("fault", gen=at[0], id=at[1], kind=kind, until=wake or None)
            hold = b.t["hold"]
            return self.park(why if hold and hold["why"] == "limit" else None) if hold or b.t["step"]["again"] else None
        got = weigh(looks, keys, odd, b.words)
        better = [x for l in looks for x in l["better"]][:3]
        b.add("done", gen=at[0], id=at[1], who=[l["who"] for l in looks], better=better, notes=len(better),
              saw=[{k: l[k] for k in ("label", "ran")} for l in looks], **got)
        self.tell(keys, looks, got)

    def look(self, i, order, keys, odd, looks, bad, at):
        """한 명이 새 상자에서 직접 해 본다. 끝까지 못 가면 다음 AI 가 대신 본다. bad 에는 못 본 까닭을 남긴다."""
        b = self.b
        made, was = b.made[b.t["ver"]], [k for k in keys if (b.why.get(k) or {}).get("r") == "fail"]
        block = [_say("look", crits=_crits(b, keys), where=self.where(made["snap"]))]
        if was:
            block.append(_say("recheck", bad=_crits(b, was, how=True)))
        if b.t["passed"] and b.t["passed"]["ver"] != b.t["ver"]:
            block.append(_say("after", notes=_list(b.better)))
        if odd:
            block.append(_say("tie", odd="\n".join("%d. %s" % (b.no(k), v["how"]) for k, v in odd.items())))
        if i:
            block.append(_say("breaker"))
        nos = {"no": {b.no(k): k for k in keys}, "text": {k: b.text.get(k) for k in keys}}
        while not self.gone(at):
            with b.lock:
                eng, model = order.pop(0) if order else (None, "")
            if not eng:
                return
            model = eased(eng, strong(eng, model, self.w._job_req(self.j)))
            if not model or self.w.cool.get(eng.name, 0) > time.time() or bad.get("login") is eng:
                continue
            tag, shut, r, since = "-%d" % (i + 1), getattr(eng, "isolated_verify", False), {}, time.time() - 1
            with oops.quiet():
                sb, system, prompt = self.w._verify_setup(self.j, block="\n\n".join(block), tag=tag)
                try:
                    with open(os.path.join(sb["cwd"], "결과.md"), "w", encoding="utf-8") as f:
                        f.write(made["said"])
                    r, ran = self.w._check_run(self.jid, self.j, eng, model, sb, system, prompt.replace("{box}", sb["cwd"]), shut=shut, tag=tag, most=len(keys) + 2)
                finally:
                    shutil.rmtree(sb["cwd"], ignore_errors=True)
            if r.get("ok"):
                got, better = read_look(r.get("text") or "", nos, ran)
                one = verify.parse(r.get("text") or "")["shot"]
                looks.append({"who": "%s:%s/%d.%d" % (eng.name, model, b.n, i), "label": _name(eng, model), "got": got, "better": better, "ran": ran[-12:],
                              "pics": dict({keys[0]: one} if one else {}, **photos(sb["shots"], since, nos["no"]))})
                return
            bad[trouble(r)] = eng

    def where(self, made):
        """결과가 있는 곳: 고친 자리와 만든 파일. 글로만 답한 일이면 그 글."""
        rows = ["- %s" % s["dir"] for s in made["sites"].values()] + ["- %s" % p for p in list(made["files"])[:40]]
        return "\n".join(rows) if rows else "- {box}/결과.md (이 일의 결과는 이 글이다. 글이 무엇을 했다고 하면 정말 그런지 직접 열어 본다)"

    def tell(self, keys, looks, got):
        ok = sum(got["got"].get(k) == "pass" for k in keys)
        bad = sum(v == "fail" for v in got["got"].values())
        self.st.note(self.jid, "%s 기준 %d개를 직접 해 봤어요: %d개 통과%s%s." % (
            route._ga(" · ".join(dict.fromkeys(l["label"] for l in looks))), len(keys), ok, ", %d개는 고쳐요" % bad if bad else "",
            ", %d개는 판정이 갈려 한 번 더 봐요" % len(got["odd"]) if got["odd"] else ""), quiet=True)

    # ---- 끝
    def do_finish(self, arg, again):
        return self.close("finish", again)

    def do_left(self, arg, again):
        return self.close("left", again)

    def do_stuck(self, arg, again):
        return self.close("stuck", again)

    def close(self, do, again):
        if not again:
            self.begin(do)
        at, b = self.at(), self.b
        final = self.last_words(do)
        if self.gone(at):
            return None
        b.add("done", gen=at[0], id=at[1], final=final)
        return (True, self.result()) if b.t["end"] else None

    def do_over(self, arg, again):
        """이미 끝맺은 일. 지금 결과로 마치기로 했으면 마지막 답만 남았다."""
        b = self.b
        if not b.final:
            self.show("end")
            final = self.last_words(b.t["end"])
            if self.halted() or not b.t["end"]:
                return None
            b.add("final", final=final)
        return True, self.result()

    def last_words(self, end):
        """마지막 답: 답의 꼴을 이제야 주고, 만든 대화에 한 번 묻는다. 물을 수 없으면 있는 글로 맺는다."""
        b, mod = self.b, _mod()
        self.restore(b.t["ver"])
        made = b.made[b.t["ver"]]
        if not b.maker and end in ("finish", "left"):        # 이미 있던 결과를 확인만 했다: 답도 이미 있다
            return made["said"]
        plain = not (made["snap"]["sites"] or made["snap"]["files"])      # 결과가 글 그 자체면 확인한 그 글을 그대로 쓴다
        rows = {k: (c["claim"], "%d. %s: %s" % (n, "하신 말씀 가운데" if k == "0" else " ".join(text.split())[:200], (b.why.get(k) or {}).get("how") or "직접 보셔야 알아요"))
                for n, k, text, c in b.rows()}
        left = [rows[k][1] for k in b.yours()] if end in ("finish", "left") else [
            line for claim, line in rows.values() if claim == "fail" or end == "enough" and claim != "pass"]
        asks = [_say("close", state=_say(end if left or end != "left" else "finish", rows="\n".join(left) or "- 없음"),
                     keep=" " + _say("keep") if plain else "", form=leanprompt.answer(mod.read_prompt("work.md")))]
        ui = [r["started"] for r in self.st.tool_calls(self.jid, 1000) if r["started"] >= b.since and mod.edits_ui(r["tool"], {"file_path": r["file_path"]})]
        if self.w._shot_missing(self.jid, self.j, bool(ui), max(ui, default=b.since)):
            asks.insert(0, mod.SHOT_ASK)
        said = ""
        for text in asks if self.w.cool.get(self.eng.name, 0) <= time.time() else ():
            r = self.ask(text)
            said = SIGNS.sub("", r[0].get("text") or "").strip() if r[3].get("ok") and text is asks[-1] else ""
            now = snap(self.w, self.jid)
            if not _same(made["snap"], now) and not self.halted():      # 답만 쓰라고 했는데 파일을 바꿨다: 확인한 판으로
                put_back(self.jid, made["snap"], now)
        body, ends = _split(said)
        if plain or not said:
            body, ends = _split(made["said"])[0], ends or _split(made["said"])[1]
        picks = self.picks()
        if picks and len(drafts.LINE.findall(body)) < 2:
            body = "%s\n\n%s" % (body, picks)
        return "%s\n\n%s" % (body, ends or "요약: %s\n파일: %s" % (_first(made["said"]), next(iter(made["snap"]["files"]), "없음")))

    def picks(self):
        """여러 안을 만든 일이면 안마다 적은 줄. 고르는 화면이 이 줄을 읽는다. 이미 고르셨으면 ""."""
        b = self.b
        if (drafts.record(self.st, self.jid) or {}).get("state") == "picked":
            return ""
        for v in sorted((v for v in b.made if v <= b.t["ver"]), reverse=True):
            rows = [m.group(0).strip() for m in drafts.LINE.finditer(b.made[v]["said"])]
            if len(rows) > 1:
                return "\n".join(rows)
        return ""

    def result(self):
        """검토 기록과 결과 글. 뒤는 보통 일과 같은 길로 간다(보고, 원본에 합치기, 끝맺기)."""
        b, t = self.b, self.b.t
        mine = set(b.yours())
        checks = [{"criterion": "하신 말씀 그대로" if k == "0" else " ".join(text.split())[:200],
                   "result": {"pass": "통과", "fail": "안 됨"}.get(c["claim"], "확인 못 함"),
                   "how": (b.why.get(k) or {}).get("how") or ("사용자가 확인" if c["by"] == ["user"] else "-")}
                  for n, k, text, c in b.rows() if k not in mine]
        bad = [c for c in checks if c["result"] == "안 됨"]
        who = " · ".join(sorted({x for r in b.why.values() for x in r["who"]})) or "사용자"
        told = re.search(r"^\s*못 한 것\s*[:：]", b.final, re.M)
        v = verify.assess({"ok": not bad, "checks": checks, "notes": "" if told else "\n".join("%s: %s" % (c["criterion"], c["how"]) for c in bad)})
        shot = next((r["shot"] for r in b.why.values() if r.get("shot")), "")
        verify.record(_mod().DATA, self.jid, last={"at": time.time(), "ok": v["ok"], "who": who, "fixed": t["rounds"], "checks": v["checks"], "shot": shot, "notes": v["notes"][:1500]})
        if v["ok"]:
            self.w.note_redo(self.jid, "pass")
        with self.w.lock:
            self.w._vstamp = getattr(self.w, "_vstamp", {})
            self.w._vstamp[self.jid] = verify.stamp(v, t["rounds"])
        final = b.final
        if t["end"] == "finish":      # 다른 AI 들이 모두 해 봤으면 사용자에게 또 봐 달라고 하지 않는다. 앞서 부탁해 둔 것도 거둔다
            final = ASKED.sub("", final).rstrip()
            self.st.x("UPDATE mine SET status='dropped', done_at=? WHERE status='open' AND kind='check' AND job_id=?", (time.time(), self.jid))
        return {"ok": True, "text": final + verify.tail(v, who, t["rounds"]), "usage": {}}, True, time.time(), {"ok": True}


# ------------------------------------------------------------ 화면과 단추
def pressed(store, j):
    """사용자가 이어서 하기를 눌렀다. 대화에 남겨 두던 몫도 이제 쓴다."""
    if on(j) and store.q("SELECT 1 FROM finish_log WHERE job_id=? LIMIT 1", (j["id"],)):
        book(store, j["id"]).add("go", by="user")


def closing(store, jid):
    """plop 을 끄기 직전: 하던 단계를 멈춘 것으로 적어, 다시 켰을 때 까닭 모를 꺼짐으로 세지 않게."""
    b = store.__dict__.get("_finish_books", {}).get(int(jid))
    if b and b.t["step"] and not b.t["hold"]:
        b.add("hold", why="restart")


def enough(store, worker, jid):
    """지금까지 가장 좋은 결과로 마친다. 하던 것은 거기서 끊고, 마지막 답만 쓴다."""
    j = store.job(int(jid))
    if not j or not store.q("SELECT 1 FROM finish_log WHERE job_id=? LIMIT 1", (int(jid),)):
        raise KeyError(jid)
    b = book(store, jid)
    if j["status"] not in ("queued", "running") or b.t["end"]:
        raise ValueError("이미 끝맺고 있어요.")
    if not b.t["ver"]:
        raise ValueError("아직 나온 결과가 없어요.")
    b.add("enough")
    store.note(b.jid, "지금까지 나온 가장 좋은 결과로 마쳐요.", quiet=True)
    with worker.lock:
        worker.resting.pop(b.jid, None)
        busy = b.jid in worker.active
    if busy:
        worker._kill(b.jid)
    else:
        store.update_job(b.jid, quiet=True, hold=None)
        worker.launch(b.jid, j.get("engine"))
    store.changed()
    return {"ok": True}


def late(worker, jid):
    """말씀하신 때가 됐다. → 그때까지 나온 결과가 있어 마치기 시작했나"""
    b = book(worker.store, jid)
    if not b.until or time.time() < b.until or not b.t["ver"] or b.t["end"]:
        return False
    with oops.quiet(ValueError, KeyError):
        enough(worker.store, worker, jid)
        return True
    return False


def fine(store, jid):
    """직접 보실 것만 남은 일을 보고 좋다고 하셨다: 그것까지 통과로 적으면 완주다. AI 는 더 부르지 않는다."""
    b = book(store, jid)
    if b.t["end"] == "left" and b.yours():
        b.add("say", ok=b.yours())
        store.changed()
    return {"ok": True}


DOING = {"make": "만들고 있어요", "plan": "끝의 기준을 정하고 있어요", "look": "다른 AI 가 직접 해 보고 있어요", "fix": "안 되는 것을 고치고 있어요",
         "words": "새로 말씀하신 것을 하고 있어요", "polish": "조금 더 다듬고 있어요", "merge": "원본과 합치고 있어요"}
SUM = {"": "{all}개 중 {ok}개 통과", "done": "완주 · {all}개 모두 통과", "left": "{all}개 중 {ok}개 통과 · {rest}개는 직접 봐 주세요", "enough": "{all}개 중 {ok}개까지 통과하고 마쳤어요"}


def now(j):
    """완주가 지금 하는 것 한 줄. 일의 줄(jobs.finish)만 보고 적으므로 목록에서도 쓴다. 완주가 아니면 ""."""
    if j.get("effort") != route.FINISH or not j.get("finish"):
        return ""
    return "차례를 기다려요" if j["status"] == "queued" else DOING.get(json.loads(j["finish"])["do"], "마무리하고 있어요")


def public(store, jid):
    """화면이 읽는 것: 지금 모습(state)과 한 줄(say), 몇 개나 됐나(sum), 기준의 표(rows), 누를 수 있는 것(acts)."""
    import jobctl
    j = store.job(int(jid))
    if not j or not store.q("SELECT 1 FROM finish_log WHERE job_id=? LIMIT 1", (int(jid),)):
        raise KeyError(jid)
    b, why = book(store, jid), jobctl.of(j).get("why")
    with b.lock:
        t, live = b.t, j["status"] in ("queued", "running")
        state = ("done" if t["end"] == "finish" or t["end"] == "left" and not b.yours() else t["end"]) or (
            "enough" if not live else "working" if not why else "paused" if why == "user" else "you" if why in jobctl.YOURS + ("login", "disk") else "rest")
        do = (t["step"] or {}).get("do") if state == "working" else ""
        busy, rows, (ok, _) = set((b.arg if do == "look" else b.arg[0] if do == "fix" else None) or ()), [], b.tally()
        for n, k, text, c in b.rows():
            got, mark = b.why.get(k) or {}, c["claim"] or "unknown"
            note = "" if mark == "pass" else ("확인하는 중" if do == "look" else "하는 중" if b.unheard([k]) else "고치는 중") if k in busy else (
                {"fail": "안 됨", "human": "직접 보실 것"}.get(mark) or ("확인 못 함" if t["end"] else ""))
            rows.append({"n": n, "text": "하신 말씀 그대로" if k == "0" else " ".join(text.split())[:300], "mark": mark, "note": note, "how": got.get("how") or "",
                         "by": got.get("who") or [], "shot": "/jobs/%d/finish/shot/%d" % (b.jid, n) if pic(b.jid, got.get("shot")) else ""})
        end = [jobctl.act(j, "enough", "지금 결과로 마치기", "finish", act="enough")] if live and t["ver"] and not t["end"] else []
        acts = [jobctl.act(j, "fine", "직접 봤어요, 잘 돼요", "finish", act="fine")] if state == "left" else end if not live or t["end"] else (
            jobctl.line(j)["acts"] if why else [jobctl.act(j, "pause", "멈추기", "pause")]) + end
        tally = SUM.get(state, SUM[""]).format(all=len(rows), ok=ok, rest=len(rows) - ok) if b.why else ""
        return {"id": b.jid, "state": state, "say": jobctl.why(j) or (now(j) if state == "working" else tally), "sum": tally, "ok": ok, "all": len(rows),
                "round": t["rounds"], "ver": t["ver"], "rows": rows, "acts": acts, "until": b.until}


def card(store, j):
    """결과 카드에 붙는 것(onecard 의 fin). 완주가 아니면 None. 멈춘 까닭은 카드의 다른 줄이 말하므로 여기는 몇 개나 됐는지만 적는다."""
    if not now(j):
        return None
    got = public(store, j["id"])
    say, more = (got["say"], got["sum"]) if got["state"] == "working" else (got["sum"] or "아직 확인하기 전이에요", "")
    return dict({k: got[k] for k in ("state", "ok", "all", "rows", "acts")}, say=say, sum=more)


def pic(jid, path):
    """확인하며 찍은 사진의 길. AI 가 적은 길이므로 이 일의 이름으로 둔 그림일 때만 돌려주고, 아니면 ""."""
    if not path or not str(path).lower().endswith(SHOTS):
        return ""
    top = os.path.realpath(os.path.join(_mod().WORK_DIR, config.drafts()))
    real = os.path.realpath(os.path.join(top, str(path)))
    mine = unicodedata.normalize("NFC", real).startswith(unicodedata.normalize("NFC", os.path.join(top, "플롭-%d-" % int(jid))))
    return real if mine and os.path.isfile(real) else ""


def install(srv):
    def g(fn):
        def r(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except KeyError:
                raise srv.Bad(404, "찾지 못했어요.")
            except ValueError as e:
                raise srv.Bad(400, str(e))
        return r

    def act(h, qs, jid):
        what = h.body().get("act")
        if what == "fine":
            return fine(srv.STORE, jid)
        if what != "enough":
            raise ValueError("act 는 enough 나 fine 이에요.")
        return enough(srv.STORE, srv.WORKER, jid)

    def shot(h, qs, jid, n):
        b = book(srv.STORE, jid)
        path = pic(jid, next((b.why[k].get("shot") for i, k, _, _ in b.rows() if i == int(n) and k in b.why), ""))
        if not path:
            raise KeyError(n)
        with open(path, "rb") as f:
            h._send_pic(f.read(), h.FILE_KINDS[os.path.splitext(path)[1].lower()][1])

    def liked(out, mid, done, *a, **k):
        m = srv.STORE.mine(mid)
        if out and done and m.get("job_id") and m.get("kind") == "check":
            fine(srv.STORE, m["job_id"])
    hooks.post(srv.STORE, "set_mine", liked, by="finish")

    srv.ROUTES += [(r"/jobs/(\d+)/finish", "GET", g(lambda h, qs, jid: public(srv.STORE, jid))), (r"/jobs/(\d+)/finish", "POST", g(act)),
                   (r"/jobs/(\d+)/finish/shot/(\d+)", "GET", g(shot))]
    with oops.quiet():
        sweep(srv.STORE)
    return True
