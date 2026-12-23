"""보기: 화면의 나무에서 누를 것을 가려내고, 누르기 전과 뒤를 견줘 무엇이 달라졌는지 말한다."""
import re
from collections import Counter

KINDS = {
    "AXButton": "단추", "AXLink": "링크", "AXCheckBox": "켜고 끄기", "AXSwitch": "켜고 끄기", "AXToggle": "켜고 끄기", "AXRadioButton": "고르기",
    "AXPopUpButton": "고르는 메뉴", "AXMenuButton": "메뉴 단추", "AXDisclosureTriangle": "펼치기", "AXSlider": "밀어 맞추기", "AXIncrementor": "늘리고 줄이기",
    "AXTextField": "입력칸", "AXTextArea": "입력칸", "AXComboBox": "입력칸", "AXTab": "탭", "AXCell": "줄",
}
TYPED = {"AXTextField", "AXTextArea", "AXComboBox"}
# 되돌리거나 그만두는 말. 눌러서 처음 모습으로 돌아가는 데에 먼저 쓴다
WAYS_BACK = ("되돌리기", "취소", "닫기", "Undo", "Cancel", "Close")
KEYS = re.compile(r"^(.*?)\s*((?:[⌘⇧⌥⌃]+[^\s⌘⇧⌥⌃])|esc|⏎|⌫)$")


def name(node):
    return " ".join((node["l"] or node["t"] or node["p"] or (node["v"] if node["r"] not in TYPED else "") or node["h"]).split())


def is_target(node):
    # 고를 수만 있는 글(긴 답, 문서)도 AppKit 에서는 입력칸으로 읽힌다. 이름 없이 글만 들어 있고 고칠 수 없다
    if node["r"] == "AXTextArea" and not node["e"] and not node["l"] and node["v"]:
        return False
    return node["r"] in KINDS and not node["s"].startswith(("AXIncrement", "AXDecrement", "AXHostingView")) and node["f"][2] > 0 and node["f"][3] > 0


def middle(node):
    x, y, w, h = node["f"]
    return x + w / 2, y + h / 2


def plain(words):
    """세 번을 견줄 때, 누를 때마다 달라지는 것이 당연한 것(숫자, 시각, 번호)은 지운다."""
    words = re.sub(r"\bu1[0-9a-f]{9,}\b", "u*", words)
    words = re.sub(r"[0-9a-fA-F]{8}-[0-9a-fA-F-]{27}", "id*", words)
    return re.sub(r"\d+([.,:]\d+)*", "#", words)


