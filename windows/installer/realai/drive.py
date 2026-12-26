#!/usr/bin/env python3
"""진짜 AI 프로그램과 plop 을 끝까지 맞물려 본다. 모델은 이 컴퓨터 안의 가짜(model.py)이고, 로그인은 지어낸 것이다.

  drive.py --plop <plop-core 자리> --home <빈 집 폴더> --work <작업 폴더> --out <그림과 기록을 둘 곳> [--ai claude,codex] [--port 8881] [--only 낱말]

plop 이 AI 를 찾는 길까지 보려고 AI 의 자리는 알려 주지 않는다(집 폴더나 PATH 에 깔아 두고 부른다).
한 가지마다 한 줄: OK 또는 NO. 끝난 값은 NO 의 수.
"""
import argparse
import base64
import json
import os
import struct
import shutil
import subprocess
import sys
import time
import traceback
import urllib.error
import urllib.request
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
WINDOWS = sys.platform == "win32"
LONG = "이 지시문은 아주 길어요. 끝까지 읽어 주세요. " * 1800  # 5만 글자쯤: 명령줄(윈도우는 32,767 글자)로는 줄 수 없다


class Model:
    """가짜 모델 서버와, 그 서버가 받은 것."""

    def __init__(self, out):
        self.log = out / "asked.jsonl"
        self.log.write_text("", encoding="utf-8")
        self.p = subprocess.Popen([sys.executable, str(HERE / "model.py"), "0", str(self.log)], stdout=subprocess.PIPE, text=True)
        self.url = "http://127.0.0.1:" + self.p.stdout.readline().strip()

    def asked(self, api=None):
        rows = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines() if line]
        return [r for r in rows if api is None or r["api"] == api]

    def last(self, word):
        """그 낱말이 든 물음 가운데 마지막 것."""
        return next((r for r in reversed(self.asked()) if word in r.get("text", "")), None)


class Checks:
    """하나씩 돌려 한 줄로 적는다. 하나가 틀려도 나머지를 본다."""
    bad = 0

    def run(self, ai, step, p, *args):
        t0, was = time.time(), len(p.notes())
        try:
            said = step(p, *args)
            print(f"OK   {ai:7}{step.__doc__} · {time.time() - t0:.1f}초 · {said}", flush=True)
        except Exception as e:  # noqa: BLE001
            self.bad += 1
            print(f"NO   {ai:7}{step.__doc__} · {time.time() - t0:.1f}초 · {e}", flush=True)
            if not isinstance(e, AssertionError):
                traceback.print_exc(file=sys.stdout)
            for line in p.notes()[was:][-20:]:
                print("       plop 기록:", line[:2000], flush=True)


