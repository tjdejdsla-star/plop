#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-475 소리·영상·그림 출력 자동 시험.
서버 파일 전달(Range·HEAD·.caf 변환·보안 차단), 대화·줄·결과 창 API, 실제 headless Chrome 표시·재생까지 검증한다.
실행: HUB_RAM_GATE=0 python3 tests/media_output_475_test.py"""
import json, math, os, shutil, struct, subprocess, sys, tempfile, time, urllib.error, urllib.request, wave

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)

tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub475-"))
WORK = os.path.join(tmp, "Work")
DATA = os.path.join(tmp, "data")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
ok_n = 0


def check(name, cond, detail=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or detail is None else "  ← %r" % (detail,)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def make_wav(path, sec=0.4, freq=440.0, rate=22050):
    n = int(sec * rate)
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        frames = bytearray()
        for i in range(n):
            v = int(12000 * math.sin(2.0 * math.pi * freq * i / rate))
            frames.extend(struct.pack("<h", v))
        w.writeframes(bytes(frames))


def make_png(path, w=120, h=80):
    import zlib
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        for x in range(w):
            r = int(40 + 180 * x / max(1, w - 1))
            g = int(140 + 80 * y / max(1, h - 1))
            b = 110
            raw.extend((r, g, b, 255))
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw))) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


os.makedirs(os.path.join(WORK, "_AI작업실", "drafts"), exist_ok=True)
os.makedirs(os.path.join(WORK, "MoneyBook", "Sounds"), exist_ok=True)
os.makedirs(DATA, exist_ok=True)

img_p = os.path.join(WORK, "_AI작업실", "drafts", "sample-card.png")
wav_p = os.path.join(WORK, "_AI작업실", "drafts", "demo_riffle.wav")
caf_p = os.path.join(WORK, "MoneyBook", "Sounds", "tap_1.caf")
mov_p = os.path.join(WORK, "_AI작업실", "drafts", "demo_clip.mov")
empty_png = os.path.join(WORK, "_AI작업실", "drafts", "empty.png")
secret_p = os.path.join(WORK, "_AI작업실", "drafts", ".env")
key_p = os.path.join(WORK, "MoneyBook", "Sounds", "secret.key")

make_png(img_p)
make_wav(wav_p, sec=0.5, freq=523.25)
if os.path.isfile("/usr/bin/afconvert"):
    subprocess.run(["/usr/bin/afconvert", "-f", "caff", "-d", "LEI16", wav_p, caf_p], check=True)
else:
    shutil.copyfile(wav_p, caf_p)
shutil.copyfile(os.path.join(HERE, "sample.mov"), mov_p)
open(empty_png, "wb").close()
open(secret_p, "w").write("SECRET=1\n")
open(key_p, "w").write("PRIVATE\n")

# config
with open(os.path.join(DATA, "config.json"), "w", encoding="utf-8") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "find": {"roots": [WORK]}}, f)

# 단위 검증: mediaout.hide / extract
import mediaout
h1 = mediaout.hide("효과음을 준비했어요.\n[보여주기] _AI작업실/drafts/demo_riffle.wav | 종이 넘김\n[보여")
check("스트리밍 중 [보여주기] 줄과 미완성 머리 가림", h1 == "효과음을 준비했어요.", h1)

# DB 에 테스트용 대화·줄·완료 작업 미리 넣기
os.environ["HUB_DATA"] = DATA
os.environ["HUB_WORK_DIR"] = WORK
import store as S, dispatch as D, flow as F, outgate as O

st = S.Store(os.path.join(DATA, "hub.db"))
D.ensure(st)
F.ensure(st)

# 1) 완료된 일: 그림 + WAV + CAF(작업실 밖 프로젝트 폴더) + MOV 영상 모두 보여 줄 것에 포함
report_text = (
    "효과음과 확인용 그림·영상을 모두 준비했어요.\n\n"
    "요약: 가계북 효과음과 확인 화면을 바로 재생할 수 있게 묶었어요.\n"
    "바뀐 것: 파일 경로만 안내 → 그림·소리·영상을 화면에서 바로 확인\n"
    "근거: 소리 두 개, 그림 한 장, 영상 한 개를 연결해 확인했어요.\n"
    "파일: _AI작업실/drafts/플롭-99-기록.md\n"
    "보여 줄 것: _AI작업실/drafts/sample-card.png | 카드 색감 시안\n"
    "보여 줄 것: _AI작업실/drafts/demo_riffle.wav | 도톰한 종이 카드 넘김\n"
    "보여 줄 것: MoneyBook/Sounds/tap_1.caf | 앱 기본 탭 효과음\n"
    "보여 줄 것: _AI작업실/drafts/demo_clip.mov | 카드 넘김 시험 영상\n"
    "보여 줄 것: _AI작업실/drafts/empty.png | 빈 그림(걸러져야 함)\n"
    "보여 줄 것: _AI작업실/drafts/.env | 비밀 파일(걸러져야 함)\n"
    "다음: 없음"
)
open(os.path.join(WORK, "_AI작업실", "drafts", "플롭-99-기록.md"), "w", encoding="utf-8").write("# 작업 기록\n완료.\n")
eid = st.add_entry("가계북 소리·영상·그림 출력 확인", "hub")
jid = st.add_job(eid, "가계북 미디어 출력 확인", "가계북 미디어 출력 확인", "작업실", [{"t": "하기", "s": "d"}], status="running")
rep = O.gate(report_text, title="가계북 미디어 출력 확인", rewrite=None, lv="easy")
st.x("UPDATE jobs SET report=? WHERE id=?", (json.dumps(rep, ensure_ascii=False), jid))
st.finish_job(jid, rep["head"], "_AI작업실/drafts/플롭-99-기록.md", report_text)

# 2) 주 결과 파일 자체가 소리(.wav)인 일
eid2 = st.add_entry("단독 효과음 파일 만들기", "hub")
jid2 = st.add_job(eid2, "단독 효과음 생성", "단독 효과음 생성", "작업실", [{"t": "하기", "s": "d"}], status="running")
st.finish_job(jid2, "종이 넘김 효과음을 만들었어요.", "_AI작업실/drafts/demo_riffle.wav", "요약: 종이 넘김 효과음을 만들었어요.")

# 3) 대화 말풍선 + 줄에 연결된 미디어 출력
me_id = st.add_talk("me", "가계북 효과음과 카드 그림·영상 바로 보여줘")
media_files = [
    {"path": img_p, "kind": "image", "name": "sample-card.png", "caption": "카드 색감 시안"},
    {"path": wav_p, "kind": "audio", "name": "demo_riffle.wav", "caption": "도톰한 종이 넘김"},
    {"path": caf_p, "kind": "audio", "name": "tap_1.caf", "caption": "기본 탭 소리(CAF)"},
    {"path": mov_p, "kind": "video", "name": "demo_clip.mov", "caption": "넘김 시험 영상"},
    {"path": secret_p, "kind": "image", "name": ".env", "caption": "비밀(차단)"},
    {"path": key_p, "kind": "audio", "name": "secret.key", "caption": "비밀키(차단)"},
]
hub_id = st.add_talk("hub", "바로 확인해 보실 수 있게 그림·소리·영상을 띄워 드렸어요.", extra={"media_files": media_files})
tid = D.new_thread(st, "가계북 미디어 확인", "MoneyBook")
D.attach(st, "talk", me_id, tid)
D.attach(st, "talk", hub_id, tid)
D.attach(st, "job", jid, tid)
st.db.close()

# 실제 서버 켜기
env = dict(os.environ, HUB_DATA=DATA, HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_RAM_GATE="0", HUB_PROBE="0",
           HUB_SELF_RESTART="0", PYTHONDONTWRITEBYTECODE="1")
srv = subprocess.Popen([sys.executable, os.path.join(HUB, "server.py")], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
ready = srv.stdout.readline().decode("utf-8", "replace")
check("서버 정상 기동: " + ready.strip(), "켜졌어요" in ready, ready)


def req(path, method="GET", headers=None, raw=False):
    r = urllib.request.Request(BASE + path, headers=headers or {}, method=method)
    try:
        with urllib.request.urlopen(r, timeout=20) as resp:
            body = resp.read()
            return resp.status, dict(resp.headers), (body if raw else json.loads(body))
    except urllib.error.HTTPError as e:
        body = e.read()
        return e.code, dict(e.headers), (body if raw else (json.loads(body) if body else {}))


try:
    # 1. state.done[].show 확인
    code, _, state = req("/state")
    check("GET /state 200", code == 200)
    d1 = next(d for d in state["done"] if d["id"] == jid)
    d2 = next(d for d in state["done"] if d["id"] == jid2)
    show1 = d1.get("show") or []
    check("결과 show 에 image·audio·audio(caf)·video 4개만 포함(빈파일·비밀 제외)",
          [s["kind"] for s in show1] == ["image", "audio", "audio", "video"], show1)
    check("CAF 소리 항목에 웹 재생용 play_url 포함", show1[2].get("play_url") == show1[2]["url"] + "?play=1", show1[2])
    check("영상 항목에 thumb 포함", show1[3].get("thumb") == show1[3]["url"] + "/thumb", show1[3])
    check("단독 소리 결과 파일 file.kind == audio, thumb 없음", (d2.get("file") or {}).get("kind") == "audio" and not d2.get("thumb"), d2)
    check("단독 소리 결과 show[0].kind == audio", (d2.get("show") or [{}])[0].get("kind") == "audio", d2.get("show"))

    # 2. show 파일 서빙 + Range(206) + 416 + HEAD + CAF 변환 + 영상 썸네일
    c_img, h_img, b_img = req(show1[0]["url"], raw=True)
    check("show 그림 200 image/png", c_img == 200 and h_img.get("Content-Type") == "image/png" and b_img.startswith(b"\x89PNG"), (c_img, h_img))

    c_wav, h_wav, b_wav = req(show1[1]["url"], raw=True)
    check("show WAV 200 audio/wav + Accept-Ranges", c_wav == 200 and h_wav.get("Content-Type") == "audio/wav" and h_wav.get("Accept-Ranges") == "bytes" and b_wav.startswith(b"RIFF"), (c_wav, h_wav))

    c_rng, h_rng, b_rng = req(show1[1]["url"], headers={"Range": "bytes=0-15"}, raw=True)
    check("show WAV Range 206 Partial Content", c_rng == 206 and len(b_rng) == 16 and h_rng.get("Content-Range", "").startswith("bytes 0-15/"), (c_rng, len(b_rng), h_rng.get("Content-Range")))

    c_416, _, _ = req(show1[1]["url"], headers={"Range": "bytes=99999999-"}, raw=True)
    check("잘못된 Range 416 반환", c_416 == 416, c_416)

    c_head, h_head, b_head = req(show1[1]["url"], method="HEAD", raw=True)
    check("HEAD 요청 200 + 빈 본문 + Content-Length", c_head == 200 and b_head == b"" and int(h_head.get("Content-Length") or 0) == len(b_wav), (c_head, len(b_head), h_head.get("Content-Length")))

    c_caf, h_caf, b_caf = req(show1[2]["play_url"], raw=True)
    check("CAF ?play=1 → 브라우저 재생용 WAV/M4A 변환", c_caf == 200 and h_caf.get("Content-Type") in ("audio/wav", "audio/mp4") and len(b_caf) > 100, (c_caf, h_caf.get("Content-Type"), len(b_caf)))

    c_vid, h_vid, b_vid = req(show1[3]["url"], headers={"Range": "bytes=0-1023"}, raw=True)
    check("show 영상 Range 206 video/quicktime", c_vid == 206 and h_vid.get("Content-Type") == "video/quicktime" and len(b_vid) == 1024, (c_vid, h_vid.get("Content-Type"), len(b_vid)))

    c_vth, h_vth, b_vth = req(show1[3]["thumb"], raw=True)
    check("show 영상 썸네일 200 image/jpeg", c_vth == 200 and h_vth.get("Content-Type") == "image/jpeg" and b_vth[:2] == b"\xff\xd8", (c_vth, h_vth.get("Content-Type"), len(b_vth)))

    # 3. 대화 말풍선(state.talk) + 줄(GET /threads/:id) 미디어 확인
    tk = next(t for t in state["talk"] if t["id"] == hub_id)
    med = tk.get("media") or []
    check("대화 말풍선 media 4개(비밀 파일 2개 차단)", [m["kind"] for m in med] == ["image", "audio", "audio", "video"], med)
    check("대화 말풍선 extra 에 내부 로컬 경로(media_files) 노출 안 됨", "media_files" not in json.dumps(tk, ensure_ascii=False), tk)
    check("대화 CAF 에 play_url 포함", med[2].get("play_url") == med[2]["url"] + "?play=1", med[2])

    c_tm, h_tm, b_tm = req(med[1]["url"], headers={"Range": "bytes=0-31"}, raw=True)
    check("GET /talk/:id/media/1 Range 206", c_tm == 206 and len(b_tm) == 32 and h_tm.get("Content-Type") == "audio/wav", (c_tm, len(b_tm)))
    c_tm_sec, _, _ = req("/talk/%d/media/4" % hub_id, raw=True)
    check("비밀 파일 인덱스 요청 404 차단", c_tm_sec == 404, c_tm_sec)

    c_th, _, th = req("/threads/%d" % tid)
    th_plop = next((i for i in th.get("items") or [] if i.get("kind") == "talk" and i.get("id") == hub_id), None)
    check("GET /threads/:id 말풍선에도 media 포함", th_plop and [m["kind"] for m in th_plop.get("media") or []] == ["image", "audio", "audio", "video"], th_plop)

    # 4. /find 소리 찾기 → /found/<key> 인라인 Range 재생 + 말풍선 media 자동 투영
    req_cap = urllib.request.Request(BASE + "/capture", data=json.dumps({"text": "효과음 찾아줘"}).encode("utf-8"),
                                     headers={"Content-Type": "application/json"}, method="POST")
    with urllib.request.urlopen(req_cap, timeout=20) as r_cap:
        cap_out = json.loads(r_cap.read())
    st2 = req("/state")[2]
    ft = next(t for t in st2["talk"] if t["id"] == cap_out["talk"]["reply_id"])
    fmed = ft.get("media") or []
    check("Mac 소리 찾기 결과가 말풍선 media 로 바로 연결됨", any(m["kind"] == "audio" and m["url"].startswith("/found/") for m in fmed), fmed)
    aud_u = next(m["url"] for m in fmed if m["kind"] == "audio")
    c_fa, h_fa, _ = req(aud_u, headers={"Range": "bytes=0-15"}, raw=True)
    check("/found/<key> 오디오 인라인 Range 206(attachment 아님)", c_fa == 206 and "attachment" not in (h_fa.get("Content-Disposition") or ""), (c_fa, h_fa))

    # 5. 실제 headless Chrome 에서 웹 화면 로드·이미지·소리(WAV+CAF변환)·영상 메타데이터 및 재생 가능 상태 검증
    CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    if os.path.exists(CHROME):
        probe_js = r"""
        (async () => {
          const sleep = ms => new Promise(r => setTimeout(r, ms));
          const errs = [];
          window.addEventListener('error', e => errs.push(String(e.message || e)));
          window.addEventListener('unhandledrejection', e => errs.push(String(e.reason || e)));
          const st = await (await fetch('/state')).json();
          const out = { stateDone: (st.done||[]).length, stateTalk: (st.talk||[]).length, errs: [] };
          // Wait until applyState populates UI
          await sleep(800);
          // 1) Open chat overlay and inspect rendered media
          const chip = document.getElementById('tkChip');
          if (chip && !chip.hidden) chip.click();
          await sleep(1200);
          const tkImgs = [...document.querySelectorAll('#tkLog .md-img img')];
          const tkAuds = [...document.querySelectorAll('#tkLog .md-aud audio')];
          const tkVids = [...document.querySelectorAll('#tkLog .md-vid video')];
          async function waitImg(i) {   // 그림은 불러와질 때까지 잠깐(최대 4초) 기다렸다 본다 (서버가 처음에 느리면 1초 한 번 보기로는 우연히 걸림)
            for (let k = 0; k < 40 && !(i.complete && i.naturalWidth > 0); k++) await sleep(100);
            return { ok: i.complete && i.naturalWidth > 0, w: i.naturalWidth, h: i.naturalHeight, src: i.src };
          }
          async function waitMedia(el) {
            for (let i = 0; i < 40; i++) {
              if (el.error) return { ok: false, err: el.error.code, src: el.src };
              if (el.readyState >= 1) { await sleep(150); return { ok: true, ready: el.readyState, dur: el.duration, vw: el.videoWidth || 0, oh: el.offsetHeight || 0, ow: el.offsetWidth || 0, src: el.src }; }
              await sleep(100);
            }
            return { ok: false, ready: el.readyState, dur: el.duration, src: el.src };
          }
          out.chat = {
            talkOn: document.getElementById('tkBox') ? document.getElementById('tkBox').classList.contains('on') : false,
            chipHidden: chip ? chip.hidden : null,
            tkCount: document.querySelectorAll('#tkLog > *').length,
            imgs: await Promise.all(tkImgs.map(waitImg)),
            auds: await Promise.all(tkAuds.map(waitMedia)),
            vids: await Promise.all(tkVids.map(waitMedia)),
          };
          // Close chat (결과 화면은 오늘 탭이 없어져 줄 화면의 일 카드에서 연다, 아래 4)
          const tkX = document.getElementById('tkX');
          if (tkX) tkX.click();
          await sleep(400);
          // 3) Open thread view and verify thread talk + jobCard media
          const shX = document.querySelector('#shClose, .sh-x');
          if (shX) shX.click();
          await sleep(300);
          if (window.plopSide && typeof window.plopSide.go === 'function') {
            window.plopSide.go({ v: 'th', id: __TID__, p: 'MoneyBook' });
            await sleep(1200);
          }
          const thImgs = [...document.querySelectorAll('#v-th .md-img img')];
          const thAuds = [...document.querySelectorAll('#v-th .md-aud audio')];
          const thVids = [...document.querySelectorAll('#v-th .md-vid video')];
          out.thread = {
            imgs: await Promise.all(thImgs.map(waitImg)),
            auds: await Promise.all(thAuds.map(waitMedia)),
            vids: await Promise.all(thVids.map(waitMedia)),
          };
          // 4) 결과 화면(오늘 탭이 없어져 새 화면의 결과 쪽으로 바로 연다)
          const dj = (st.done || []).find(d => String(d.title || '').includes('가계북 미디어 출력 확인'));
          const target = !!(dj && window.plopWide);
          const before = new Set([...document.querySelectorAll('img, audio, video')]);
          if (target) window.plopWide.push({ t: 'done', id: +dj.id });
          await sleep(1200);
          const shImgs = [...document.querySelectorAll('img')].filter(x => !before.has(x) && x.src.includes('/show/'));
          const shAuds = [...document.querySelectorAll('audio')].filter(x => !before.has(x));
          const shVids = [...document.querySelectorAll('video')].filter(x => !before.has(x));
          out.done = {
            opened: !!target,
            imgs: await Promise.all(shImgs.map(waitImg)),
            auds: await Promise.all(shAuds.map(waitMedia)),
            vids: await Promise.all(shVids.map(waitMedia)),
          };
          // 새 화면의 칸 크기 맞춤에서 나는 브라우저 안내(오류 아님)는 뺀다.
          out.errs = errs.filter(e => !String(e).includes('ResizeObserver loop'));
          return out;
        })()
        """.replace("__TID__", str(tid))
        node_script = """
        const { spawn } = require('node:child_process');
        const fs = require('node:fs'), path = require('node:path'), os = require('node:os');
        const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'p475-'));
        const ch = spawn(%r, ['--headless=new', '--use-mock-keychain', '--remote-debugging-port=0', '--user-data-dir=' + tmp, '--no-first-run', '--no-default-browser-check', '--mute-audio', 'about:blank'], { stdio: 'ignore' });
        const sleep = ms => new Promise(r => setTimeout(r, ms));
        (async () => {
          let t;
          for (let i = 0; i < 60 && !t; i++) {
            await sleep(200);
            try {
              const port = fs.readFileSync(path.join(tmp, 'DevToolsActivePort'), 'utf8').split('\\n')[0];
              const list = await (await fetch('http://127.0.0.1:' + port + '/json/list')).json();
              t = list.find(x => x.type === 'page');
            } catch {}
          }
          const s = new WebSocket(t.webSocketDebuggerUrl), wait = new Map(); let id = 0, loaded;
          await new Promise((ok, no) => { s.onopen = ok; s.onerror = no; });
          const load = new Promise(ok => { loaded = ok; });
          s.onmessage = e => { const m = JSON.parse(e.data); if (m.method === 'Page.loadEventFired') loaded(); if (wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); } };
          const cdp = (method, params = {}) => new Promise(ok => { wait.set(++id, ok); s.send(JSON.stringify({ id, method, params })); });
          await cdp('Page.enable');
          await cdp('Emulation.setDeviceMetricsOverride', { width: 430, height: 932, deviceScaleFactor: 2, mobile: true });
          await cdp('Page.navigate', { url: %r });
          await Promise.race([load, sleep(10000)]);
          await sleep(1000);
          const res = await cdp('Runtime.evaluate', { expression: %r, awaitPromise: true, returnByValue: true });
          console.log(JSON.stringify((res.result && res.result.result && res.result.result.value) || res));
          try { ch.kill('SIGKILL'); } catch {}
          try { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }); } catch {}
          process.exit(0);
        })().catch(e => { console.error(e); try { ch.kill('SIGKILL'); } catch {} process.exit(1); });
        """ % (CHROME, BASE + "/", probe_js)
        nr = subprocess.run(["node", "-e", node_script], capture_output=True, text=True, timeout=60)
        check("브라우저 실화면 검사 실행", nr.returncode == 0 and nr.stdout.strip().startswith("{"), (nr.returncode, nr.stderr[-300:], nr.stdout[-300:]))
        brow = json.loads(nr.stdout.strip().splitlines()[-1])
        check("브라우저 JS 오류 없음", not brow.get("errs"), brow.get("errs"))
        chat = brow.get("chat") or {}
        check("대화창 그림 깨지지 않고 표시", len(chat.get("imgs") or []) >= 1 and all(x["ok"] for x in chat["imgs"]), chat.get("imgs"))
        check("대화창 소리(WAV·CAF변환) 오류 없이 재생 준비 완료", len(chat.get("auds") or []) >= 2 and all(x["ok"] and x["dur"] > 0 for x in chat["auds"]), chat.get("auds"))
        check("대화창 영상 오류 없이 재생 준비 완료", len(chat.get("vids") or []) >= 1 and all(x["ok"] and x["vw"] > 0 for x in chat["vids"]), chat.get("vids"))
        check("대화창 영상 칸이 접히지 않고 보임(미리 보기 그림이 없어도)", all(x.get("oh", 0) >= 200 and x.get("ow", 0) > 0 for x in chat["vids"]), chat.get("vids"))
        dn = brow.get("done") or {}
        check("결과 화면 그림 깨지지 않고 표시", dn.get("opened") and len(dn.get("imgs") or []) == 1 and dn["imgs"][0]["ok"], dn.get("imgs"))
        check("결과 화면 소리(WAV·CAF변환) 오류 없이 재생 준비 완료", len(dn.get("auds") or []) == 2 and all(x["ok"] and x["dur"] > 0 for x in dn["auds"]), dn.get("auds"))
        check("결과 화면 영상 오류 없이 재생 준비 완료", len(dn.get("vids") or []) == 1 and dn["vids"][0]["ok"] and dn["vids"][0]["vw"] > 0, dn.get("vids"))
        check("결과 화면 영상 칸이 접히지 않고 보임", dn["vids"][0].get("oh", 0) >= 200 and dn["vids"][0].get("ow", 0) > 0, dn.get("vids"))
        thb = brow.get("thread") or {}
        check("줄 화면 그림 깨지지 않고 표시", len(thb.get("imgs") or []) >= 1 and all(x["ok"] for x in thb["imgs"]), thb.get("imgs"))
        check("줄 화면 소리 오류 없이 재생 준비 완료", len(thb.get("auds") or []) >= 2 and all(x["ok"] and x["dur"] > 0 for x in thb["auds"]), thb.get("auds"))
        check("줄 화면 영상 오류 없이 재생 준비 완료", len(thb.get("vids") or []) >= 1 and all(x["ok"] and x["vw"] > 0 for x in thb["vids"]), thb.get("vids"))
        check("줄 화면 영상 칸이 접히지 않고 보임", all(x.get("oh", 0) >= 200 and x.get("ow", 0) > 0 for x in thb["vids"]), thb.get("vids"))

    print("\n플롭-475 미디어 출력 시험 모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
    try:
        srv.wait(timeout=5)
    except Exception:
        srv.kill()
    shutil.rmtree(tmp, ignore_errors=True)