class Target:
    """누를 것 하나. path 는 이것이 보이기까지 먼저 눌러야 하는 것들이다."""

    def __init__(self, node, how="tap", scroll=None, path=(), more=None):
        self.role, self.name = node["r"], name(node)
        self.how, self.scroll, self.path = how, scroll, tuple(path)
        self.box, self.window = node["f"], node["w"]
        # 쓸 수 있는데도 꺼졌다고 말하는 칸이 있다. 쳐 보면 안다
        self.enabled = node["e"] or node["r"] in TYPED
        self.is_mute = not node["e"] and node["r"] != "AXTextArea"
        self.is_chosen = node.get("c", False)
        self.more = more or {}

    @property
    def kind(self):
        return {"right": "오른쪽 단추", "pick": "메뉴 줄", "key": "글쇠", "hold": "길게 누르기", "swipe left": "왼쪽으로 밀기", "swipe right": "오른쪽으로 밀기",
                "edge": "화면 끝에서 밀기", "hover": "마우스 올리기", "drag": "끌기", "carry": "끌어다 놓기", "double": "두 번 누르기", "enter": "돌아옴 글쇠"}.get(
            self.how, KINDS.get(self.role, "누를 것")
        )

    @property
    def title(self):
        own = self.name or "(이름 없음)"
        if self.how == "key":
            own = f"{own} {self.more.get('keys', '')}".strip()
        if self.how == "carry":
            own = f"{own} → {self.more['to']}"
        return " › ".join([*(t.name or "(이름 없음)" for t in self.path), own])

    @property
    def is_like(self):
        """똑같이 생긴 여럿 가운데 하나인가. 손짓으로 나오는 메뉴는 줄마다 같다."""
        return bool(self.more.get("like")) or self.how in ("right", "hold", "hover", "swipe left", "swipe right")

    @property
    def mark(self):
        parent = self.path[-1] if self.path else None
        if parent and parent.is_like:
            # 닮은 줄마다 같은 메뉴가 나온다. 메뉴의 줄은 이름마다 한 번이면 된다
            return self.how, self.role, plain(self.name), parent.how, parent.role, round(parent.box[0] / 8), len(self.path)
        down = self.scroll["y"] if self.scroll else self.box[1]
        return self.how, self.role, self.name, round(self.box[0] / 8), round(down / 12), self.more.get("keys") or self.more.get("to"), tuple(t.mark for t in self.path)

    def find(self, look, near=None, hidden=False):
        """다시 본 화면에서 이것을 찾는다. 이름이 같은 것이 여럿이면 있어야 할 자리에 가장 가까운 것."""
        same = [n for n in look["nodes"] if n["r"] == self.role and name(n) == self.name and (hidden or n["y"])]
        if not same:
            same = [n for n in look["nodes"] if n["r"] == self.role and plain(name(n)) == plain(self.name) and (hidden or n["y"])]
        if not same and len(self.name) > 16:
            # 도는 일의 줄은 하는 말이 자꾸 바뀐다. 앞이 같으면 그 줄이다
            same = [n for n in look["nodes"] if n["r"] == self.role and name(n)[:14] == self.name[:14] and (hidden or n["y"])]
        cx, cy = near or (self.box[0] + self.box[2] / 2, self.box[1] + self.box[3] / 2)
        return min(same, key=lambda n: abs(middle(n)[0] - cx) + abs(middle(n)[1] - cy), default=None)


def lines(look):
    """화면을 글로. 마디마다 (갈래, 이름)과 그 상태."""
    out = []
    for n in look["nodes"]:
        words = name(n)
        if n["r"] in TYPED:
            out.append((n["r"], n["p"] or n["l"] or "입력칸", n["v"], n["e"], n["c"]))
        elif words:
            out.append((n["r"], words, n["v"] if n["l"] else "", n["e"], n["c"]))
    return out


def headings(look):
    return [name(n) for n in look["nodes"] if n["r"] == "AXHeading" and name(n)]


