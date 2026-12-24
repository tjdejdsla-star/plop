"""누르기: 화면에서 누를 것을 모두 찾고, 하나를 처음 모습에서 세 번 누르고, 무슨 일이 일어났는지 적는다."""
import json
import os
import re
import threading
import time
import urllib.parse

from body import Died, Stuck
from sight import KEYS, TYPED, Change, Target, alike, is_target, middle, name, plain, short

# 세 번을 저마다 다른 데를 누른다: 가운데, 왼쪽 끝, 오른쪽 끝. 가려졌거나 빈 곳이 안 눌리는 것이 여기서 드러난다
SPOTS = (0.5, 0.1, 0.9)
WHERE = {0.5: "가운데", 0.1: "왼쪽 끝", 0.9: "오른쪽 끝"}
TYPING = "시험 글"
MOST_PAGES = 8
# 이보다 많이 새로 나오면 딸린 것이 아니라 화면 하나다. 그 화면을 따로 누른다
A_SCREEN = 12
DEEPEST = 3
LONG_STALL = 350  # ms. 시험판은 배포판보다 느리다
CODES = {"esc": (53, "\x1b"), "⏎": (36, "\r"), "⌫": (51, "\x7f")}
LETTERS = dict(zip("asdfhgzxcv", range(10))) | dict(
    zip("bqweryt123465=97-80]ou[ip", [11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35])
) | {"l": 37, "j": 38, "'": 39, "k": 40, ";": 41, "\\": 42, ",": 43, "/": 44, "n": 45, "m": 46, ".": 47}


class Once:
    """한 번 누른 것."""

    def __init__(self, spot):
        self.spot, self.change, self.calls, self.notes = spot, None, [], []
        self.stall, self.trouble, self.look = 0, None, None
        self.under = set()  # 글자판이 오르내리며 가렸다 보였다 하는 것. 견줄 때 보지 않는다

    @property
    def works(self):
        return bool(self.trouble) or bool(self.notes) or bool(self.calls) or not self.change.is_nothing

    @property
    def is_only_focus(self):
        return bool(self.change and self.change.focus and not self.calls and not self.notes and self.change.is_only_focus)

    @property
    def refused(self):
        return [c for c in self.calls if c.status >= 400]

    @property
    def twice(self):
        """한 번 눌렀는데 똑같은 부탁이 또 간 것."""
        sent = [f"{c.method} {short(road(c.path), 60)}" for c in self.calls if c.method != "GET"]
        whole = [(c.method, c.path, c.body) for c in self.calls if c.method != "GET"]
        return sorted({name for name, call in zip(sent, whole) if whole.count(call) > 1})

    def print(self):
        if self.trouble:
            return self.trouble
        # 봤다는 부탁은 화면이 열리면 저절로 간다. 누른 것과 겹치기도 하고 안 겹치기도 한다
        calls = sorted({f"{c.method} {plain(road(c.path))}" for c in self.calls if c.method != "GET" and not c.path.endswith("/seen")})
        # 본체에 간 부탁이 같으면 같은 일이다. 그 뒤에 무엇이 먼저 그려졌는지는 때마다 다르다
        # 화면이 열렸으면 어느 화면인지만 본다. 그 안의 것은 오는 대로 그려져 때마다 다르다
        opened = self.change.place or sorted({plain(h) for h in self.change.opened})
        change = bool(opened) if calls else opened or self.change.print(self.under)
        return json.dumps([change, calls, sorted(plain(n) for n in self.notes)], ensure_ascii=False)

    def say(self):
        if self.trouble:
            return self.trouble
        asked = [f"`{c.method} {short(road(c.path), 60)}`{body(c)}" for c in self.calls if c.method != "GET"]
        read = [road(c.path) for c in self.calls if c.method == "GET"]
        out = asked + self.notes + ([self.change.say()] if self.change.say() else [])
        if not out and read:
            out = [f"다시 읽음 `{short(read[0], 50)}`"]
        return " · ".join(out) or "아무 일도 없음"


def road(path):
    return urllib.parse.unquote(path)


