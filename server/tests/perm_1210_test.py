#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""권한 네 단계 시험 (perm-1210): Basic·Manual·Auto·Super 하나로 고르고, 옛 값을 옮기고, 입력창·줄·프로젝트·AI·일마다 단계(보기만 포함),
Auto 의 검토 AI 답 읽기·이번만 허용, Super 사본, 바깥 통로는 Basic 까지, 확인 카드 '이 일 동안'·모두 허용·모두 거절·권한 기록·지금 단계 묻기·시작 전 카드 고쳐서.  python3 tests/perm_1210_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub-perm-"))
os.environ["HUB_DATA"] = tmp + "/unit"
os.makedirs(tmp + "/unit")
os.environ.pop("HUB_CONFIG", None)
os.environ.pop("HUB_SUPER", None)
import config, permissions as P, permmode as M, review, superpower  # noqa: E402

n = 0


def check(name, cond):
    global n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    n += 1


def save(d):
    config.save(P.patch(d))
    config.reload()


print("1. 단계 하나, 넷")
check("처음은 Basic", M.stored() == "basic" and P.overview()["level"] == "basic")
check("단계 이름 넷, 영어", [(x["id"], x["label"]) for x in P.overview()["levels"]] == [("basic", "Basic"), ("manual", "Manual"), ("auto", "Auto"), ("super", "Super")])
check("아이콘은 Super 에만", [x.get("icon") for x in P.overview()["levels"]] == [None, None, None, "super"])
check("Manual 표 묶음과 고르는 말", len(P.overview().get("manual_groups") or []) >= 5 and P.overview().get("mode_labels", {}).get("block") == "허용 안 함")
check("Auto·Super 는 켤 때 경고 글", all(x.get("warn") for x in P.overview()["levels"][2:]) and not any(x.get("warn") for x in P.overview()["levels"][:2]))
for lv, f in (("auto", "allow_every"), ("super", "super_mode")):
    save({"level": lv})
    check("%s 를 고르면 옛 스위치도 함께 (%s)" % (lv, f), M.stored() == lv and config.get().get(f) is True)
save({"level": "basic"})
check("Basic 으로 내리면 옛 스위치 모두 꺼짐", not any(config.get().get(k) for k in ("allow_all", "allow_most", "allow_every", "super_mode")))
for word, lv in (("yolo", "auto"), ("욜로", "auto"), ("manual", "manual"), ("매뉴얼", "manual"), ("basic", "basic"), ("ask", "basic"), ("기본", "basic"), ("오토", "auto"), ("울트라", "super"), ("ultra", "super"), ("슈퍼모드", "super"), ("plan", "read")):
    check("이름으로도 받음: " + word, M.norm(word) == lv)
save({"level": "read"})
check("Read only 도 기본 단계로 (첫 실행 메뉴)", M.stored() == "read" and P.overview()["level"] == "read" and P.overview()["level_read"]["hint"] == "읽기만"
      and P.policy()["write_work"] == "block")
save({"level": "basic"})

print("2. 옛 값 옮기기")
for old, lv in (({"allow_every": True}, "auto"), ({"super_mode": True, "allow_every": True}, "super"), ({"allow_most": True}, "auto"),
                ({"allow_all": True}, "auto"), ({"perm_level": "all"}, "auto"), ({"perm_level": "ultra"}, "super"), ({}, "basic")):
    check("옛 설정 %s → %s" % (old, lv), M.stored(dict(old)) == lv)
save({"preset": "none"})
check("옛 '안 묻기' 묶음은 오토", M.stored() == "auto")
save({"super_mode": True})
save({"super_mode": False})
check("슈퍼모드를 끄면 오토로", M.stored() == "auto")
save({"modes": {"command": "ask"}})
check("항목을 하나씩 정하면 Manual 로", M.stored() == "manual" and P.policy()["command"] == "ask")
save({"level": "basic"})
check("Basic 은 plop 기본값을 쓰고 Manual 표는 그대로", P.policy()["command"] == P.PRESETS["normal"]["modes"]["command"] and config.get()["permissions"]["command"] == "ask")
save({"level": "manual"})
check("Manual 로 돌아가면 내 표대로", M.stored() == "manual" and P.policy()["command"] == "ask")
save({"modes": {"web": "block"}})
save({"level": "auto"})
check("단계를 바꿔도 '허용 안 함'은 남음", config.get()["permissions"]["web"] == "block" and P.policy()["web"] == "block")
save({"modes": {"web": "allow"}})