class Change:
    """누르기 전과 뒤의 차이."""

    def __init__(self, before, after):
        a, b = lines(before), lines(after)
        words = lambda rows: Counter((r, w) for r, w, *_ in rows)
        was, now = words(a), words(b)
        self.gone = [w for (_, w), n in (was - now).items() for _ in range(n)]
        self.came = [w for (_, w), n in (now - was).items() for _ in range(n)]
        self.opened = [h for h in headings(after) if h not in headings(before)]
        self.closed = [h for h in headings(before) if h not in headings(after)]
        self.flips = self._flips(a, b)
        fresh = now - was
        # 펼친 하위 메뉴는 머리와 이름이 같은 줄을 아래에 둔다. 메뉴에서는 아래의 것이 새것이다
        order = after["nodes"][::-1] if after.get("is_menu") else after["nodes"]
        self.kids = [n for n in order if is_target(n) and n["y"] and self._take(fresh, (n["r"], name(n)))]
        self.place = sorted(set(map(plain, headings(after)))) if alike(before, after) < 0.5 else []
        focus = lambda look: next((name(n) or n["r"] for n in look["nodes"] if n["o"] and n["r"] in TYPED), None)
        self.focus = focus(after) if focus(after) != focus(before) else None
        moved = [
            abs(p["f"][0] - q["f"][0]) + abs(p["f"][2] - q["f"][2]) for p, q in zip(before["nodes"], after["nodes"]) if len(before["nodes"]) == len(after["nodes"])
        ]
        self.moved = max(moved, default=0) > 3
        self.windows = len(after.get("windows", [])) - len(before.get("windows", []))
        self.copied = after.get("copied") or None if after.get("copies") != before.get("copies") else None
        self.menu = [m["l"] for m in after.get("menu", [])]

    @staticmethod
    def _take(counter, key):
        if counter[key] > 0:
            counter[key] -= 1
            return True
        return False

    @staticmethod
    def _flips(a, b):
        """이름은 그대로인데 값, 고름, 켜짐이 달라진 것."""
        group = lambda rows: {k: [r[2:] for r in rows if r[:2] == k] for k in dict.fromkeys(r[:2] for r in rows)}
        was, now, out = group(a), group(b), []
        for key, states in was.items():
            if key in now and len(now[key]) == len(states):
                for (v, e, c), (v2, e2, c2) in zip(states, now[key]):
                    if v != v2:
                        out.append((key[1], v, v2))
                    if e != e2:
                        out.append((key[1], "꺼짐" if not e else "켜짐", "누를 수 있게 됨" if e2 else "누를 수 없게 됨"))
                    if c != c2:
                        out.append((key[1], "", "골라짐" if c2 else "고름이 풀림"))
        return out

    @property
    def is_nothing(self):
        return not (self.gone or self.came or self.flips or self.focus or self.moved or self.windows or self.copied is not None or self.menu)

    @property
    def is_only_focus(self):
        return not (self.gone or self.came or self.flips or self.moved or self.windows or self.copied is not None or self.menu)

    def print(self, under=()):
        """견주기 위한 지문."""
        words = lambda rows: self._words(w for w in rows if plain(w) not in under)
        return {
            "opened": sorted(plain(h) for h in self.opened),
            "came": words(self.came), "gone": words(self.gone),
            "flips": sorted({plain(f[0]) for f in self.flips}), "menu": self.menu, "copied": self.copied is not None,
        }

    @staticmethod
    def _words(rows):
        """글자판은 늦게 올라오기도 하고 이미 올라와 있기도 하다."""
        return sorted(plain(w) for w in rows if w != "글자판")

    def say(self):
        """사람이 읽는 한 줄."""
        out = []
        if self.menu:
            out.append(f"메뉴: {listed(self.menu)}")
        if self.windows > 0:
            out.append("창이 뜸")
        if self.opened:
            out.append(f"열림: {listed(self.opened, 3)}")
        kids = [name(n) or "(이름 없음)" for n in self.kids]
        if kids and not self.opened:
            out.append(f"새 단추: {listed(kids)}")
        rest = [w for w in self.came if w not in kids and w not in self.opened]
        if rest and not self.opened:
            out.append(f"새 글: {listed(rest, 3)}")
        lost = [w for w in self.gone if w not in self.came]
        if lost and not self.opened:
            out.append(f"사라짐: {listed(lost, 3)}")
        for what, was, now in self.flips[:3]:
            out.append(f"{short(what)}: {short(was)}→{short(now)}" if was else f"{short(what)}: {short(now)}")
        if self.focus:
            out.append(f"초점: {short(self.focus)}")
        if self.copied is not None:
            out.append(f"복사: {short(self.copied, 30)}")
        if self.moved and not out:
            out.append("자리가 옮겨짐")
        return " · ".join(out)


def alike(a, b):
    """두 화면이 같은 모습인가(숫자와 시각은 보지 않는다)."""
    left = Counter((r, plain(w), e) for r, w, _, e, _ in lines(a))
    right = Counter((r, plain(w), e) for r, w, _, e, _ in lines(b))
    whole = max(sum(left.values()), sum(right.values()), 1)
    return sum((left & right).values()) / whole


def listed(words, most=6):
    words = [short(w) for w in words]
    return ", ".join(words[:most]) + (f" 외 {len(words) - most}" if len(words) > most else "")


def short(words, most=24):
    words = " ".join(str(words).split())
    return words if len(words) <= most else words[: most - 1] + "…"
