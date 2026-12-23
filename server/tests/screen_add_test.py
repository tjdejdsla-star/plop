"""새 목록 화면 전후 점검. 사본의 ../base는 수정 전 상태로 보존된다.

PLOP_RAM_GATE=0 python3 tests/screen_add_test.py --before --expect memo2
PLOP_RAM_GATE=0 python3 tests/screen_add_test.py --expect memo2
인자 없이 실행하면 현재 등록된 모든 화면을 검사한다.
"""
import argparse
import html
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT.parent / "base"
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
MOCK = """
window.PLOP_API = '';
window.EventSource = class extends EventTarget { close() {} };
window.fetch = async () => new Response(JSON.stringify({
  ok:true, worker:'idle', asks:[], jobs:[], done:[], msgs:[], talk:[], mine:[],
  today:[], agents:[], projects:[], threads:[], items:[], inbox:{count:0,new:1,pending:[]}
}), {headers:{'Content-Type':'application/json'}});
"""


def preview(src, width, tmp):
    """원본 파일과 운영 서버를 건드리지 않고 브라우저에서 목록 끝의 실제 위치를 잰다."""
    hook = "window.__plop={"
    if hook not in src:
        raise ValueError("화면 전환 함수 연결 위치가 없어요")
    probe = "window.screenProbe={order:ORDER,show,dockRoom};\n"
    setup = """<meta http-equiv="Content-Security-Policy" content="connect-src 'none'; object-src 'none'; frame-src 'none'">"""
    if width > 900:
        setup += "<script>" + MOCK + "</script>"
    src = src.replace("<head>", "<head>" + setup, 1).replace(hook, probe + hook, 1)
    script = Path(__file__).with_name("screen_preview.js").read_text(encoding="utf-8")
    page = tmp / "screen.html"
    # Chrome 창의 최소 너비와 도구 막대 높이에 영향받지 않게 안쪽 창을 고정한다.
    content = html.escape(src + "\n<script>" + script + "</script>", quote=True)
    page.write_text('<!doctype html><meta charset="utf-8"><iframe width="%d" height="844" '
                    'srcdoc="%s"></iframe>' % (width, content), encoding="utf-8")
    run = subprocess.run([CHROME, "--headless=new", "--use-mock-keychain", "--no-first-run", "--mute-audio",
                          "--disable-background-networking", "--host-resolver-rules=MAP * ~NOTFOUND",
                          "--user-data-dir=" + str(tmp / "profile"), "--window-size=%d,880" % width,
                          "--virtual-time-budget=3600", "--dump-dom", page.as_uri() + "#demo"],
                         capture_output=True, text=True, timeout=40)
    result = re.search(r'<pre id="screen-check-result">([^<]+)</pre>', run.stdout)
    if run.returncode or not result:
        raise ValueError("브라우저에서 점검 결과를 받지 못했어요")
    measured = json.loads(html.unescape(result.group(1)))
    if measured["width"] != width:
        raise ValueError("시험 화면 너비가 달라요")
    return measured


def screens(root, phase):
    src = (root / "web/index.html").read_text(encoding="utf-8")
    found = {}
    for width in (390, 1280):
        with tempfile.TemporaryDirectory(prefix="plop-screen-") as tmp:
            result = preview(src, width, Path(tmp))
        if result["errors"] or not result["ids"]:
            raise ValueError("%s %d | %s" % (phase, width, ", ".join(result["errors"]) or "화면 없음"))
        found[width] = set(result["ids"])
        print("통과 | %s %d | 등록·선택·홈 복귀와 기본·늘어난 입력창 끝 줄 | %s" %
              (phase, width, ", ".join(result["ids"])))
    return found