print("3. 단계마다 정책")
save({"level": "auto"})
po = P.policy()
check("오토: 설치·보내기는 검토 AI 로 넘김(정책은 허용)", po["install"] == "allow" and po["send"] == "allow" and po["outbox"] == "allow")
check("오토: plop 권한은 묻고 지우기는 금지", po["system"] == "ask" and po["delete"] == "block")
check("오토: 안전선은 비밀 파일을 거절", P.every_stop("secret", "Read", {"file_path": "/x/.env"}) == P.EVERY_SECRET)
check("오토: 검토 AI 가 볼 것", all(review.wants(c, "x", {}) for c in ("install", "send", "outbox", "press", "unclear", "hub")) and not review.wants("command", "x", {}))
save({"level": "super"})
po = P.policy()
check("슈퍼모드: 일상 작업 허용, 중요한 일 확인", all(po[v] == "allow" for v in ("command", "read_out", "write_work", "write_out", "install", "press", "hub")) and all(po[v] == "ask" for v in ("secret", "servers", "system", "send", "delete")))
check("슈퍼모드: 자동 거절 대신 별도 확인", P.every_stop("secret", "Read", {"file_path": "/x/.env"}) is None and P.every_stop_text("임시 폴더를 지워도 될까요") is None)
check("슈퍼모드: 키 보관소와 연결 보호", P.mode("lifeline") == P.mode("keybox") == "block")
save({"level": "auto"})
check("오토로 내리면 Claude 끄기는 다시 금지", P.mode("lifeline") == "block")
os.environ["HUB_SUPER"] = "0"
save({"level": "super"})
check("HUB_SUPER=0 이면 슈퍼모드라도 사본·기록 쪽은 꺼짐", not M.ultra())
check("서버에서 Super를 끄면 요청도 기본 권한을 넘지 않음", M.effective({"perm_level":"super"}) == "basic" and M.of_job(1, c={"perm_jobs":{"1":"super"}})[0]=="basic")
os.environ.pop("HUB_SUPER")
save({"level": "basic"})

print("4. 입력창·줄·프로젝트·AI·일마다 단계, 보기만")
FACTS = {7: {"entry": 70, "thread": 700, "project": "모임", "engine": "codex"}, 8: {"entry": 80, "thread": 800, "project": "숲", "engine": "claude"}}
M.LOOKUP = lambda jid: FACTS.get(jid, {})
save({"engine_level": {"engine": "codex", "level": "basic"}, "level": "auto"})
check("AI 마다: Codex 는 Basic", M.of_job(7) == ("basic", "engine") and M.of_job(8) == ("auto", "base"))
save({"project_level": {"project": "모임", "level": "auto"}})
check("프로젝트가 AI 보다 좁다", M.of_job(7) == ("auto", "project"))
save({"thread_level": {"thread": 700, "level": "super"}})
check("줄이 프로젝트보다 좁다", M.of_job(7) == ("super", "thread") and M.ultra(7) and not M.ultra(8))
save({"entry_level": {"entry": 70, "level": "read"}})
check("입력창에서 고른 것이 줄보다 좁다", M.of_job(7) == ("read", "entry"))
save({"job_level": {"job": 7, "level": "basic"}})
check("일 하나에 정한 것이 가장 좁다", M.of_job(7) == ("basic", "job"))
save({"job_level": {"job": 7, "level": "base"}})
with M.bound(7):
    po = P.policy()
    check("보기만: 읽기는 되고 쓰기·실행·보내기는 금지", po["read_out"] == "allow" and po["write_work"] == "block" and po["command"] == "block" and po["send"] == "block")
    check("보기만: 읽기만 하는 연결 도구는 됨", po["tools_read"] == "allow" and P.classify("mcp__x__list_events", {}, "/w")[0] == "tools_read")
check("걸어 둔 단계는 그 일 동안만", M.effective() == "auto")
ov = P.overview()
check("화면에 범위별 단계가 보임", ov["level_threads"] == {"700": "super"} and ov["level_engines"] == {"codex": "basic"} and ov["level_entries"] == {"70": "read"}
      and ov["supermode"]["threads"] == [700])
for k, f, name in (("entry_level", "perm_entries", "entry"), ("thread_level", "perm_threads", "thread"), ("project_level", "perm_projects", "project"), ("engine_level", "perm_engines", "engine")):
    save({k: {name: {"entry": 70, "thread": 700, "project": "모임", "engine": "codex"}[name], "level": "base"}})
