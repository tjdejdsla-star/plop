#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plop 화면 찍기 하나로 + 영상(capture-1210) 시험. 임시 폴더·임시 서버로만 돈다(진짜 plop·AI 안 부름, 가상 아이폰 안 켬).
python3 tests/capture_1210_test.py   (QUICK=1 이면 크롬·영상 만들기 빼고)"""
import json, os, shutil, socket, subprocess, sys, tempfile, time, types, urllib.request, urllib.error
from _tools import check
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HERE = os.environ.get("PLOP_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)


T = os.path.realpath(tempfile.mkdtemp(prefix="capture1210-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=T + "/Work", PLOP_PROBE="0",
                  PLOP_SELF_RESTART="0", PLOP_SIGNALS="0", PLOP_ADDONS="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import capture, store  # noqa: E402
DR = config.drafts()
DRA = os.path.join(T + "/Work", DR)
os.makedirs(DRA, exist_ok=True)
st = store.Store(T + "/data/plop.db")

print("[이름 알아보기]")
R = capture.CLIP_RX
check("영상 이름", R.match("플롭-12-영상-누르면 내려감.mp4") and R.match("플롭-12-영상.mov"))
check("사진·다른 이름은 아님", not R.match("플롭-12-후-첫 화면.jpg") and not R.match("플롭-12-볼것.mp4") and not R.match("플롭-x-영상-a.mp4"))

print("[일마다 영상 찾기]")
jid = st.add_job(None, "원문", "물방울 움직임 고치기", "plop", "", status="done")
kid = st.add_job(None, "원문", "딸린 미션", "plop", "", status="done")
st.x("UPDATE jobs SET parent=? WHERE id=?", (jid, kid))
other = st.add_job(None, "원문", "다른 일", "plop", "", status="done")


def mk(name, data=b"\0\0\0\x18ftypmp42", age=0):
    p = os.path.join(DRA, name)
    open(p, "wb").write(data)
    t = time.time() - age
    os.utime(p, (t, t))
    return p


mk("플롭-%d-영상-첫 장면.mp4" % jid, age=30)
mk("플롭-%d-영상-미션 장면.mp4" % kid, age=20)
mk("플롭-%d-영상-남의 것.mp4" % other)
mk("플롭-%d-영상-빈 것.mp4" % jid, data=b"")
got = capture.clips(st, jid, T + "/Work", DR)
check("내 일과 딸린 미션 것만, 찍은 차례로", [c["caption"] for c in got] == ["첫 장면", "미션 장면"], got)
check("경로는 Work 기준", got[0]["path"] == os.path.join(DR, "플롭-%d-영상-첫 장면.mp4" % jid), got[0])
for i in range(4):
    mk("플롭-%d-영상-더 %d.mp4" % (jid, i), age=10 - i)
check("셋까지만", len(capture.clips(st, jid, T + "/Work", DR)) == capture.CLIP_MAX)
check("없는 일은 빈 목록", capture.clips(st, 99999, T + "/Work", DR) == [] and capture.clips(st, "x", T + "/Work", DR) == [])

print("[보고에 넣기]")
rep = {"head": "고쳤어요", "show_files": [{"path": "_AI/drafts/플롭-1-시안.html", "caption": "시안"}]}
check("맨 앞에 넣음", capture.add_clips(rep, got) and [f["caption"] for f in rep["show_files"]] == ["첫 장면", "미션 장면", "시안"], rep)
check("두 번 넣어도 같음", not capture.add_clips(rep, got) and len(rep["show_files"]) == 3)
rep2 = {"show_files": [{"path": got[0]["path"], "caption": "AI 가 적은 설명"}]}
capture.add_clips(rep2, got)
check("AI 가 이미 적은 영상은 그 자리·설명 그대로", rep2["show_files"][1] == {"path": got[0]["path"], "caption": "AI 가 적은 설명"} and len(rep2["show_files"]) == 2, rep2)
rep3 = {"show_files": [{"path": "a%d" % i} for i in range(6)]}
capture.add_clips(rep3, got)
check("여섯 칸을 넘지 않음(영상이 앞)", len(rep3["show_files"]) == 6 and rep3["show_files"][0]["caption"] == "첫 장면")
check("영상 없으면 그대로", not capture.add_clips({"show_files": []}, []))

print("[일 끝날 때 저절로]")


class FakeWorker:
    def __init__(self):
        self.store = st

    def _report(self, jid, j, text, summary=None):
        return {"head": "고쳤어요"}


fake_worker = types.SimpleNamespace(Worker=FakeWorker, WORK_DIR=T + "/Work")
import readable  # noqa: E402
raw_show = readable.show_for
readable.show_for = lambda d, rep, H: ([{"kind": "video", "url": "/done/1/show/0", "name": "플롭-1-영상-장면.mp4"},
                                        {"kind": "video", "url": "/done/1/show/1", "name": "광고.mp4", "caption": "광고"}], None)
capture.install(types.SimpleNamespace(worker_mod=fake_worker))
w = FakeWorker()
out = w._report(jid, {"title": "t"}, "본문")
saved = json.loads(st.q("SELECT report FROM jobs WHERE id=?", (jid,))[0]["report"])
check("보고에 영상이 들어가고 DB 에도 저장", out["show_files"][0]["caption"] == "첫 장면" and saved["show_files"] == out["show_files"], saved)
os.environ["PLOP_CAPTURE"] = "0"
check("끄면 그대로", "show_files" not in w._report(jid, {"title": "t"}, "본문"))
del os.environ["PLOP_CAPTURE"]
sh, _ = readable.show_for({}, {}, None)
check("찍은 영상에만 clip 표시·설명 없으면 '움직임'", sh[0].get("clip") and sh[0]["caption"] == "움직임" and not sh[1].get("clip"), sh)
readable.show_for = raw_show

print("[지시문·도구 정돈]")
work = open(os.path.join(HERE, "prompts/work.md"), encoding="utf-8").read()
check("일 지시문: 찍기는 한 도구, 영상 방법 있음", "tools/appshot.mjs" in work and "둘째 칸을 `영상`" in work and "capture-1210" in work)
check("일 지시문: 따로 녹화 명령 없음", "recordVideo" not in work and "simctl io booted" not in work)
check("일 지시문: 가상 아이폰 새로 만들지 않기 줄은 그대로", "simctl create` 금지" in work)
ver = open(os.path.join(HERE, "prompts/verify.md"), encoding="utf-8").read()
check("검토 지시문도 같은 도구", "appshot.mjs {shots}/플롭-" in ver and "`영상`" in ver)
na = os.path.join(HERE, "tools/newapp/newapp.sh")
check("새 앱 만들기 문법", subprocess.run(["bash", "-n", na]).returncode == 0)
nas = open(na, encoding="utf-8").read()
check("새 앱 만들기: 가상 아이폰 새로 안 만듦·appshot 으로 찍음", "simctl create" not in nas and "appshot.mjs" in nas and "clip)" in nas)
fl = open(os.path.join(HERE, "flow.py"), encoding="utf-8").read()
check("올리기 카드에 영상도", 's.get("clip")' in fl)

if os.environ.get("QUICK") != "1":
    print("[찍기 도구]")
    shot = os.path.join(HERE, "tools/appshot.mjs")
    node = shutil.which("node") or os.path.expanduser("~/.local/bin/node")
    page = os.path.join(T, "page.html")
    open(page, "w").write("<!doctype html><meta charset=utf-8><style>body{margin:0;background:#f5f5f2}#d{width:60px;height:60px;border-radius:50%;"
                          "background:#111;margin:80px auto;transition:transform .6s}#d.go{transform:translateY(300px)}</style>"
                          "<p id=s style='margin:20px'>비밀 010-0000-0000</p><button id=b onclick=\"d.classList.toggle('go')\">눌러</button><div id=d></div>")
    P = os.path.join(DRA, "플롭-%d" % jid)

    def sh_(*a):
        r = subprocess.run([node, shot, *a], capture_output=True, text=True, timeout=240)
        return r.returncode, r.stdout + r.stderr

    c, o = sh_("-h")
    check("쓰는 법", c == 0 and "영상" in o and "--steps" in o, o)
    c, o = sh_(P, "중간", "x", "web", page)
    check("잘못된 칸은 2", c == 2, o)
    c, o = sh_(P, "영상", "x", "web", page, "--steps", "jump 1")
    check("모르는 걸음은 2", c == 2 and "모르는 걸음" in o, o)
    c, o = sh_("보기", "https://example.invalid/web/index.html", "--fixture", "workbench")
    check("작업실 예시는 로컬 파일만", c == 2, o)
    c, o = sh_("보기", os.path.join(HERE, "web", "index.html"), "--fixture", "workbench",
               "--js", "fetch('/desktop').then(r=>r.json()).then(d=>d.items.map(x=>x.phase))")
    check("별도 서버 없이 작업실 예시 자료", c == 0 and "https://plop.test/" in o
          and '["me","run","new","later","done"]' in o, o)
    broken = os.path.join(T, "broken.html")
    open(broken, "w").write("""<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width"><style>body{margin:0;font:16px sans-serif}.wide{width:520px;background:#ddd}
        .cut,.out{width:90px;height:24px;border:1px solid #000}.cut{overflow:hidden;white-space:nowrap}.l,.r{width:300px;height:50px;background:#ccc}.r{margin:-50px 0 0 calc(100% - 300px)}
        .row{position:relative}.badge{position:absolute;left:0;top:0}.dots{width:80px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}</style><div class=wide>표가 넓어요</div>
        <div class=cut>아주 긴 단추 이름이에요</div><div class=out>칸보다 훨씬 긴 글이 두세 줄로 내려와요</div><p>사이</p><div class=row><div class=l>왼쪽</div><div class=r>오른쪽</div><span class=badge>새로 온 것</span></div>
        <p class=dots>말줄임표로 줄인 것은 괜찮아요</p>""")
    c, o = sh_("보기", broken)
    check("폭마다 겹치고 넘치고 잘린 곳을 재 준다", c == 0 and "살펴볼 곳 4개" in o and "폭 320~500: 화면이 옆으로" in o and "폭 320~580: 「왼쪽」 div.l, 「오른쪽」 div.r" in o and "div.cut 글이 잘림" in o and "div.out 글이 칸 밖으로" in o, o)
    c, o = sh_("보기", page)
    c2, o2 = sh_("보기", broken, "--w", "400", "--h", "800")
    check("멀쩡하면 한 줄, 폭을 정하면 재지 않는다", "어디서도 겹치거나" in o and "폭 320~1440" not in o2, o + o2)
    r = subprocess.run([node, shot, "보기", page], capture_output=True, text=True, timeout=5, env={**{k: v for k, v in os.environ.items() if k != "PLOP_CAGE"}, "SANDBOX_RUNTIME": "1"})
    check("샌드박스 안이면 기다리지 않고 까닭을 말한다", r.returncode == 3 and "따로 실행" in r.stdout + r.stderr, r.stdout + r.stderr)
    c, o = sh_(P, "전", "첫 화면", "web", page)
    c2, o2 = sh_(P, "후", "첫 화면", "web", page, "--js", "d.classList.add('go')", "--mask", "0,0,1,0.1")
    check("전후 사진(가리기 포함)", c == 0 and c2 == 0 and os.path.exists(P + "-후-첫 화면.jpg"), o + o2)
    c, o = sh_(P, "영상", "누르면 내려감", "web", page, "--secs", "3", "--steps", "wait 300; click #b; wait 900; click #b", "--cap", "0,3,눌러 보기")
    mp4 = P + "-영상-누르면 내려감.mp4"
    check("웹 영상", c == 0 and os.path.getsize(mp4) > 1000 and "장면" in o, o)
    sheet = os.path.join(DRA, ".장면", "플롭-%d-영상-누르면 내려감.jpg" % jid)
    check("확인용 장면 띠", os.path.exists(sheet))
    c, o = sh_(P, "영상", "잘라 낸 것", "file", mp4, "--from", "1", "--mask", "0.1,0.1,0.3,0.1")
    check("파일 영상 자르기·가리기", c == 0 and "2초" in o, o)
    capture.install(types.SimpleNamespace(worker_mod=fake_worker))   # 다시(위에서 show_for 를 되돌림)

    print("[임시 서버로 결과 창]")
    def free_port():
        s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close(); return p
    port = free_port()
    env = dict(os.environ, PLOP_SERVER_PORT=str(port), PYTHONDONTWRITEBYTECODE="1")
    srvj = st.add_job(None, "원문", "서버 시험", "plop", "", status="done")
    shutil.copy(mp4, P.replace("플롭-%d" % jid, "플롭-%d" % srvj) + "-영상-서버 장면.mp4")
    rep = {"head": "고쳤어요"}
    capture.add_clips(rep, capture.clips(st, srvj, T + "/Work", DR))
    st.update_job(srvj, quiet=True, report=json.dumps(rep, ensure_ascii=False))
    st.add_done("서버 시험", "plop", summary="고쳤어요", job_id=srvj)
    log = open(T + "/server.log", "w")
    srv = subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], cwd=HERE, env=env, stdout=log, stderr=log)
    B = "http://127.0.0.1:%d" % port

    def call(path, raw=False):
        req = urllib.request.Request(B + path, headers={"X-Plop-Local": "1"})
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                b = r.read()
                return r.status, (b if raw else json.loads(b.decode() or "{}")), r.headers.get("Content-Type")
        except urllib.error.HTTPError as e:
            return e.code, e.read(), None
    try:
        for _ in range(120):
            try:
                if call("/state")[0] == 200:
                    break
            except Exception:
                time.sleep(0.25)
        c, j, _ = call("/state")
        d = next((x for x in j.get("done") or [] if x.get("id") == srvj), {})
        show = d.get("show") or []
        check("결과 창 보여 줄 것 맨 앞에 영상(clip)", c == 200 and show and show[0]["kind"] == "video" and show[0].get("clip") and show[0].get("caption") == "서버 장면", (c, show))
        c, b, ct = call(show[0]["url"], raw=True)
        check("영상 파일이 열림", c == 200 and ct and ct.startswith("video/") and len(b) > 1000, (c, ct))
        c, b, ct = call(show[0]["thumb"], raw=True)
        check("미리 보기 그림", c == 200 and ct and ct.startswith("image/"), (c, ct))
        err = open(T + "/server.log").read()
        check("서버에 capture 붙이기 실패 없음", "화면 찍기 영상 조각을 붙이지 못함" not in err, err[-600:])
    finally:
        srv.terminate()
        try:
            srv.wait(10)
        except Exception:
            srv.kill()

print("모두 %d개 통과" % check.n)
shutil.rmtree(T, ignore_errors=True)