def body(call):
    text = call.body.decode("utf-8", "replace") if call.body else ""
    return f" {short(text, 80)}" if text and text != "{}" else ""


class Board:
    """일꾼들이 함께 보는 할 일과 한 일."""

    def __init__(self, skip=(), past=(), only=()):
        self.skip, self.past, self.only = skip, past, only  # past: 앞에서 눌러 세 번 다 된 것
        self.todo, self.rows, self.known, self.busy = [], [], set(), 0
        self.aside = set()  # 어느 단추의 탓도 아닌 것
        self.quiet = []  # 끌어다 놓아도 아무 일이 없던 자리. 받는 자리가 아닐 수도 있다
        self.gate = threading.Condition()

    def add(self, targets):
        with self.gate:
            for target in targets:
                if target.mark not in self.known and self.wants(target) and not any(s in target.title for s in self.skip):
                    self.known.add(target.mark)
                    self.todo.append(target)
            self.gate.notify_all()

    def wants(self, target):
        """누를 것이면 "누르기", 누를 것으로 가는 길이면 "지나가기", 아니면 빈 글. 고른 것이 "더 보기 › 고정" 이면 더 보기는 길이다."""
        names, best = [t.name for t in (*target.path, target)], ""
        for asked in self.only:
            steps = [s.strip() for s in asked.split("›")]
            if len(steps) == 1 and asked in target.title:
                return "누르기"
            if len(steps) > 1 and all(s in n for s, n in zip(steps, names)):
                if len(names) >= len(steps):
                    return "누르기"
                best = "지나가기"
        return best if self.only else "누르기"

    def take(self):
        with self.gate:
            while not self.todo and self.busy:
                self.gate.wait(1)
            if not self.todo:
                return None
            self.busy += 1
            return self.todo.pop(0)

    def done(self, row):
        with self.gate:
            self.busy -= 1
            if row:
                self.rows.append(row)
            self.gate.notify_all()