check("기본으로 돌리면 모두 기본 단계", M.of_job(7) == ("auto", "base"))
try:
    P.patch({"thread_level": {"thread": 1, "level": "max"}})
    check("틀린 단계는 거절", False)
except ValueError:
    check("틀린 단계는 거절", True)
FACTS[9] = {"entry": 90, "thread": 900, "src": "signal"}
check("바깥 통로로 온 부탁은 Auto 여도 Basic 까지", M.of_job(9) == ("basic", "outside") and M.of_job(8) == ("auto", "base"))
save({"entry_level": {"entry": 90, "level": "auto"}})
check("그 부탁에 사람이 정한 단계는 그대로", M.of_job(9) == ("auto", "entry"))
save({"entry_level": {"entry": 90, "level": "base"}})
check("비밀이 든 연결 도구 읽기는 따로 본다", P.classify("mcp__x__read_file", {"path": "/a/credentials.json"}, "/w")[0] == "secret")
M.LOOKUP = None
save({"level": "basic"})

print("5. 오토의 검토 AI")
check("답 읽기: 허용", review.parse("ALLOW 작업 폴더 안 정리라 괜찮아요") == {"ok": True, "why": "작업 폴더 안 정리라 괜찮아요"})
check("답 읽기: 거절", review.parse("DENY: 다른 사람 폴더를 고쳐요")["ok"] is False)
check("답 읽기: 모르면 사람에게", review.parse("ASK") == {} and review.parse("음…") == {})
said = review.judge("unclear", "Bash", {"command": "eval $X"}, job={"id": 1, "title": "시험"}, ask=lambda p: "ALLOW 괜찮아요")
check("검토 AI 가 허용", said.get("ok") is True)
check("같은 동작은 다시 묻지 않음", review.judge("unclear", "Bash", {"command": "eval $X"}, job={"id": 1}, ask=lambda p: 1 / 0).get("ok") is True)
for i in range(3):
    review.judge("press", "Bash", {"command": "cliclick c:%d,1" % i}, job={"id": 2}, ask=lambda p: "DENY 위험")
check("세 번 연달아 위험하면 그 일은 사람에게", review.judge("press", "Bash", {"command": "cliclick c:9,9"}, job={"id": 2}, ask=lambda p: "ALLOW") == {})
check("검토 AI 가 답을 못 하면 사람에게", review.judge("hub", "Bash", {"command": "x y"}, job={"id": 3}, ask=lambda p: None) == {})

print("6. 슈퍼모드 사본")
src = tmp + "/files"
os.makedirs(src + "/sub")
open(src + "/a.txt", "w").write("A")
open(src + "/sub/b.txt", "w").write("B")
saved = superpower.backup(5, "Edit", {"file_path": src + "/a.txt"}, data_dir=tmp + "/unit")
check("고치기 전 파일 사본", saved and any("a.txt" in f for _, _, f in os.walk(tmp + "/unit/super/backup/5")))
saved = superpower.backup(6, "Bash", {"command": "rm -rf %s/sub" % src}, data_dir=tmp + "/unit")
check("지우기 전 폴더 사본", saved and any("b.txt" in f for _, _, f in os.walk(tmp + "/unit/super/backup/6")))
check("없는 파일은 건너뜀", superpower.backup(7, "Write", {"file_path": src + "/new.txt"}, data_dir=tmp + "/unit") == [])
check("읽기만 하는 명령은 사본 없음", superpower.backup(8, "Bash", {"command": "cat a | sed -E 's/x/y/'; ls %s/" % src}, data_dir=tmp + "/unit") == [])
check("제자리 고치기는 사본", superpower.backup(8, "Bash", {"command": "sed -i '' 's/x/y/' %s/a.txt; ls %s/" % (src, src)}, data_dir=tmp + "/unit") != [])
superpower.backup(9, "Bash", {"command": "mv %s /nowhere" % tmp}, data_dir=tmp + "/unit")
check("사본 자리를 품은 폴더도 한 겹만", not os.path.exists(tmp + "/unit/super/backup/9/" + os.listdir(tmp + "/unit/super/backup/9")[0] + os.path.realpath(tmp) + "/unit/super/backup"))