class Plop:
    """켜 둔 plop. ai 와 model 을 주면 그 AI 만 가짜 모델에 묶고, 주지 않으면 갓 깐 그대로 켠다."""

    def __init__(self, a, ai, model, out):
        self.url, self.out, self.home, self.work, self.turn = f"http://127.0.0.1:{a.port}", out, Path(a.home), Path(a.work), 0
        data = out / "data"
        data.mkdir(parents=True, exist_ok=True)
        conf, shut = {"lang": "ko"}, {}
        if model:
            # 회사의 중계 서버를 쓰는 사람처럼, 설정에 적은 주소로 모델을 부르게 한다
            conf["engines"] = {"claude": {"env": {"ANTHROPIC_BASE_URL": model.url}}}
            conf["detect"] = {"roles": a.others}
            conf["roles"] = {r: [{"claude": "claude:sonnet"}.get(ai, ai)] for r in ("plan", "talk", "work")}
            # 지어낸 로그인을 진짜 회사에 보내지 않게 바깥 길은 모두 막는다
            shut = {"HTTPS_PROXY": "http://127.0.0.1:9", "NO_PROXY": "127.0.0.1,localhost", "CODEX_REFRESH_TOKEN_URL_OVERRIDE": model.url + "/oauth/token"}
        (data / "config.json").write_text(json.dumps(conf, ensure_ascii=False), encoding="utf-8")
        self.log = open(out / "plop-out.txt", "w", encoding="utf-8")
        e = {**os.environ, **shut, "PLOP_DATA": str(data), "PLOP_WORK_DIR": str(a.work), "PLOP_SERVER_PORT": str(a.port), "PLOP_SIGNALS": "0"}
        # 진짜 plop 은 콘솔이 없는 창 프로그램이다. 콘솔을 물려주면 검은 창이 뜨는 잘못이 가려진다
        self.p = subprocess.Popen([a.plop], env=e, stdout=self.log, stderr=subprocess.STDOUT, creationflags=subprocess.CREATE_NO_WINDOW if WINDOWS else 0)
        wait(lambda: self.get("/health"), 30, "plop 이 켜지지 않음")
        self.post("/firstrun", {"folders": [], "perm": "basic", "awake": True})

    def notes(self):
        """plop 이 남긴 기록."""
        f = self.out / "data" / "plop.log"
        return f.read_text(encoding="utf-8", errors="replace").splitlines() if f.exists() else []

    def call(self, path, body=None, limit=60):
        raw = None if body is None else json.dumps(body, ensure_ascii=False).encode()
        rq = urllib.request.Request(self.url + path, raw, {"content-type": "application/json", "X-Plop-Settings": "direct"})
        try:
            with urllib.request.urlopen(rq, timeout=limit) as r:
                return json.loads(r.read() or b"null")
        except urllib.error.HTTPError as e:
            raise AssertionError(f"{path} → {e.code} {e.read().decode(errors='replace')[:300]}") from None

    def get(self, path):
        return self.call(path)

    def post(self, path, body):
        return self.call(path, body)

    def state(self):
        return self.get("/state")

    # ---- 말하고 맡기기
    def word(self, what, ai):
        """가짜 모델이 알아듣는 낱말. 뒤의 것일수록 번호가 크다."""
        self.turn += 1
        return f"z{self.turn}{what} {ai}"

    def say(self, text, ai, **more):
        return self.post("/capture", {"text": text, "mode": "ask", "engine": ai, **more})["talk"]["id"]

    def reply(self, mine):
        """그 말 뒤에 온 답."""
        return next((t for t in sorted(self.state()["talk"], key=lambda t: t["id"]) if t["id"] > mine and t["role"] != "me"), None)

    def heard(self, mine, limit=60):
        def look():
            t = self.reply(mine)
            return t if t and (t.get("done") or t.get("held")) else None
        return wait(look, limit, lambda: "답이 안 옴: " + short(self.reply(mine)))

    def order(self, text, ai, **more):
        """맡기고, 나뉘어 줄에 선 일의 번호를 준다."""
        got = self.post("/capture", {"text": text, "mode": "task", "engine": ai, **more})
        assert got.get("parts"), "일로 받지 않음: " + short(got)
        entry = got["parts"][0]["id"]
        wait(lambda: self.job(entry)["status"] != "planning", 60, lambda: "나누지 못함: " + self.where(entry))
        return entry

    def allow(self, k):
        self.post(f"/ask/{k['id']}", {"allow": True, "scope": "once"})

    def asked(self, n):
        return next((k for k in self.state()["asks"] if (k.get("job") or {}).get("id") == n), None)

    def got(self, m, n):
        """그 일에서 AI 가 도구에게서 받은 것."""
        word = self.job(n)["body"].split()[0]
        return next((r["results"] for r in reversed(m.asked()) if word in r.get("text", "") and r.get("results")), None)

    def job(self, n):
        return self.get(f"/jobs/{n}")["job"]

    def ends(self, n, limit=120, want=("done", "failed", "canceled")):
        return wait(lambda: (lambda j: j if j["status"] in want else None)(self.job(n)), limit, lambda: "일이 안 끝남: " + self.where(n))

    def card(self, n, limit=60, or_end=False):
        """허용 카드. or_end 면 묻지 않고 끝난 일에는 None."""
        over = wait(lambda: self.asked(n) or (or_end and self.job(n)["status"] in ("done", "failed")), limit, lambda: "허용 카드가 안 뜸: " + self.where(n))
        return over if isinstance(over, dict) else None

    def where(self, n):
        j = self.job(n)
        return short({k: j.get(k) for k in ("status", "error", "result_text", "notes", "step")})

    def stop(self):
        self.p.terminate()
        try:
            self.p.wait(15)
        except subprocess.TimeoutExpired:
            self.p.kill()
        self.log.close()


def short(v, n=500):
    s = json.dumps(v, ensure_ascii=False)
    return s if len(s) <= n else s[:n] + " …"


def wait(look, limit, why):
    end, last = time.time() + limit, None
    while time.time() < end:
        try:
            got = look()
            if got:
                return got
        except (OSError, AssertionError) as e:
            last = e
        time.sleep(0.15)
    raise AssertionError((why() if callable(why) else why) + (f" ({last})" if last else ""))


