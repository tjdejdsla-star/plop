#!/usr/bin/env python3
"""바뀐 파일과 이어진 시험만, 둘씩 돌린다 (a2-1210, Orca check-changed 참고).

  python3 tools/check_changed.py worker.py flow.py     # 이 파일들을 가져오거나 이름이 든 시험
  python3 tools/check_changed.py web/page.html         # 화면 추가 전후 검사
  python3 tools/check_changed.py --since 60            # 60분 안에 바뀐 .py 및 공용 화면
  python3 tools/check_changed.py --all                 # 모든 시험(둘씩)
  python3 tools/check_changed.py --logs 일번호 tests/이름_test.py ...  # 지정한 시험의 기록 보존
시험마다 빈 임시 PLOP_DATA 를 주고, 포트는 시험이 스스로 빈 것을 고른다(tests/_kit.py).
"""
import concurrent.futures as cf
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOG_LIMIT = 10 * 1024
JOBS = int(os.environ.get("CHECK_JOBS", "2"))
TIMEOUT = int(os.environ.get("CHECK_TIMEOUT", "300"))
WEB = re.compile(r"(^|/)web/(page\.html|(desktop/)?[\w.-]+\.(js|css))$")   # 화면을 이루는 것(page.py)


def changed(args):
    if "--since" in args:
        mins = float(args[args.index("--since") + 1])
        cut = time.time() - mins * 60
        out = []
        paths = glob.glob(os.path.join(ROOT, "*.py")) + glob.glob(os.path.join(ROOT, "channels", "*.py"))
        paths += [p for d in ("web", "web/desktop") for p in glob.glob(os.path.join(ROOT, d, "*")) if WEB.search(os.path.relpath(p, ROOT))]
        for p in paths:
            if os.path.getmtime(p) >= cut:
                out.append(os.path.relpath(p, ROOT))
        return out
    return [a for a in args if not a.startswith("-")]


def pick(files):
    tests = sorted(glob.glob(os.path.join(ROOT, "tests", "*_test.py")))
    if "--all" in sys.argv:
        return tests
    stems = {os.path.splitext(os.path.basename(f))[0] for f in files}
    screen = any(WEB.search(os.path.normpath(f)) or f.endswith("tests/screen_preview.js")
                 or (f.endswith(".swift") and "AppShared/Native/" in f) for f in files)
    out = []
    for t in tests:
        name = os.path.basename(t)
        if os.path.relpath(t, ROOT) in files or (screen and name == "screen_add_test.py"):
            out.append(t); continue
        try:
            src = open(t, encoding="utf-8").read()
        except OSError:
            continue
        for s in stems:
            if s in name or re.search(r"^\s*(import|from)\s+[^\n]*\b%s\b" % re.escape(s), src, re.M):
                out.append(t); break
    return out


def run(t):
    d = tempfile.mkdtemp(prefix="plop-check-")
    env = dict(os.environ, PLOP_DATA=d, PLOP_WORK_DIR=os.path.join(d, "work"))
    env.pop("PLOP_SERVER_PORT", None)
    env.pop("PLOP_CONFIG", None)
    t0 = time.time()
    try:
        r = subprocess.run([sys.executable, "-B", t], cwd=ROOT, env=env, stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT, timeout=TIMEOUT)
        rc, out = r.returncode, r.stdout.decode("utf-8", "replace")
    except subprocess.TimeoutExpired as e:
        rc, out = 124, (e.output or b"").decode("utf-8", "replace") + "\n시간 넘김 %d초\n" % TIMEOUT
    shutil.rmtree(d, ignore_errors=True)
    return t, rc, out, time.time() - t0


# plop 시험의 개별 통과 줄과 마지막 집계가 일치할 때만 통과 줄을 접는다.
_TOTAL = re.compile(r"(?:(?:[a-zA-Z0-9_-]+: )?(\d+)개 모두 통과|모두 통과: (\d+)|모두 통과 \((\d+)개\))")
_PASS = re.compile(r"  통과  \S.*")
_PROBLEM = re.compile(r"^\s*(?:실패|오류|시간 초과|FAIL(?:ED)?|ERROR|TIMEOUT|Traceback)\b", re.I)
_DETAIL = re.compile(r"[=←]|\b(?:FAIL(?:ED)?|ERROR|TIMEOUT|Traceback|실패|오류)\b", re.I)
_MEASURE = re.compile(r"기준높이=(\d+)\s+관측높이=(\d+)")


