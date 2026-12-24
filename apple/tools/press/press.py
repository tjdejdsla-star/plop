"""단추를 하나씩, 세 번씩 눌러 보고 표로 남긴다. tools/press.sh 가 부른다."""
import argparse
import json
import os
import shlex
import signal
import sys
import threading
import time
from pathlib import Path

from body import Died, Mac, Phone, Stuck, counts, spent
from page import name_of, read, summary, write
from stand import Stand
from work import Board, Worker, alike, areas

FEW, MANY = 3, 12  # 똑같이 생긴 줄이 MANY 개를 넘으면 고루 여섯만, 이름까지 같은 단추는 FEW 개만 눌러 본다
CLOCK = "2026-10-15 14:20"


def options():
    given = argparse.ArgumentParser()
    given.add_argument("kind", choices=["mac", "phone", "trap", "trap-phone"])
    given.add_argument("places", nargs="*")
    given.add_argument("--app", required=True)
    given.add_argument("--app-id", default="")
    given.add_argument("--hand", default="", help="Mac 앱에 끼울 손, 아이폰 앱에 끼울 귀")
    given.add_argument("--runner", default="")
    given.add_argument("--device", default="")
    given.add_argument("--demo", required=True)
    given.add_argument("--out", required=True)
    given.add_argument("--rounds", type=int, default=3)
    given.add_argument("--workers", type=int, default=3)
    given.add_argument("--all", action="store_true", help="닮은 줄도 모두")
    given.add_argument("--frame", action="store_true", help="창의 틀(왼쪽 메뉴, 위 막대, 아래 탭)도")
    given.add_argument("--only", default="", help="이름에 이 글이 든 것만. 여럿이면 쉼표로")
    given.add_argument("--more", action="store_true", help="앞에 누른 표에 이어서. 세 번 다 된 것은 한 번만 눌러 딸린 것을 찾는다")
    given.add_argument("--skip", default="", help="이름에 이 글이 든 것은 빼고. 여럿이면 쉼표로")
    given.add_argument("--look", default="light")
    given.add_argument("--words", default="ko")
    given.add_argument("--size", default="1240x820")
    given.add_argument("--text", default="large")
    given.add_argument("--extra", default="", help="앱에 더 줄 인자(-typed 멈추기 …)")
    given.add_argument("--world", default="", help="연습용 plop 에 더 줄 인자(--many, --empty …)")
    return given.parse_intermixed_args()


def main():
    # 밖에서 끝내도 켜 둔 앱과 본체를 데리고 끝난다
    for sign in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sign, lambda *_: sys.exit(1))
    given = options()
    is_trap = given.kind.startswith("trap")
    kind = "phone" if "phone" in given.kind else "mac"
    out = Path(given.out).resolve() / given.kind
    out.mkdir(parents=True, exist_ok=True)
    count = given.workers if kind == "mac" else 1
    world = ["--speed", "0", "--clock", CLOCK, *given.world.split()]
    if given.words != "ko":
        world += ["--lang", given.words]
    look = ["-look", given.look, "-size", given.size, "-text", given.text, "-AppleLanguages", f"({given.words})", *shlex.split(given.extra)]
    stand = Stand(out.parent / f"stand-{kind}", given.demo, world, count)
    if kind == "mac":
        bodies = [Mac(out.parent / f"run-{'phone' if 'phone' in given.kind else 'mac'}", i, stand.doors[i], given.app, given.hand, look) for i in range(count)]
    else:
        bodies = [Phone(out.parent / f"run-{'phone' if 'phone' in given.kind else 'mac'}", 0, stand.doors[0], given.app_id, given.runner, given.hand, given.device, look)]
    is_bad = False
    try:
        for index, place in enumerate(given.places):
            began = time.time()
            with_frame = is_trap or given.frame or place == "home"
            old = read(place, out) if given.only or given.more else []
            board, skipped = press(place, bodies, stand.doors, out, given, with_frame, old)
            is_bad |= write(place, board.rows, skipped, out, time.time() - began, board.aside, old)
            print(f"{place}: {len(board.rows)}개를 {given.rounds}번씩, {time.time() - began:.0f}초. 이상한 것 {sum(bool(r['bad']) for r in board.rows)}개", flush=True)
    finally:
        for body in bodies:
            body.close()
        stand.close()
        summary(out)
        if os.environ.get("TIMES"):
            print({k: f"{counts[k]}번 {v:.1f}초" for k, v in sorted(spent.items(), key=lambda e: -e[1])})
    if is_trap:
        from trap import check

        sys.exit(check(board.rows, kind))