def native(before):
    """기존 예외가 새 화면의 오류로 잡히지 않게 작업 사본과 같은 판만 비교한다."""
    box = ROOT.parent
    marker = box / "apple-version"
    folder = Path("AppShared/Native")
    current = box / "apple" / folder
    if not current.is_dir() and not marker.exists():
        print("대상 없음 | 앱 작업 사본 없음")
        return
    version = marker.read_text(encoding="utf-8").strip()
    if not re.fullmatch(r"\d{12}", version):
        raise ValueError("앱 기준판 번호 오류")
    base = box.parents[2] / "drafts/플롭-2.0" / ("Apple-" + version) / folder
    for tree in (base,) if before else (base, current):
        kit = (tree / "Rebuild/PlopKit.swift").read_text(encoding="utf-8")
        water = (tree / "PlopWaterWeb.swift").read_text(encoding="utf-8")
        if "struct KPage" not in kit or "func kBottomDock" not in kit or "func plopSeen" not in water:
            raise ValueError("앱 공통 목록·아래 여백·방울 비침 기능 누락")
    changed = 0
    if not before:
        for file in current.rglob("*.swift"):
            old = base / file.relative_to(current)
            prev = old.read_text(encoding="utf-8") if old.is_file() else ""
            now = file.read_text(encoding="utf-8")
            if prev == now:
                continue
            changed += 1
            check_swift(file.name, prev, now)
    print("통과 | 앱 공통 목록·아래 여백·방울 비침 정의" +
          ("" if before else " | 변경 파일 %d개" % changed))


def check_swift(name, prev, now):
    prev, now = (re.sub(r"//[^\n]*|/\*.*?\*/", "", s, flags=re.S) for s in (prev, now))
    direct = r"\.safeAreaInset\s*\(\s*edge\s*:\s*\.bottom\b"
    if len(re.findall(direct, now)) > len(re.findall(direct, prev)):
        raise ValueError(name + " 아래에 직접 붙인 요소는 kBottomDock으로 바꿔야 해요")
    page = r"\bKPage\s*[(\{]"
    if len(re.findall(page, now)) > len(re.findall(page, prev)) and not re.search(r"\.plopSeen\s*\(", now):
        raise ValueError(name + " 새 목록에 방울 비침 표시가 없어요")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", action="store_true", help="추가 전 기준만 검사")
    parser.add_argument("--expect", action="append", default=[], help="계획한 새 탭 이름(v- 제외)")
    args = parser.parse_args()
    phase = "추가 전" if args.before else "추가 후"
    print("점검 |", phase)
    try:
        if not Path(CHROME).is_file():
            raise ValueError("Chrome이 없어 화면을 검사하지 못했어요")
        baseline = BASE if (BASE / "web/index.html").is_file() else ROOT
        expected = set(args.expect)
        if len(expected) != len(args.expect) or any(not name.strip() for name in expected):
            raise ValueError("계획한 화면 이름이 겹치거나 비었어요")
        if baseline == ROOT and expected and not args.before:
            raise ValueError("추가 전 사본이 없어 새 화면 여부를 판정할 수 없어요")
        old = screens(baseline, "추가 전") if args.before or baseline != ROOT else {}
        taken = expected & set().union(*old.values())
        if taken:
            raise ValueError("이미 쓰는 화면 이름 " + ", ".join(sorted(taken)))
        native(args.before)
        if not args.before:
            new = screens(ROOT, phase)
            for width, keys in old.items():
                missing = keys - new[width]
                if missing:
                    raise ValueError("%d 기존 화면 누락 " % width + ", ".join(sorted(missing)))
            missing = expected - set.union(*new.values())
            if missing:
                raise ValueError("계획한 새 화면 누락 " + ", ".join(sorted(missing)))
            mirror = subprocess.run([sys.executable, "-B", str(ROOT / "tests/mirror_web_test.py")],
                                    text=True, capture_output=True, timeout=60)
            if mirror.returncode or "ok 방울 뒤 비침" not in mirror.stdout:
                raise ValueError("방울 뒤 비침 시험 실패 또는 미실행")
            print("통과 |", mirror.stdout.strip())
    except (OSError, ValueError, subprocess.TimeoutExpired) as exc:
        print("실패 |", phase, "|", exc)
        return 1
    print("최종 통과 |", phase)
    return 0


if __name__ == "__main__":
    sys.exit(main())