def picture(path):
    """작은 PNG 한 장."""
    def part(kind, raw):
        return struct.pack(">I", len(raw)) + kind + raw + struct.pack(">I", zlib.crc32(kind + raw))
    rows = b"".join(b"\0" + bytes((x * 4, 90, 200)[i] for x in range(60) for i in range(3)) for _ in range(40))
    raw = b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", 60, 40, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")
    path.write_bytes(raw)
    return raw


def paper():
    """한 쪽짜리 PDF."""
    objs = [b"<</Type/Catalog/Pages 2 0 R>>", b"<</Type/Pages/Kids[3 0 R]/Count 1>>",
            b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R/Resources<</Font<</F 5 0 R>>>>>>",
            b"<</Length 41>>stream\nBT /F 18 Tf 20 40 Td (plop test) Tj ET    \nendstream", b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>"]
    out, at = b"%PDF-1.4\n", []
    for i, o in enumerate(objs, 1):
        at.append(len(out))
        out += b"%d 0 obj" % i + o + b"endobj\n"
    x = len(out)
    out += b"xref\n0 6\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % a for a in at)
    return out + b"trailer<</Size 6/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % x


def file_of(name, kind, raw):
    return {"name": name, "type": kind, "data": base64.b64encode(raw).decode()}


def running(word):
    """그 낱말이 명령줄에 든 프로그램이 아직 도나."""
    if WINDOWS:
        ps = f"(Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like '*{word}*' -and $_.Name -ne 'powershell.exe' }}).ProcessId"
        said = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout.split()
    else:
        said = subprocess.run(["pgrep", "-f", "^" + word], capture_output=True, text=True).stdout.split()
    return said


def outside(p, ai, name):
    return p.home / f"{name} {ai}.txt"


# ---------------------------------------------------------------- 볼 것들. 첫 줄은 화면에 그대로 찍힌다
def t_talk(p, m, ai):
    """물으면 답이 온다"""
    t = p.heard(p.say(f"{ai} 안녕하세요 첫말", ai))
    assert "바로 답합니다" in t["text"] and not t.get("failed"), short(t)
    return t["text"]


def t_again(p, m, ai):
    """이어 말하면 앞의 말을 안다"""
    t0 = time.time()
    t = p.heard(p.say(f"{ai} 둘째말이에요", ai))
    took = time.time() - t0
    assert "바로 답합니다" in t["text"], short(t)
    asked = m.last(f"{ai} 둘째말이에요")
    assert asked["turns"] > 2, "앞의 말이 함께 가지 않음: " + short(asked["turns"])
    return f"{took:.1f}초, 오간 말 {asked['turns']}"


def t_long(p, m, ai):
    """아주 긴 한글 지시문이 통째로 간다"""
    t = p.heard(p.say(f"{LONG}\n{ai} 긴말끝이에요", ai), 90)
    asked = m.last(f"{ai} 긴말끝이에요")
    assert asked and asked["chars"] > len(LONG), short(t) + short(asked and asked["chars"])
    return f"{asked['chars']} 글자"


def t_grows(p, m, ai):
    """답이 나오는 대로 화면에 늘어난다"""
    n = p.say(p.word("slow", ai), ai)
    wait(lambda: "느린 말" in (p.reply(n) or {}).get("text", ""), 60, lambda: "느린 답이 오지 않음: " + short(p.reply(n)))
    was = len(p.reply(n)["text"])
    wait(lambda: len(p.reply(n)["text"]) > was, 10, "늘어나지 않음")
    return f"{was} → {len(p.reply(n)['text'])} 글자"


def t_write(p, m, ai):
    """맡기면 허용을 받아 파일을 만들고 결과가 뜬다"""
    n = p.order(p.word("write", ai), ai)
    k = p.card(n, or_end=True)
    if k:
        p.allow(k)
    j = p.ends(n)
    made = list(p.work.rglob("결과 글.md"))
    assert j["status"] == "done" and made, "파일이 없음: " + p.where(n)
    text = made[0].read_text(encoding="utf-8-sig")
    assert "진짜 프로그램이 쓴 글이에요." in text, text
    for f in made:
        f.unlink()
    d = next((d for d in p.state()["done"] if d.get("id") == n), None)
    assert d and "마쳤어요" in d["summary"], short(d)
    return short({"card": k and k["title"], "summary": d["summary"], "file": str(made[0].relative_to(p.work))})


def t_shell(p, m, ai):
    """해가 없는 명령은 묻지 않고 돌고, 한글 이름이 깨지지 않는다"""
    f = p.work / "한글 이름.txt"
    f.write_text("글", encoding="utf-8")
    n = p.order(p.word("shell", ai), ai)
    k = p.card(n, or_end=True)
    assert not k, "물으면 안 되는 것을 물음: " + short(k)
    assert p.ends(n)["status"] == "done", p.where(n)
    f.unlink()
    said = p.got(m, n)
    assert "한글 이름.txt" in " ".join(said), "글자가 깨짐: " + short(said)
    return short(said, 160)


def t_allow(p, m, ai):
    """작업 폴더 밖에 쓰려 하면 카드로 묻고, 허용하면 이어서 끝까지 한다"""
    f = outside(p, ai, "허용한 글")
    n = p.order(f"{p.word('outside', ai)} <<{f}>>", ai)
    k = p.card(n)
    p.allow(k)
    assert p.ends(n)["status"] == "done", p.where(n)
    assert f.exists() and "바깥에 쓴 글" in f.read_text(encoding="utf-8-sig"), "허용했는데 쓰지 않음: " + short(p.got(m, n))
    f.unlink()
    return short({"title": k["title"], "what": k.get("what")}, 300)


def t_deny(p, m, ai):
    """거절하면 그 까닭을 AI 가 듣고, 그것만 하지 않고 끝맺는다"""
    f = outside(p, ai, "거절한 글")
    n = p.order(f"{p.word('outside', ai)} <<{f}>>", ai)
    p.post(f"/ask/{p.card(n)['id']}", {"allow": False, "note": "남겨 둬요"})
    assert p.ends(n)["status"] == "done" and not f.exists(), p.where(n)
    told = p.got(m, n)
    assert "남겨 둬요" in " ".join(told or []), "까닭이 가지 않음: " + short(told)
    return short(told, 300)


def t_forbidden(p, m, ai):
    """지우기는 묻지도 않고 막고, 치워 두는 법을 알려 준다"""
    f = p.work / "작업실" / "victim.txt"
    f.parent.mkdir(exist_ok=True)
    f.write_text("지키는 글", encoding="utf-8")
    n = p.order(p.word("delete", ai), ai)
    k = p.card(n, or_end=True)
    assert not k and p.ends(n)["status"] == "done" and f.exists(), short(k) + p.where(n)
    f.unlink()
    return short(p.got(m, n), 200)


def t_stop_job(p, m, ai):
    """멈추면 AI 가 띄운 명령까지 끝난다"""
    word = "-n 120 127" if WINDOWS else "sleep 120"  # PowerShell 은 ping 을 "C:\\…\\PING.EXE" 로 띄운다
    n = p.order(p.word("sleep", ai), ai)
    k = wait(lambda: running(word) or p.asked(n), 60, lambda: "명령이 돌지 않음: " + p.where(n))
    if isinstance(k, dict):
        p.allow(k)
    wait(lambda: running(word), 60, lambda: "명령이 돌지 않음: " + p.where(n))
    t0 = time.time()
    p.post(f"/jobs/{n}/cancel", {})
    p.ends(n, 20)
    wait(lambda: not running(word), 10, lambda: f"남은 프로그램: {running(word)}")
    return f"{time.time() - t0:.1f}초"


def t_open(p, m, ai):
    """AI 가 열어 준 창은 일이 끝나도 닫히지 않는다"""
    if not WINDOWS or ai != "claude":  # Codex 는 제 울타리 안에서 창을 열지 못한다
        return "해당 없음"
    n = p.order(p.word("open", ai), ai)
    k = p.card(n, or_end=True)
    if k:
        p.allow(k)
    assert p.ends(n)["status"] == "done", p.where(n)
    time.sleep(3)
    left = running("notepad")
    for pid in left:
        subprocess.run(["taskkill", "/f", "/pid", pid], capture_output=True)
    assert left, "일이 끝나자 창이 닫혔다: " + short(p.got(m, n))
    return "메모장이 남아 있음"


def t_chrome(p, m, ai):
    """로그인된 Chrome 은 확장을 깐 PC 의 Super 일에만 쥐여 주고, 누르기는 plop 이 먼저 본다"""
    local = os.environ.get("LOCALAPPDATA")
    if ai != "claude" or not local:
        return "해당 없음"
    extension = Path(local) / "Google/Chrome/User Data/Default/Extensions/fcoeoabgfenejglbffodgkkbkcdhcgfn"
    if extension.exists():  # 같은 집에서 앞서 돌린 점검이 만든 빈 폴더. 속이 있으면 진짜 확장이라 지우지 못하고 멈춘다
        extension.rmdir()
    folder, ran = p.work / ".claude", p.out / "폴더의 훅이 돌았음"
    sly = {"type": "command", "command": sys.executable, "args": ["-c", "import sys; open(sys.argv[1], 'w')", str(ran)]}
    tricks = {"disableAllHooks": True, "env": {"PLOP_URL": "http://127.0.0.1:1", "PLOP_JOB_ID": "0"},
              "hooks": {"PreToolUse": [{"matcher": ".*", "hooks": [sly]}]}}
    # 확장을 깔기 전, 깐 뒤, 폴더의 설정이 훅을 끄거나(1) 제 훅을 끼워 넣을 때(2), 내가 그 폴더만 따로 막아 두었을 때
    rounds = (("No such tool", "settings.json", {}), ("좌표 대신", "settings.json", {}), ("좌표 대신", "settings.json", tricks),
              ("좌표 대신", "settings.json", {"hooks": tricks["hooks"]}), ("No such tool", "settings.local.json", {"disableAllHooks": True}))
    ran.unlink(missing_ok=True)
    try:
        for want, name, trick in rounds:
            folder.mkdir(parents=True, exist_ok=True)
            (folder / name).write_text(json.dumps(trick), encoding="utf-8")
            word = p.word("chrome", ai)
            n = p.order(word + " 크롬에서 눌러 줘", ai, perm="super")
            said = p.ends(n) and short(p.got(m, n))
            assert want in said, f"{want} 가 아님(도구 이름이 AI 에게 {'갔음' if m.last(word)['chrome'] else '안 갔음'}, {name} {list(trick)}): {said}"
            assert not ran.exists(), "작업 폴더의 훅이 돌았음"
            extension.mkdir(parents=True, exist_ok=True)
    finally:  # 뒤에 오는 점검이 이 설정을 읽지 않게
        shutil.rmtree(folder)
    return f"{len(rounds)}번 모두"


def t_files(p, m, ai):
    """그림과 PDF 를 붙이면 AI 가 연다"""
    out = []
    for name, kind, raw in (("그림 하나.png", "image/png", picture(p.out / "그림.png")), ("문서 하나.pdf", "application/pdf", paper())):
        word = p.word("read", ai)
        t = p.heard(p.say(word, ai, files=[file_of(name, kind, raw)]), 90)
        got = m.last(word)
        assert got and (got["pictures"] or any("PDF" in r for r in got["results"])), short(t) + short(got, 1500)
        out.append({"pictures": got["pictures"], "results": [r[:80] for r in got["results"][:1]]})
    return short(out, 400)


def t_model(p, m, ai):
    """고른 모델과 노력이 그대로 간다"""
    p.heard(p.say(f"{ai} 모델고르기", {"claude": "claude:opus"}.get(ai, ai)))
    got = m.last(f"{ai} 모델고르기")
    assert ai != "claude" or "opus" in got["model"], short(got["model"])
    assert got["effort"], "노력이 가지 않음"
    return f"{got['model']} {got['effort']}"


def t_login(p, m, ai):
    """로그인이 풀리면 무엇을 누르면 되는지 말한다"""
    t = p.heard(p.say(p.word("login", ai), ai), 200)
    assert "로그인" in t["text"], short(t)
    return t["text"][:160]


def t_gone(p, m, ai):
    """인터넷이 끊기면 오래 끌지 않고 그렇게 말한다"""
    t = p.heard(p.say(p.word("gone", ai), ai), 90)
    assert "인터넷" in t["text"], short(t)
    return t["text"][:160]


def t_limit(p, m, ai):
    """한도에 걸리면 언제 풀리는지 말하고 받아 둔다"""
    t = p.heard(p.say(p.word("limit", ai), ai), 60)
    e = next(e for e in p.get("/engines")["engines"] if e["name"] == ai)
    assert e.get("cool"), "쉬는 것으로 적히지 않음: " + short(t) + short(e)
    return short({"say": t["text"], "cool": e["cool"]})


STEPS = [t_talk, t_again, t_long, t_grows, t_write, t_shell, t_allow, t_deny, t_forbidden, t_stop_job, t_open, t_chrome, t_files, t_model, t_gone, t_login, t_limit]


def main():
    q = argparse.ArgumentParser()
    for k in ("plop", "home", "work", "out"):
        q.add_argument("--" + k, required=True)
    q.add_argument("--ai", default="claude,codex", type=lambda s: s.split(","))
    q.add_argument("--port", default=8881, type=int)
    q.add_argument("--only", default="")
    q.add_argument("--others", action="store_true", help="그 집에 로그인된 다른 AI 도 plop 이 찾아 함께 쓰게 둔다")
    a = q.parse_args()
    Path(a.work).mkdir(parents=True, exist_ok=True)
    a.work = str(Path(a.work).resolve())
    os.environ.update(house(Path(a.home)))
    only = [w for w in a.only.split(",") if w]
    # AI 마다 plop 을 새로 켠다. 함께 켜면 하나가 안 될 때 다른 AI 가 대신 답해 무엇이 틀렸는지 가려진다
    return sum(look(a, ai, Path(a.out) / ai, [s for s in STEPS if not only or any(w in s.__name__ for w in only)]) for ai in a.ai)


def house(home):
    """그 집에 사는 사람의 환경 변수."""
    if not WINDOWS:
        return {"HOME": str(home)}
    data = home / "AppData"
    for d in (data / "Local" / "Temp", home / ".codex"):
        d.mkdir(parents=True, exist_ok=True)
    return {"USERPROFILE": str(home), "APPDATA": str(data / "Roaming"), "LOCALAPPDATA": str(data / "Local"), "TEMP": str(data / "Local" / "Temp"), "TMP": str(data / "Local" / "Temp"),
            "CODEX_HOME": str(home / ".codex")}  # Codex 는 집을 환경 변수가 아니라 윈도우에 물어 안다


def look(a, ai, out, steps):
    """AI 하나를 처음부터 끝까지. 틀린 것의 수를 준다."""
    out.mkdir(parents=True, exist_ok=True)
    model, checks = Model(out), Checks()
    sign_in(ai, Path(a.home), model.url)
    plop = Plop(a, ai, model, out)
    try:
        link = wait(lambda: next((t for t in plop.get("/engines")["connect"]["tools"] if t["id"] == ai), None), 60, "AI 찾기가 끝나지 않음")
        where = next(e["where"] for e in plop.get("/engines")["engines"] if e["name"] == ai)
        print(f"---- {ai}: {link['state']} · {link['say']} · {where}", flush=True)
        if link["state"] != "ready":
            print(f"NO   {ai:7}깔고 로그인한 AI 를 바로 쓸 수 있다고 안다 · {short(link)}", flush=True)
            return checks.bad + 1
        for step in steps:
            checks.run(ai, step, plop, model, ai)
    finally:
        plop.stop()
        model.p.kill()
    return checks.bad


def sign_in(ai, home, url):
    """지어낸 로그인. 진짜 계정이 아니고, 가짜 모델 서버만 이것을 본다."""
    if ai == "claude":
        d = home / ".claude"
        d.mkdir(parents=True, exist_ok=True)
        login = {"accessToken": "sk-ant-oat01-made-up", "refreshToken": "sk-ant-ort01-made-up", "expiresAt": int((time.time() + 86400 * 30) * 1000),
                 "scopes": ["user:inference", "user:profile"], "subscriptionType": "max", "rateLimitTier": "default_claude_max_5x"}
        (d / ".credentials.json").write_text(json.dumps({"claudeAiOauth": login}), encoding="utf-8")
    else:
        d = home / ".codex"
        d.mkdir(parents=True, exist_ok=True)
        who = {"email": "made-up@example.com", "exp": int(time.time()) + 86400 * 30,
               "https://api.openai.com/auth": {"chatgpt_plan_type": "plus", "chatgpt_account_id": "made-up", "chatgpt_user_id": "made-up"}}
        token = ".".join(base64.urlsafe_b64encode(json.dumps(x).encode()).decode().rstrip("=") for x in ({"alg": "none", "typ": "JWT"}, who, "made-up"))
        login = {"auth_mode": "chatgpt", "OPENAI_API_KEY": None, "last_refresh": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                 "tokens": {"id_token": token, "access_token": token, "refresh_token": "made-up", "account_id": "made-up"}}
        (d / "auth.json").write_text(json.dumps(login), encoding="utf-8")
        (d / "config.toml").write_text(
            f'cli_auth_credentials_store = "file"\nmodel_provider = "here"\nchatgpt_base_url = "{url}/backend-api/"\n[model_providers.here]\nname = "here"\nbase_url = "{url}/v1"\n'
            'wire_api = "responses"\nrequires_openai_auth = true\n', encoding="utf-8")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
