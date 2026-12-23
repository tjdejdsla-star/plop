"""누른 것을 사람이 읽는 표로 남긴다."""
import json
import os
import time
from pathlib import Path

from work import Worker, long_stall


def cell(words):
    return str(words).replace("|", "/").replace("\n", " ")


def result(once, first, is_fine):
    """한 번의 칸. 첫 번째와 같은 일이면 됨, 다르면 무슨 일이었는지."""
    if once.trouble:
        return once.trouble
    if not once.works:
        return "그대로" if is_fine else "아무 일도 없음"
    if once is first or once.print() == first.print() or once.look and first.look and Worker.is_one_place([first, once]):
        return "됨"
    return once.say()


def tell(row):
    """누른 것 하나를 글로만. 다음에 이어서 누를 때 다시 읽는다."""
    target, tries = row["target"], row["tries"]
    first = next((t for t in tries if t.works), tries[0]) if tries else None
    return {
        "title": target.title, "kind": target.kind, "box": target.box, "bad": row["bad"], "say": [t.say() for t in tries],
        "did": said(row, first), "cells": [result(t, first, not row["bad"]) for t in tries], "picture": row.get("picture"), "at": time.strftime("%H:%M"),
    }


def read(place, out):
    """앞에 누른 것들."""
    file = out / f"{name_of(place)}.json"
    blank = {"cells": [], "did": "", "picture": None, "at": ""}  # 옛 표에는 없던 것
    return [blank | row for row in json.loads(file.read_text())["rows"]] if file.exists() else []


def twin(row, rows):
    """같은 단추. 이름이 같은 것이 여럿이면 자리가 가장 가까운 것."""
    same = [r for r in rows if (r["kind"], r["title"]) == (row["kind"], row["title"])]
    far = lambda r: abs(r["box"][0] - row["box"][0]) + abs(r["box"][1] - row["box"][1])
    return min(same, key=far, default=None)


def join(old, new):
    """다시 누른 것은 새것으로 바꾸고 나머지는 둔다."""
    left = list(old)
    for row in new:
        was = twin(row, left)
        if was:
            left.remove(was)
    return left + new


def name_of(place):
    return place.replace("/", "-").replace("?", "-")


def write(place, rows, skipped, out, took, aside=(), old=()):
    """화면 하나의 표. 이상한 것이 있으면 참."""
    rows = sorted(join(old, [tell(r) for r in rows]), key=lambda r: (r["title"], r["kind"]))
    bad = [r for r in rows if r["bad"]]
    name = name_of(place)
    lines = [f"# {place}", "", f"{len(rows)}개를 눌러 봄. 이상한 것 {len(bad)}개. {took:.0f}초(컴퓨터의 부하 {os.getloadavg()[0]:.0f}).", "", f"![처음 모습]({name}/00.jpg)", ""]
    if long_stall(out.name) > 600:
        lines += [f"컴퓨터가 바빠서 {long_stall(out.name) / 1000:.1f}초보다 짧은 멈춤은 앱의 탓인지 알 수 없어 적지 않았다.", ""]
    if bad:
        lines += ["## 이상한 것", "", *(line(r, name) for r in bad), ""]
    if aside:
        lines += ["## 화면이 스스로 읽다가 거절당한 것", "", *(f"- {a}" for a in sorted(aside)), ""]
    lines += ["## 모두", "", "| 단추 | 누르면 | 1회 | 2회 | 3회 |", "|---|---|---|---|---|"]
    for r in rows:
        cells = r["cells"] + [""] * (3 - len(r["cells"]))
        lines.append("| " + " | ".join(cell(c) for c in [f"{r['kind']} **{r['title']}**", r["did"], *cells]) + " |")
    if skipped:
        lines += ["", "## 눌러 보지 않은 것", "", *(f"- {s}" for s in skipped)]
    (out / f"{name}.md").write_text("\n".join(lines) + "\n")
    (out / f"{name}.json").write_text(json.dumps({"place": place, "count": len(rows), "rows": rows}, ensure_ascii=False, indent=1))
    return bool(bad)


def said(r, first):
    if not first:
        return ""
    if first.trouble or first.works or r["bad"]:
        return first.say()
    return "이미 골라져 있어 그대로" if r["target"].is_chosen else "달라지는 것 없음"


def line(r, name):
    seen = f" ([사진]({name}/{r['picture']}))" if r.get("picture") else ""
    return f"- {r['kind']} **{cell(r['title'])}**: {'. '.join(r['bad'])}{seen}"


def summary(out):
    """지금까지 눌러 본 화면들의 이상한 것만 모은다."""
    lines = ["# 이상한 것만", ""]
    for file in sorted(Path(out).glob("*.json")):
        told = json.loads(file.read_text())
        bad = [r for r in told["rows"] if r["bad"]]
        lines += [f"## {told['place']} ({told['count']}개 가운데 {len(bad)}개)", ""]
        lines += [f"- {r['kind']} **{cell(r['title'])}**: {'. '.join(r['bad'])}" for r in bad] + [""]
    (Path(out) / "나쁨.md").write_text("\n".join(lines))