def inspect_log(out):
    """종료 상태와 별개로 모순을 확인한다. 알 수 없는 형식은 원문 그대로."""
    lines = out.splitlines()
    total = _TOTAL.fullmatch(lines[-1]) if lines else None
    passed = sum(bool(_PASS.fullmatch(line)) for line in lines)
    conflict = any(a != b for a, b in _MEASURE.findall(out))
    conflict |= any(_PROBLEM.match(line) and line.strip() != "실패 0개" for line in lines)
    if total and passed:
        conflict |= str(passed) != next(n for n in total.groups() if n is not None)
    if conflict:
        return out, True
    if not total or not passed:
        return out, False
    # 수치·진단이 붙은 통과 줄은 남기고 형식 자체가 낯설면 전체를 남긴다.
    keep = []
    for line in lines[:-1]:
        if _PASS.fullmatch(line) and not _DETAIL.search(line):
            continue
        if line and not _PASS.fullmatch(line) and not re.match(r"^\d+\. ", line):
            return out, False
        keep.append(line)
    return "\n".join(keep + [lines[-1]]) + "\n", False


def archive(job, raw):
    # 한 일 안에서 재시도하더라도 이전 원문은 덮어쓰지 않는다.
    sys.path.insert(0, ROOT)
    try:
        import extbox
        folder = extbox.box_dir(job)
    finally:
        sys.path.pop(0)
    os.makedirs(folder, mode=0o700, exist_ok=True)
    with tempfile.NamedTemporaryFile(mode="wb", dir=folder, prefix="시험-", suffix=".log", delete=False) as f:
        f.write(raw)
        return f.name


def log_report(job, results):
    full, brief, bad = [], [], []
    for t, rc, out, sec in results:
        name = os.path.basename(t)
        short, conflict = inspect_log(out)
        if rc or conflict:
            bad.append(name)
            short = out
        title = "[%s · 종료 %d · %.1f초%s]\n" % (name, rc, sec, " · 판정 불일치" if conflict and not rc else "")
        full.append(title + out + "\n")
        brief.append(title + short + "\n")
    end = "시험 %d개 · 실패 또는 확인 필요 %d개%s\n" % (len(full), len(bad), " · " + ", ".join(bad) if bad else "")
    raw = ("".join(full) + end).encode("utf-8")
    report = raw
    if len(raw) >= LOG_LIMIT:
        try:
            path = archive(job, raw)
        except (OSError, ImportError, ValueError, KeyError):
            pass  # 다시 열 수 없으면 생략하지 않는다.
        else:
            prefix = "[시험 원문 %d바이트] %s\n" % (len(raw), path)
            compact = (prefix + "".join(brief) + end).encode("utf-8")
            report = compact if len(compact) < len(raw) else prefix.encode("utf-8") + raw
    return report.decode("utf-8"), int(bool(bad))


def main():
    if sys.argv[1:2] == ["--logs"]:
        args = sys.argv[2:]
        if len(args) < 2 or not re.fullmatch(r"[0-9]+", args[0]) or any(
                not re.fullmatch(r"tests/[\w.-]+_test\.py", f) or not os.path.isfile(os.path.join(ROOT, f))
                for f in args[1:]):
            print("일 번호와 실행할 tests/이름_test.py 경로를 정확히 적어 주세요.")
            return 2
        with cf.ThreadPoolExecutor(JOBS) as ex:
            report, code = log_report(args[0], ex.map(run, [os.path.join(ROOT, f) for f in args[1:]]))
        print(report, end="")
        return code
    files = changed(sys.argv[1:])
    tests = pick(files)
    if not tests:
        print("돌릴 시험이 없어요.")
        return 0
    print("시험 %d개를 %d개씩 돌려요." % (len(tests), JOBS))
    bad = []
    with cf.ThreadPoolExecutor(JOBS) as ex:
        for t, rc, out, sec in ex.map(run, tests):
            name = os.path.basename(t)
            print("%s %s (%.0f초)" % ("통과" if rc == 0 else "실패", name, sec))
            if rc != 0:
                bad.append(name)
                print(out, end="" if out.endswith("\n") else "\n")
    print("실패 %d개%s" % (len(bad), (": " + ", ".join(bad)) if bad else ""))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