class Worker:
    def __init__(self, body, door, place, board, start=None):
        self.body, self.door, self.place, self.board = body, door, place, board
        self.start, self.since, self.opened = start, 0, 0
        self.starts = [start] if start else []
        self.is_spoiled = False
        self.trace = open(body.folder / f"trace-{body.who}.log", "a", buffering=1)

    def note(self, words):
        """무엇을 하고 있는지. 도구가 느리거나 엉뚱할 때 여기부터 본다(build/press/run-*/trace-*.log)."""
        self.trace.write(f"{time.strftime('%H:%M:%S')} {words}\n")

    # MARK: 처음 모습

    def fresh(self):
        """앱을 새로 켠다."""
        for again in range(3):
            if self.wrote():
                self.swap()
            try:
                self.body.open(self.place)
                self.opened += 1
                look = self.calm(500, 6000)
                # 늦게 온 자료까지 다 그린 뒤의 모습이 처음이다
                look = self.calm(300, 3000)
                if self.start is None:
                    self.start = look
                # 새로 켠 모습은 모두 처음이다. 본체마다 도는 일의 말이 조금씩 다르다
                if not self.is_start(look):
                    self.starts.append(look)
                return look
            except (Died, Stuck) as why:
                if again == 2:
                    raise SystemExit(f"{self.place}: 앱이 켜지지 않아요. {self.body.last_words() if isinstance(why, Died) else '대답이 없어요.'}")

    def back(self):
        """처음 모습으로. 되도록 앱을 끄지 않는다. 그래야 두 번째부터 안 되는 것이 보인다."""
        if self.is_spoiled:
            self.is_spoiled = False
            return self.fresh()
        try:
            self.body.ask("rest")
            self.hush()
            if self.wrote():
                self.swap()
            self.body.ask("again")
            look = self.calm(150, 3000)
            if self.is_start(look):
                return look
            look = self.calm(700, 3000)
            if self.is_start(look):
                return look
            self.note(f"처음과 다름 {alike(self.start, look):.2f}: {Change(self.start, look).say()}")
        except (Died, Stuck) as why:
            self.note(f"되돌리다 {type(why).__name__}")
        return self.fresh()

    def is_start(self, look):
        if any("닿지 않아요" in name(n) for n in look["nodes"]):
            return False  # 본체를 바꾼 뒤 아직 다시 잇는 중
        return any(alike(start, look) > 0.96 for start in self.starts)

    def wrote(self):
        return any(c.method != "GET" for c in self.door.since(self.since))

    def swap(self):
        self.door.swap()
        self.since = self.door.mark()

    def hush(self, most=4.0):
        end = time.time() + most
        time.sleep(0.03)
        while not self.door.quiet() and time.time() < end:
            time.sleep(0.03)

    def calm(self, least=120, most=3000):
        """화면도 본체도 잠잠해질 때까지."""
        look = self.body.settle(least, most)
        if not self.door.quiet():
            self.hush()
            look = self.body.settle(120, most)
        return look

    # MARK: 찾기

    def survey(self, look, keep=lambda node: True):
        """누를 것을 모두. 굴려야 보이는 것은 끝까지 굴려 본다."""
        found = {}
        self._take(found, look, keep)
        for z, area in enumerate(areas(look)):
            if area["g"][1] <= area["g"][2] + 4:
                continue
            at, last = -1000.0, None  # 위 막대에 가려지는 만큼은 0 보다 위에 있다
            for _ in range(MOST_PAGES):
                now = self.body.ask("scroll", z=z, y=at)
                if now.get("error") or (last is not None and now["y"] <= last + 1):
                    break
                last, at = now["y"], now["y"] + area["g"][2] * 0.8
                self._take(found, self.calm(100, 1500), keep)
        return list(found.values())

    def probes(self, look, keep=lambda node: True):
        """해 봐야 아는 손짓. 길게 누르기와 밀기, 마우스 올리기는 화면에 드러나지 않아 몇 곳만 해 보고, 무언가 나오면 제대로 세 번 본다."""
        views, out, seen = areas(look), [], {}
        width = max((n["f"][2] for n in look["nodes"]), default=1)
        rows = {n["i"] for n in look["nodes"] if n["r"] == "AXRow"}

        def add(node, how):
            group = how, node["r"], round(node["f"][0] / 24), round(node["f"][2] / 60)
            seen[group] = seen.get(group, 0) + 1
            if seen[group] <= 2:
                out.append(Target(node, how, place_in(node, views), more={"probe": True}))

        spots = [n["f"] for n in look["nodes"] if is_target(n) and n["f"][3] < 200]
        is_inside = lambda node: any(x <= middle(node)[0] <= x + w and y <= middle(node)[1] <= y + h for x, y, w, h in spots)
        for node in look["nodes"]:
            if not (node["y"] or self.place == "trap" and place_in(node, views)) or not keep(node) or not name(node) or node["r"] in TYPED or node["f"][3] > 600:
                continue
            is_wide = node["f"][2] >= width * 0.45
            if self.body.kind == "mac":
                if is_target(node) and node["f"][2] >= 180:
                    add(node, "hover")
                continue
            if (is_target(node) and is_wide) or (node["r"] == "AXStaticText" and (len(name(node)) >= 12 or self.place == "trap") and not is_inside(node)):
                add(node, "hold")
            if node["r"] == "AXImage" and is_wide or self.place == "trap" and "두 번" in name(node):
                add(node, "double")
            if is_target(node) and is_wide and node["u"] in rows:
                add(node, "swipe left")
                add(node, "swipe right")
        if self.body.kind == "phone":
            out += self._carries(look, rows, width)
        bar = next((n for n in look["nodes"] if n["r"] == "AXButton" and n["s"] == "bar" and n["f"][0] < 40), None)
        if bar:
            out.append(Target({**bar, "l": "왼쪽 끝에서 오른쪽으로 밀어 돌아가기", "r": "AXGroup"}, "edge"))
        return out

    @staticmethod
    def _carries(look, rows, width):
        """줄을 끌어 다른 묶음의 머리에 놓기. 보이는 머리 둘에 하나씩."""
        lines = [n for n in look["nodes"] if n["y"] and is_target(n) and n["u"] in rows and n["f"][2] >= width * 0.45]
        heads = [n for n in look["nodes"] if n["y"] and n["r"] == "AXHeading" and not n["s"] and name(n)]
        out = []
        for head in heads[:2]:
            far = max(lines, key=lambda n: abs(middle(n)[1] - middle(head)[1]), default=None)
            if far:
                out.append(Target(far, "carry", more={"probe": True, "to": name(head)}))
        return out

    @staticmethod
    def _take(found, look, keep):
        views = areas(look)
        for node in look["nodes"]:
            has_menu = "menu" in node["a"] and node["r"] not in TYPED
            if not (is_target(node) or has_menu) or not keep(node):
                continue
            scroll = place_in(node, views)
            if not node["y"] and not (scroll and scroll["aside"]):
                continue
            if has_menu:
                more = Target(node, "right", scroll)
                found.setdefault(more.mark, more)
            if not is_target(node):
                continue
            target = Target(node, how_of(node), scroll)
            found.setdefault(target.mark, target)
            keys = KEYS.match(node["h"] or "")
            if keys:
                more = Target(node, "key", scroll, more={"keys": keys.group(2)})
                found.setdefault(more.mark, more)

    # MARK: 누르기

    def bring(self, target, look):
        """그것이 보이게 굴리고 다시 찾는다."""
        if target.how == "edge" or (target.how == "key" and target.path):
            return as_node(target)
        if target.how == "pick":
            return next((m for m in menu_lines(look.get("menu", [])) if m["l"] == target.name), None)
        here = target.find(look)
        if here and max(abs(p - q) for p, q in zip(middle(here), middle({"f": target.box}))) < 3:
            return here  # 처음부터 보이는 것. 굴릴 것이 없다
        if target.scroll:
            seat = target.scroll
            down = seat["y"]
            for _ in range(3):
                now = self.body.ask("scroll", z=seat["z"], y=down - seat["tall"] / 2, x=max(0, seat["x"] - seat["wide"] / 2))
                look = self.calm(80, 1200)
                area = next(iter(areas(look)[seat["z"]:]), None)
                if not area or "y" not in now:
                    break
                near = area["f"][0] + seat["x"] - now["x"], area["f"][1] + down - now["y"]
                node = target.find(look, near, hidden=True)
                if not node or node["y"]:
                    return node
                # 긴 목록은 굴리고 나서야 줄의 높이를 안다. 그만큼 어긋난 것을 다시 맞춘다
                down = now["y"] + middle(node)[1] - area["f"][1]
        return target.find(look)

    def act(self, target, node, look, part=0.5):
        w = node.get("w", 0)
        if target.how == "pick":
            return self.body.ask("pick", k=node["k"])
        x, y = aim(node, look, part)
        if target.how == "right":
            # 띄우지 않고 가로챈 메뉴는 그 뒤로도 손짓을 붙들고 있다. 한 번 본 다음에는 앱을 새로 켠다
            self.is_spoiled = True
            self.body.ask("right", w=w, x=x, y=y)
        elif target.how == "key":
            code, text, mods = stroke(target.more["keys"])
            self.body.ask("key", w=0, code=code, text=text, mods=mods)
        elif target.how == "enter":
            self.body.ask("key", w=w, code=36, text="\r", mods=[])
        elif target.how == "hover":
            self.body.ask("hover", w=w, x=x, y=y)
        elif target.how == "double":
            self.body.ask("double", w=w, x=x, y=y)
        elif target.how == "hold":
            self.body.ask("right", w=w, x=x, y=y)
        elif target.how.startswith("swipe"):
            left, _, wide, _ = node["f"]
            here, there = left + wide * 0.8, left + wide * 0.3
            if target.how == "swipe right":
                here, there = there, here
            self.body.ask("drag", w=w, x=here, y=y, x2=there, y2=y)
        elif target.how == "carry":
            head = next((n for n in look["nodes"] if n["y"] and name(n) == target.more["to"]), None)
            if head:
                there = middle(head)
                self.body.ask("carry", w=w, x=x, y=y, x2=there[0], y2=there[1])
        elif target.how == "edge":
            # 글자판이 올라오는 사이에는 시스템이 밀기를 받지 않는다
            time.sleep(0.6)
            self.body.ask("drag", w=w, x=2, y=420, x2=340, y2=420)
        elif target.how == "drag":
            left, _, wide, _ = node["f"]
            self.body.ask("drag", w=w, x=x, y=y, x2=left + wide * (0.9 if part < 0.9 else 0.1), y2=y)
        else:
            self.body.ask("tap", w=w, x=x, y=y)
            if target.how == "type":
                self.calm(60, 800)
                return self.body.ask("type", w=w, text=TYPING)

    def once(self, target, part=0.5, push=False):
        """처음 모습에서 한 번."""
        out, base = Once(part), None
        if self.body.kind == "phone" and any(t.how in ("type", "enter") for t in (*target.path, target)):
            out.under = {plain(name(n)) for n in self.start["nodes"]}
        self.note(f"{target.kind} {target.title} {part}{' 화면 읽기로' if push else ''}")
        look = self.back()
        mark = self.door.mark()
        try:
            for step in target.path:
                node = self.bring(step, look)
                if not node:
                    # 앞의 누름이 본체에 다녀와야 나오는 것도 있다
                    look = self.calm(600, 2500)
                    node = self.bring(step, look)
                if not node:
                    out.trouble = f"{step.name} 을 다시 찾지 못함"
                    return out
                self.act(step, node, look)
                before, look = look, self.calm(120, 3000)
                if look.get("is_menu") and not before.get("is_menu") or is_sheet(before, look):
                    # 판 안에서 다음 장으로 간 것이면 견줄 곳은 여전히 판이 뜨기 전이다. 앞 장으로 돌아온 것도 달라진 것이다
                    base = base or before
                elif base and alike(base, look) > alike(before, look):
                    base = None
            node = self.bring(target, look)
            if not node:
                # 글자판이 올라오며 바뀌는 것처럼 늦게 자리 잡는 것이 있다
                look = self.calm(600, 2500)
                node = self.bring(target, look)
            if not node:
                out.trouble = "다시 찾지 못함"
                return out
            if target.how != "pick":
                look = self.body.ask("look")
                node = target.find(look, middle(node)) or node
            mark = self.door.mark()
            if push:
                self.body.ask("push", i=node["i"])
            else:
                self.act(target, node, look, part)
            # 메뉴의 줄을 고르면 메뉴는 늘 닫힌다. 닫힌 것 말고 달라진 것을 봐야 하니 메뉴가 뜨기 전과 견준다
            compare = lambda after: Change(base if base and alike(base, after) > alike(look, after) else look, after)
            after = self.calm(120, 4000)
            out.change = compare(after)
            if out.change.is_nothing and not after["notes"] and not self.answers(mark):
                after = self.calm(700, 2500)
                out.change = compare(after)
            out.look, out.notes, out.stall = after, after["notes"], after.get("stall", 0)
            if any(k in ("되돌리기", "Undo") for k in out.change.came):
                # 되돌릴 수 있는 동안은 보내지 않고 기다린다. 앱이 물러나면 그때 보낸다
                self.body.ask("rest")
                time.sleep(0.3)
                self.hush()
        except Died:
            out.trouble = f"앱이 죽음: {self.body.last_words()}"
        except Stuck:
            out.trouble = "앱이 멈춤(15초 넘게 대답 없음)"
        out.calls = self.answers(mark)
        return out

    def answers(self, mark):
        return [c for c in self.door.since(mark) if not c.is_flow]

    # MARK: 하나를 세 번

    def trial(self, target, rounds):
        spots = SPOTS if target.how == "tap" else (0.5,) * 3
        if target.more.get("probe") and not self.answers_to(target):
            if target.how == "carry":
                self.board.quiet.append(target.title)
            return None
        if self.board.wants(target) == "지나가기" or any((r["kind"], r["title"]) == (target.kind, target.title) for r in self.board.past):
            self.board.add(self.children(target, self.once(target)))
            return None
        tries = [self.surely(target, spots[i % 3]) for i in range(rounds)]
        first = tries[0]
        notes = self.judge(target, tries)
        self.board.add(self.children(target, first))
        return {"target": target, "tries": tries, "bad": notes}

    def surely(self, target, part):
        """한 번 누른다. 길을 잃으면 앱을 새로 켜고 다시 한다. 본체는 처음 자료로 바뀌어도 앱은 앞에서 고른 것을 기억해, 단추의 이름이 달라져 있을 수 있다."""
        out = self.once(target, part)
        if out.trouble and "찾지 못함" in out.trouble:
            self.fresh()
            out = self.once(target, part)
        return out

    def answers_to(self, target):
        """이 손짓에 따로 나오는 것이 있나. 길게 눌러도 그냥 누른 것과 같으면 없는 것이다."""
        once = self.once(target)
        if target.how == "carry":
            return any(c.method != "GET" for c in once.calls)
        if target.how == "double" and not once.trouble:
            return once.works and once.print() != self.once(Target({**as_node(target), "p": ""}, "tap", target.scroll)).print()
        if once.trouble or not once.change.kids:
            return bool(once.trouble and "찾지" not in once.trouble)
        if target.how == "hover":
            return True
        plain_tap = Target({**as_node(target), "p": ""}, "tap", target.scroll)
        return self.once(plain_tap).print() != once.print()

    def judge(self, target, tries):
        """이상한 것들. 없으면 빈 줄."""
        bad = []
        troubles = {t.trouble for t in tries if t.trouble}
        bad += sorted(troubles)
        whole = [t for t in tries if not t.trouble]
        # 창이 처음 초점을 줄 때 어쩌다 겹친 것은 단추가 한 일이 아니다
        if any(not t.works or t.is_only_focus for t in whole) and not all(t.is_only_focus for t in whole):
            for t in whole:
                if t.is_only_focus:
                    t.change.focus = None
        works = [t.works for t in whole]
        if whole and not any(works):
            # 이미 골라져 있는 것을 또 누르거나, 치는 대로 찾아 주는 칸에서 돌아옴 글쇠를 치면 달라질 것이 없다
            if not target.is_chosen and not (target.how == "enter" and target.more.get("live")):
                bad.append(self.why_nothing(target))
        elif not all(works):
            # 골라져 있던 것을 눌렀을 때 바뀐 것은 그사이 저절로 온 소식이다
            if not target.is_chosen:
                bad.append(self.why_sometimes(target, whole))
        elif len({t.print() for t in whole}) > 1 and not self.is_one_place(whole):
            bad.append("누를 때마다 다른 일이 일어남")
        for call in {f"{c.method} {road(c.path)} {c.status}": c for t in whole for c in t.refused}.values():
            said = f"`{call.method} {short(road(call.path), 60)}` {call.status}"
            # 읽다가 거절당한 것은 화면의 탓이다. 그때 누르던 단추마다 적지 않는다
            if call.method == "GET" and not any(t.change.opened for t in whole):
                self.board.aside.add(said)
            else:
                bad.append(f"본체가 거절함: {said}")
        bad += [f"같은 부탁을 여러 번 보냄: `{name}`" for name in sorted({n for t in whole for n in t.twice})]
        # 한 번만 느린 것은 이 컴퓨터가 바빠서일 때가 많다
        slow = sorted(t.stall for t in whole)[len(whole) // 2] if whole else 0
        if slow > long_stall(self.body.kind):
            bad.append(f"누른 뒤 {slow / 1000:.1f}초 멈춤")
        if target.how == "type" and target.is_mute and any(works):
            bad.append("칠 수 있는데 화면 읽기에는 꺼진 칸으로 읽힘")
        if not target.name:
            bad.append("이름이 없음(화면 읽기가 읽지 못함)")
        return bad

    @staticmethod
    def is_one_place(tries):
        """부탁한 것이 같고 다다른 모습도 거의 같은가. 긴 목록은 때마다 몇 줄씩 더 그리거나 덜 그린다."""
        sent = [sorted(f"{c.method} {plain(road(c.path))}" for c in t.calls if c.method != "GET" and not c.path.endswith("/seen")) for t in tries]
        return all(s == sent[0] for s in sent) and all(alike(tries[0].look, t.look) > 0.85 for t in tries[1:])

    def why_nothing(self, target):
        if self.body.kind == "mac" and target.how == "tap" and self.once(target, push=True).works:
            over = self.hit(target)
            return "눌러도 아무 일이 없음. 화면 읽기로 누르면 됨: 가려졌거나 눌리는 자리가 없음" + (f"(맨 앞에 있는 것: {over})" if over else "")
        return "아무 일도 없음"

    def why_sometimes(self, target, tries):
        failed = [t for t in tries if not t.works]
        shut, fine = {t.spot for t in failed}, {t.spot for t in tries if t.works}
        # 자리 탓이면 다시 눌러도 되던 데는 되고 안 되던 데는 안 된다
        if not shut & fine and not any(self.once(target, s).works for s in shut) and all(self.once(target, s).works for s in fine):
            return f"{', '.join(WHERE[s] for s in SPOTS if s in shut)}이 눌리지 않음"
        if tries[0].works and not any(t.works for t in tries[1:]):
            return "처음 한 번만 됨"
        return "될 때도 있고 안 될 때도 있음"

    def is_elsewhere(self, once):
        """다른 스레드나 일을 읽어 왔나."""
        here = re.findall(r"\d+", self.place)
        read = [re.match(r"/(?:threads|jobs)/(\d+)", c.path) for c in once.calls if c.method == "GET"]
        return any(m and m.group(1) not in here for m in read)

    def hit(self, target):
        look = self.back()
        node = self.bring(target, look)
        if not node:
            return ""
        x, y = aim(node, look, 0.5)
        said = self.body.ask("hit", w=node["w"], x=x, y=y)
        return "" if said.get("i") == node["i"] else said.get("l", "")

    def children(self, target, once):
        """누르자 새로 나온 것도 누를 것이다. 다른 화면으로 넘어간 것은 그 화면의 몫이다."""
        if once.trouble or not once.look or len(target.path) >= DEEPEST - 1:
            return []
        path = (*target.path, target)
        out = [Target(menu_node(m), "pick", path=path) for m in menu_lines(once.look.get("menu", [])) if m["e"]]
        # 길게 눌러 뜬 메뉴는 나머지를 가려서 다른 화면처럼 보인다
        is_menu = target.how in ("hold", "right") or once.look.get("is_menu") or is_sheet(self.start, once.look)
        if not is_menu and (once.change.opened or alike(self.start, once.look) < 0.5):
            return out
        # 옆 칸에 스레드가 통째로 열린 것도 다른 화면이다
        if not is_menu and target.how in ("tap", "key", "enter"):
            many = sum(is_target(n) for n in once.change.kids)
            if many > A_SCREEN or (many > 3 and self.is_elsewhere(once)):
                return out
        views = areas(once.look)
        cx, cy = target.box[0] + target.box[2] / 2, target.box[1] + target.box[3] / 2
        first = {(n["r"], plain(name(n))) for n in self.start["nodes"] if is_target(n)}
        for node in once.change.kids:
            if not node["e"] and node["r"] not in TYPED:
                continue
            # 처음부터 있던 것이 다시 나온 것은 이미 눌러 본다
            if target.how != "hover" and (node["r"], plain(name(node))) in first:
                continue
            here = abs(middle(node)[0] - cx) < 4 and abs(middle(node)[1] - cy) < 4
            # 이름만 바뀐 제 자리의 단추(켜기, 끄기)는 한 번만 더 따라간다
            if here and target.path:
                continue
            out.append(Target(node, how_of(node), place_in(node, views), path))
        if target.how == "type":
            changed = once.change.gone or len(once.change.came) > 1
            out.append(Target({**as_node(target)}, "enter", target.scroll, path, more={"live": bool(changed)}))
            names = {f[0] for f in once.change.flips if f[2] == "누를 수 있게 됨"}
            out += [Target(n, "tap", place_in(n, views), path) for n in once.look["nodes"] if is_target(n) and n["y"] and name(n) in names]
        elif any(k in ("닫기", "Close") for k in once.change.came) and target.how == "tap" and self.body.kind == "mac":
            out.append(Target({**as_node(target), "l": "esc 글쇠로 닫기"}, "key", None, path, more={"keys": "esc"}))
        return out


def is_sheet(before, look):
    """뒤를 모두 가리는 작은 판(고르기, 더하기)이 떴는가. 다른 화면으로 넘어간 것이면 위 막대나 왼쪽 메뉴가 남아 있다."""
    nodes = [n for n in look["nodes"] if n["y"]]
    now, first = ({(n["r"], plain(name(n))) for n in some if is_target(n)} for some in (nodes, before["nodes"]))
    return 0 < len(now) <= A_SCREEN and not now & first and not any(n["s"] == "bar" for n in nodes) and not Change(before, look).opened


def long_stall(kind):
    """컴퓨터가 바쁘면 앱 탓이 아니어도 멈춘다. 바쁜 만큼 너그럽게 본다. 아이폰의 귀는 앱이 쓴 시간만 재므로 그럴 것이 없다."""
    return LONG_STALL if "phone" in kind else LONG_STALL * max(1, os.getloadavg()[0] / (os.cpu_count() or 1) / 2)


# MARK: 자리


def areas(look):
    return [n for n in look["nodes"] if "g" in n]


def place_in(node, views):
    """굴려야 보이는 것이면 두루마리 안의 자리."""
    z = node["z"]
    if z < 0 or z >= len(views):
        return None
    area = views[z]
    top, whole, tall, left, across, wide = area["g"]
    if whole <= tall + 4 and across <= wide + 4:
        return None
    x, y = middle(node)
    aside = across > wide + 4 and area["f"][1] <= y <= area["f"][1] + area["f"][3]
    return {"z": z, "x": x - area["f"][0] + left, "y": y - area["f"][1] + top, "tall": tall, "wide": wide, "aside": aside}


def aim(node, look, part):
    """누를 자리. 그 안에 든 다른 단추는 비켜 간다."""
    left, top, wide, tall = node["f"]
    inset = min(max(wide * 0.1, 6), wide * 0.25)
    others = [n["f"] for n in look["nodes"] if n["i"] != node["i"] and is_target(n) and n["w"] == node["w"] and n["f"][2] * n["f"][3] < wide * tall]
    for part in dict.fromkeys((part, (part + 0.5) / 2, 0.5)):
        x = left + (inset if part == 0.1 else wide - inset if part == 0.9 else wide * part)
        y = top + tall / 2
        if not any(a <= x <= a + c and b <= y <= b + d for a, b, c, d in others):
            break
    return x, y


def how_of(node):
    return "type" if node["r"] in TYPED else "drag" if node["r"] == "AXSlider" else "tap"


def as_node(target):
    return {"r": target.role, "l": target.name, "t": "", "p": "", "v": "", "h": "", "f": target.box, "w": target.window, "e": True, "i": -1}


def menu_lines(menu, way=(), above=""):
    """메뉴의 줄 모두. 하위 메뉴는 그 안의 줄로 편다("나중에 하기 › 내일"). k 는 몇 번째 줄인지의 길이다."""
    out = []
    for m in menu:
        here = {**m, "k": [*way, m["k"]], "l": f"{above}{m['l']}"}
        out += menu_lines(m["more"], here["k"], f"{here['l']} › ") if m.get("more") else [here]
    return out


def menu_node(line):
    return {"r": "AXMenuItem", "l": line["l"], "t": "", "p": "", "v": "", "h": "", "f": [0, 0, 1, 1], "w": 0, "e": True, "i": -1}


def stroke(keys):
    mods = [m for sign, m in (("⌘", "cmd"), ("⇧", "shift"), ("⌥", "opt"), ("⌃", "ctrl")) if sign in keys]
    last = keys.strip("⌘⇧⌥⌃").lower()
    if last in CODES:
        return (*CODES[last], mods)
    return LETTERS.get(last, 0), last, mods