print("7. 서버: 이 일 동안·모두 허용·모두 거절·권한 기록·지금 단계·입력창에서 고르기")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
os.makedirs(WORK + "/_AI작업실")
os.makedirs(tmp + "/data")
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1", HUB_PROBE="0")
for k in ("HUB_PARALLEL", "PLOP_INSIDE", "HUB_SUPER"):
    env.pop(k, None)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def ask(jid, tool, inp):
    return call("/internal/asks", {"tool_name": tool, "tool_input": inp, "job_id": jid})[1]


os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK)
import store as store_mod  # noqa: E402
st = store_mod.Store(tmp + "/data/hub.db")
j1 = st.add_job(None, "시험 일 하나", "시험 일 하나", "작업실", [], status="done")
j2 = st.add_job(None, "시험 일 둘", "시험 일 둘", "작업실", [], status="done")
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
for _ in range(60):
    try:
        urllib.request.urlopen(BASE + "/health", timeout=2)
        break
    except Exception:
        time.sleep(0.25)
try:
    code, p = call("/permissions", {"level": "basic"})
    check("화면에서 단계 고르기", code == 200 and p.get("level") == "basic" and len(p.get("levels") or []) == 4)
    r = ask(j1, "Bash", {"command": "brew install ffmpeg"})
    check("매뉴얼: 설치는 카드", r.get("status") == "pending")
    call("/ask/%d" % r["id"], {"allow": True, "scope": "job"})
    check("이 일 동안 허용하면 같은 일은 다시 묻지 않음", ask(j1, "Bash", {"command": "brew install ffmpeg"}).get("status") == "allowed")
    check("다른 일은 다시 묻는다", ask(j2, "Bash", {"command": "brew install ffmpeg"}).get("status") == "pending")
    a2 = ask(j2, "Bash", {"command": "pip install requests"})
    code, r = call("/asks/allow", {})
    check("모두 허용은 기다리는 카드를 한 번에", code == 200 and len(r.get("allowed") or []) >= 2
          and call("/internal/asks/%d" % a2["id"])[1].get("status") == "allowed")
    first = st.add_ask("설치", "같은 제목", "하나", "test")
    late = st.add_ask("설치", "같은 제목", "둘", "test")
    special = [st.add_ask(kind, kind, "별도 확인", "test", mac=kind=="Mac에서 직접")
               for kind in ("Mac에서 직접", "키", "시작 전", "고르기", "올리기")]
    special.append(st.add_ask("설치", "기한 지남", "셋", "test", blocking=False, timeout=-1))
    def selected(ids, allow=True):
        return call("/asks/selected", {"ids": ids, "allow": allow})
    check("묶음의 잘못된 번호와 답은 처리하지 않는다", selected([first, True])[0] == 400 and selected([first], 1)[0] == 400)
    check("빈 목록은 아무것도 하지 않는다", selected([]) == (200, {"decided": []}))
    got = selected([first, first]+special)
    check("보인 번호만 한 번 처리", got == (200, {"decided": [first]})
          and all(st.ask(i)["status"] == "pending" for i in special[:-1]+[late])
          and st.ask(special[-1])["status"] in ("pending", "expired"))
    check("이미 답한 카드와 새 카드 구분", selected([first, late], False) == (200, {"decided": [late]})
          and st.ask(first)["status"] == "allowed" and st.ask(late)["status"] == "denied")
    for i in special:
        st.decide(i, False)
    one, two = [st.msg_send("sample", title, kind="alert", quiet=True) for title in ("하나", "둘")]
    question = st.msg_send("sample", "답", kind="ask", options=["네", "아니요"])
    check("읽음 한 건", call("/msg/%d/read" % one, {})[0] == 200)
    import concurrent.futures
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        codes = list(pool.map(lambda n: call("/msg/%d/reply" % question, {"option": n})[0], [0, 1]))
    check("두 기기의 답은 하나만 기록", sorted(codes)==[200,409] and len(st.q("SELECT id FROM msgs WHERE reply_to=?", (question,))) == 1)
    check("다른 알림은 계속 안 읽음", [x["read"] for x in st.q("SELECT read FROM msgs WHERE id IN (?,?,?) ORDER BY id", (one,two,question))] == [1,0,1])
    a3 = ask(j2, "Bash", {"command": "npm install left-pad"})
    a4 = ask(j2, "Bash", {"command": "gem install rails"})
    code, r = call("/asks/deny", {"job": j2, "note": "설치 없이 해 주세요"})
    g = call("/internal/asks/%d" % a3["id"])[1]
    check("모두 거절은 그 일의 카드를 한 번에, 까닭은 AI 에게", code == 200 and set(r.get("denied") or []) >= {a3["id"], a4["id"]}
          and g.get("status") == "denied" and "설치 없이" in json.dumps(g, ensure_ascii=False))
    r = ask(j1, "Bash", {"command": "rm -rf %s/_AI작업실/x" % WORK})
    check("지우기는 매뉴얼에서 거절", r.get("status") == "denied")
    code, lg = call("/permissions/log?days=7")
    check("권한 기록 7일", code == 200 and lg["counts"]["denied"] >= 1 and set(lg["counts"]) == {"auto", "asked", "denied", "super"})
    code, lg = call("/permissions/log?job=%d" % j2)
    check("일 하나가 쓴 권한만", code == 200 and lg.get("job") == j2 and lg["rows"] and all(x["job"] == j2 for x in lg["rows"]))
    code, p = call("/permissions", {"job_level": {"job": j2, "level": "read"}})
    check("일 하나를 보기만으로", code == 200 and ask(j2, "Write", {"file_path": WORK + "/a.txt", "content": "x"}).get("status") == "denied"
          and ask(j1, "Write", {"file_path": WORK + "/_AI작업실/a.txt", "content": "x"}).get("status") in ("allowed", "pending"))
    code, o = call("/permissions/of?job=%d" % j2)
    check("일의 지금 단계와 어디서 정했는지", code == 200 and o["level"] == "read" and o["from"] == "job" and o["label"] == "Read only")
    code, o = call("/permissions/of?thread=99999")
    check("줄의 지금 단계(정한 것 없으면 기본)", code == 200 and o["level"] == "basic" and o["from"] == "base" and o["own"] is None)
    call("/permissions", {"thread_level": {"thread": 99999, "level": "auto"}})
    code, o = call("/permissions/of?thread=99999")
    check("줄에 오토를 정하면 그 줄은 오토", o["level"] == "auto" and o["from"] == "thread" and o["own"] == "auto")
    code, out = call("/capture", {"text": "보고서 파일 정리해 줘", "src": "app", "mode": "task", "perm": "read"})
    ids = [x["id"] for x in out.get("parts") or []]
    check("입력창에서 보기만을 골라 보냄", code == 200 and ids and (out.get("perm") or {}).get("level") == "read")
    code, o = call("/permissions/of?job=%d" % ids[0])
    check("그 부탁에서 나온 일은 보기만", o["level"] == "read" and o["from"] in ("entry", "job"))
    code, p = call("/permissions")
    check("화면에 입력창에서 고른 것이 보임", any(v == "read" for v in (p.get("level_entries") or {}).values()))
    rid = st.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,tool_name,tool_input,note,blocking,created,decided,cat) VALUES(?,?,?,?,?,0,'denied',?,?,?,1,?,?,?)",
               (j1, "확인", "설치", "brew install wget", "", "Bash", json.dumps({"command": "brew install wget"}, ensure_ascii=False), "검토 AI: 위험", time.time(), time.time(), "install"))
    code, lg = call("/permissions/log?job=%d" % j1)
    check("검토 AI 가 막은 줄에 '이번만 해도 돼요' 표시", any(x["id"] == rid and x.get("pass") for x in lg["rows"]))
    code, r = call("/permissions/pass", {"id": rid})
    code2, _ = call("/permissions/pass", {"id": a3["id"]})
    check("이번만 허용은 검토 AI 가 막은 줄만", code == 200 and r.get("ok") and code2 == 409)
    call("/permissions", {"level": "auto"})
    r = ask(j1, "Bash", {"command": "brew install wget"})
    check("같은 동작이 한 번 지나감", r.get("status") == "allowed" and "이번만" in json.dumps(call("/internal/asks/%d" % r["id"])[1], ensure_ascii=False))
    call("/permissions", {"level": "basic"})
    bid = st.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,blocking,created) VALUES(?,?,?,?,?,0,'pending',1,?)",
               (j2, "시작 전", "시작하기 전에 볼까요", "다섯 줄", "", time.time()))
    code, _ = call("/ask/%d" % bid, {"allow": True, "fix": "표 대신 목록으로"})
    check("시작 전 카드 '이렇게 고쳐서'는 그 일에 남음", code == 200 and "표 대신 목록으로" in json.dumps(st.job(j2), ensure_ascii=False))
    print("모두 통과 (%d)" % n)
finally:
    srv.terminate()
    try:
        srv.wait(timeout=10)
    except Exception:
        srv.kill()