def press(place, bodies, doors, out, given, with_frame, old=()):
    """화면 하나."""
    began = time.time()
    folder = out / name_of(place)
    folder.mkdir(parents=True, exist_ok=True)
    if not old:
        for photo_file in folder.glob("*.jpg"):
            photo_file.unlink()
    board = Board([s for s in given.skip.split(",") if s], [r for r in old if not r["bad"]] if given.more else (), [o for o in given.only.split(",") if o])
    first = Worker(bodies[0], doors[0], place, board)
    start = first.fresh()
    # 켤 때마다 다른 모습이면 견줄 수가 없다
    bodies[0].picture(folder / "00.png")
    (folder / "00.json").write_text(json.dumps(start["nodes"], ensure_ascii=False))
    keep = (lambda node: True) if with_frame else (lambda node: not in_frame(node, bodies[0].kind, start))
    found = first.survey(start, keep)
    found = [t for t in found if board.wants(t)]
    chosen, skipped = (found, []) if given.all else sample(found)
    skipped += [f"{t.kind} `{t.title}`: 꺼져 있어 누르지 않음" for t in chosen if not t.enabled]
    board.add([t for t in chosen if t.enabled])
    board.add(first.probes(first.back(), keep))
    workers = [first] + [Worker(bodies[i], doors[i], place, board, start) for i in range(1, len(bodies))]
    numbers = iter(range(1 + max((int(p.stem) for p in folder.glob("*.jpg") if p.stem.isdigit()), default=0), 10000))
    lock, broken = threading.Lock(), []

    def work(worker):
        try:
            if worker is not first:
                worker.fresh()
            while True:
                target = board.take()
                if not target:
                    return
                row = None
                try:
                    row = worker.trial(target, given.rounds)
                    if row:
                        row["picture"] = photo(worker, row, folder, lock, numbers)
                except (Died, Stuck) as why:
                    row = {"target": target, "tries": [], "bad": [f"도구가 끝까지 눌러 보지 못함({type(why).__name__})"], "picture": None}
                    worker.fresh()
                finally:
                    board.done(row)
                    # 오래 걸리는 화면이다. 끝나기 전에도, 끊겨도 볼 수 있게 그때까지의 표를 남겨 둔다
                    with lock:
                        write(place, list(board.rows), [f"아직 누르는 중: 남은 것 {len(board.todo)}개", *skipped], out, time.time() - began, set(board.aside), old)
        except BaseException as why:
            broken.append(why)
            raise

    threads = [threading.Thread(target=work, args=(w,), daemon=True) for w in workers]
    for one in threads:
        one.start()
    for one in threads:
        one.join()
    skipped += [f"끌어다 놓기 `{title}`: 한 번 해 보았고 아무 일도 없음" for title in board.quiet]
    if len(broken) == len(threads):
        # 앱이 더는 켜지지 않아도 그때까지 눌러 본 것은 표로 남긴다
        if not board.rows:
            raise SystemExit(f"{place}: {broken[0]}")
        print(f"{place}: 끝까지 눌러 보지 못함. {broken[0]}", flush=True)
        skipped.insert(0, f"**끝까지 눌러 보지 못함**: {len(board.rows)}개까지. {broken[0]}")
    return board, skipped


def photo(worker, row, folder, lock, numbers):
    """이상한 것과, 눌러서 크게 달라진 것만 찍는다. 마지막에 누른 모습이 아직 화면에 있다."""
    last = row["tries"][-1]
    if last.trouble or not last.look or not (row["bad"] or last.change.came):
        return None
    with lock:
        number = next(numbers)
    try:
        worker.body.picture(folder / f"{number:02}.png")
    except (Died, Stuck):
        return None
    return f"{number:02}.jpg"


def in_frame(node, kind, look):
    """모든 화면에 똑같이 있는 창의 틀. 첫 화면에서 한 번만 눌러 보면 된다."""
    x, y, w, h = node["f"]
    if kind == "phone":
        return node["s"] == "tab"
    tall = max((win["h"] for win in look.get("windows", [])), default=0)
    return x + w <= 72 or y + h <= 48 or y >= tall - 27


def sample(targets):
    """똑같이 생긴 줄이 아주 많으면 고루 몇 개만."""
    groups, chosen, skipped = {}, [], []
    for t in targets:
        same = (t.how, t.role, round(t.box[0] / 8), t.name if t.box[2] < 120 else None, round(t.box[2] / 24) if t.scroll else t.name)
        groups.setdefault(same, []).append(t)
    for (how, role, _, words, _), group in groups.items():
        most, few = (FEW, FEW) if words is not None else (MANY, 6)
        if how == "right":
            most, few = 2, 2
        if len(group) <= most:
            chosen += group
            continue
        for one in group:
            one.more["like"] = True
        picked = [group[round(i * (len(group) - 1) / (few - 1))] for i in range(few)]
        chosen += picked
        skipped.append(f"{group[0].kind} {len(group)}개가 똑같이 생겨 {few}개만 눌러 봄(첫 것 `{group[0].title}`)")
    chosen.sort(key=targets.index)
    return chosen, skipped


if __name__ == "__main__":
    os.chdir(Path(__file__).resolve().parents[2])
    main()
