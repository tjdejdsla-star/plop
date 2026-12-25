#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""만든 영상이 폰에서 재생되지 않고, 올릴 것도 없는데 '올리기'가 붙던 것. python3 tests/video_light_1223_test.py
- 38MB 영상을 만든 일: 앱은 다 받은 뒤 틀어서 느린 통신에서는 받다가 끊겼다. 집 밖의 기기에는 가벼운 판을 보낸다.
- 같은 일의 결과 화면에 '올리기'가 있었다. 검토가 시킨 고치기를 사람이 이어 말한 것으로 보았고,
  "새 영상은 기기 안에만 저장해 외부에 올리지 않았어요"를 올릴 것이 남았다는 말로 읽었다."""
import http.server, json, os, shutil, struct, subprocess, sys, tempfile, threading, time, urllib.request, zlib
from _tools import check, wait_for
PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="ploplight-"))
WORK = os.path.join(tmp, "Work")
DRAFTS = os.path.join(WORK, "_AI작업실", "drafts")
os.makedirs(DRAFTS)
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"work_dir": WORK, "sian": {"auto": False}}, f)
os.environ.update(PLOP_WORK_DIR=WORK, PLOP_DATA=tmp + "/data", PLOP_CONFIG=tmp + "/data/config.json", PLOP_RAM_GATE="0",
                  PLOP_SELF_RESTART="0", PLOP_PROBE="0")
import dispatch, flow, mediaout, nextact, roundlog, server, shipgate, store, worker   # noqa: E402
st = server.STORE = store.Store(tmp + "/data/test.db")
dispatch.ensure(st)
flow.ensure(st)
w = server.WORKER = worker.Worker.__new__(worker.Worker)
w.store, w.restart_wanted, w.wake = st, None, threading.Event()
w.hooks = worker.hooks.table(("_run_one",))
P0 = st.add_job(None, "예전 일", "예전 일", "작업실", [], status="done")   # 예전 판이 까닭 없이 붙여 둔 단추
P1 = st.add_job(None, "예전 일", "예전 일", "작업실", [], status="done")
st.set(shipgate.SHIP_QUIET % P0, {"what": "고친 것", "how": "", "at": 1})
st.set(shipgate.SHIP_QUIET % P1, {"what": "사이트 첫 화면", "how": "", "at": 1})
nextact.install(server)
mediaout.install(server)
shipgate.install(server)
roundlog.install(server)
check("시험 자료는 임시 폴더에만", os.path.realpath(server.DATA).startswith(tmp), server.DATA)


def png(path, w=640, h=640):
    def chunk(tag, d):
        return struct.pack(">I", len(d)) + tag + d + struct.pack(">I", zlib.crc32(tag + d) & 0xFFFFFFFF)
    raw = b"".join(b"\0" + os.urandom(w * 3) for _ in range(h))
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 1)) + chunk(b"IEND", b""))


print("1. 가벼운 판 만들기")
clip = mediaout._clip_cmd()
if not clip:
    raise SystemExit("영상 도구가 없어 건너뜀")
for i in range(8):
    png(tmp + "/n%d.png" % i)
with open(tmp + "/list.txt", "w") as f:
    f.writelines("%.3f %s/n%d.png\n" % (i / 20, tmp, i % 8) for i in range(100))
big = os.path.join(DRAFTS, "플롭-1-홍보영상.mp4")
subprocess.run(clip + ["frames", tmp + "/list.txt", big, "--end", "5"], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
size = os.path.getsize(big)
cache = os.path.join(server.DATA, "media_cache")
check("작은 영상은 그대로 둠", size < mediaout.LIGHT_FROM and mediaout.light_video(big, cache, 1) is None, size)
mediaout.LIGHT_FROM = 200 * 1024
got = mediaout.light_video(big, cache, 60)
check("큰 영상은 가벼운 판이 생김", got and os.path.getsize(got) < size * 0.7, (size, got and os.path.getsize(got)))
check("원본은 그대로", os.path.getsize(big) == size)
head = open(got, "rb").read()
check("받는 대로 틀 수 있는 차례(머리가 앞)", 0 < head.find(b"moov") < head.find(b"mdat"))
made = os.path.getmtime(got)
os.utime(got, (1, 1))
check("두 번째는 만들어 둔 것을 씀", mediaout.light_video(big, cache, 0) == got and os.path.getmtime(got) > 1)
junk = os.path.join(DRAFTS, "깨진.mp4")
with open(junk, "wb") as f:
    f.write(os.urandom(300 * 1024))
check("줄이지 못하는 파일은 원본으로", mediaout.light_video(junk, cache, 60) is None)
check("다시 해 보지 않게 적어 둠", any(x.endswith(".asis") for x in os.listdir(cache)) and not any(x.startswith("light-") or ".sb-" in x for x in os.listdir(cache)))

print("2. 누구에게 무엇을 보내나")


class H(server.H):
    def do_GET(self):
        self._send_file_range(big, "video/mp4", attachment_name="a.mp4" if "download=1" in self.path else None)
    do_HEAD = do_GET

    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()


def get(q="", **hd):
    r = urllib.request.Request("http://127.0.0.1:%d/jobs/1/file%s" % (srv.server_port, q), headers={k.replace("_", "-"): v for k, v in hd.items()})
    with urllib.request.urlopen(r, timeout=60) as resp:
        return resp.status, resp.headers, resp.read()


far = {"X_Forwarded_For": "plop-link", "X_Plop_Via": "tailscale"}
small = os.path.getsize(got)
check("이 Mac 에서는 원본", len(get()[2]) == size)
check("같은 Wi-Fi 에서는 원본", len(get(X_Forwarded_For="plop-link", X_Plop_Via="lan")[2]) == size)
check("집 밖에서는 가벼운 판", len(get(**far)[2]) == small)
code, hd, body = get(Range="bytes=0-99", **far)
check("조각으로 받아도 같은 판", code == 206 and hd["Content-Range"] == "bytes 0-99/%d" % small and body == head[:100], hd["Content-Range"])
check("원본을 달라고 하면 원본", len(get("?orig=1", **far)[2]) == size)
check("내려받기는 원본", len(get("?download=1", **far)[2]) == size)
os.remove(got)
real, mediaout._make_light = mediaout._make_light, lambda s, o: (time.sleep(1.5), real(s, o))[1]
mediaout.LIGHT_WAIT = 0.2
check("아직 못 만들었으면 원본부터", get(Range="bytes=0-99", **far)[1]["Content-Range"].endswith("/%d" % size))
wait_for(lambda: os.path.isfile(got))
check("원본으로 받기 시작한 것은 끝까지 원본", get(Range="bytes=100-199", **far)[1]["Content-Range"].endswith("/%d" % size))
mediaout._sent_orig.clear()
check("그 뒤에는 가벼운 판", len(get(**far)[2]) > 0 and get(Range="bytes=0-9", **far)[1]["Content-Range"].endswith("/%d" % os.path.getsize(got)))
mediaout._make_light = real
srv.shutdown()

print("3. 결과를 남기면 미리 만들어 둠")
os.remove(got)


def job(title, need="media", raw="참고 영상 보고 홍보 영상 만들어 줘", kind=None, parent=None):
    jid = st.add_job(None, raw, title, "작업실", [], need=need, kind=kind, parent=parent, status="running")
    st.update_job(jid, quiet=True, engine="gemini")
    return jid


def fin(jid, summary, path, text):
    st.update_job(jid, quiet=True, status="running")   # 이어 도는 동안은 큰 일도 다시 하는 중이다
    st.finish_job(jid, summary, path, text)


SAID = ("홍보 영상을 완성했어요.\n\n요약: 30초 홍보 영상을 완성했어요.\n더 알아둘 것: 새 영상은 기기 안에만 저장해 외부에 올리지 않았어요.\n"
        "파일: _AI작업실/drafts/플롭-1-홍보영상.mp4")
REL = "_AI작업실/drafts/플롭-1-홍보영상.mp4"
p = job("홍보 영상 만들기", kind="project")
m = job("홍보 영상 만들기", kind="mission", parent=p)
fin(m, "완성했어요.", REL, SAID)
check("끝나자마자 가벼운 판이 있음", wait_for(lambda: os.path.isfile(got), 30))

print("4. 올릴 것이 없는 결과에는 '올리기'가 없음")


def ship(jid):
    j = st.job(jid)
    rep = json.loads(j.get("report") or "{}")
    d = {"id": jid, "summary": j.get("summary"), "title": j.get("title")}
    items = nextact.for_done(d, rep, {"result_text": j.get("result_text")})
    return [b for b in items or [] if b.get("id") == "ship"]


check("예전에 까닭 없이 붙은 단추는 거둠", ship(P0) == [] and len(ship(P1)) == 1, (ship(P0), ship(P1)))
fix = worker.Worker.FIX_TEXT % ("Claude", "- 전환이 뚝 끊긴다. 운영에 올릴 만큼 다듬을 것")
st.update_job(m, status="queued", step=1, error=None, followup=fix)
check("검토가 시킨 고치기는 사람이 이어 말한 것이 아님", not shipgate.user_followup({"followup": fix}))
check("합치다 겹친 것 풀기도 아님", not shipgate.user_followup({"followup": worker.FIX_REBASE.format(why="겹침", files="a", here="b", diff="c")}))
check("사람이 한 말은 그대로", shipgate.user_followup({"followup": "글씨를 키워 줘"}))
check("큰 일에 아무 표시도 남지 않음", not st.get(shipgate.SHIP_QUIET % p) and not st.get(shipgate.SHIP_HOLD % p))
fin(m, "완성했어요.", REL, SAID)
fin(p, "완성했어요.", REL, SAID)
check("글만 보면 '안 올림'으로 읽힘(예전에 단추가 붙은 까닭)", roundlog.unshipped_text({}, SAID))
check("영상만 만든 일에는 '올리기'가 없음", ship(p) == [], ship(p))
aid = st.add_ask("명령", "검토", "", "검토", job_id=m, tool_input={"command": "cd %s/verify/box-1 && cat > probe.swift <<'EOF'\nimport Foundation\nEOF" % server.DATA})
shipgate._CHANGED.clear()
check("검토하는 AI 가 제 자리에 쓴 것은 바꾼 것이 아님", ship(p) == [], ship(p))
st.decide(aid, True)
st.update_job(m, status="queued", step=1, error=None, followup="마지막 문구를 바꿔 줘")
check("사람이 이어 말하면 카드 대신 단추로 둘 준비만", st.get(shipgate.SHIP_HOLD % p) and not st.get(shipgate.SHIP_QUIET % p))
fin(m, "바꿨어요.", REL, SAID)
fin(p, "바꿨어요.", REL, SAID)
check("그래도 올릴 것이 없으면 '올리기'가 없음", ship(p) == [], ship(p))

print("5. 정말 올릴 것이 있으면 그대로 나옴")
fin(p, "바꿨어요.", REL, SAID + "\n올리기: 사이트 첫 화면에 새 영상 | 바꾸고 확인해요.")
check("'올리기:' 줄이 있으면 단추가 있음", len(ship(p)) == 1, ship(p))
q = job("사이트 고치기", need="code", raw="첫 화면 글씨 고쳐 줘", )
fin(q, "고쳤어요.", "_AI작업실/drafts/플롭-9-보고.md", "글씨를 고쳤어요. 사이트에는 아직 올리지 않았어요.\n요약: 고쳤어요.")
check("코드를 고치고 안 올린 일에는 단추가 있음", len(ship(q)) == 1, ship(q))
srv.server_close()
print("모두 %d개 통과" % check.n, flush=True)
shutil.rmtree(tmp, ignore_errors=True)
os._exit(0)
