"""누른 것을 사람이 읽는 표로 남긴다."""
import json
import os
from pathlib import Path

from work import long_stall


def cell(words):
    return str(words).replace("|", "/").replace("\n", " ")


def result(once, first, is_fine):
    """한 번의 칸. 첫 번째와 같은 일이면 됨, 다르면 무슨 일이었는지."""
    if once.trouble:
        return once.trouble
    if not once.works:
        return "그대로" if is_fine else "아무 일도 없음"
    if once is first or once.print() == first.print():
        return "됨"
    return once.say()


def write(place, rows, skipped, out, took, aside=()):
    """화면 하나의 표. 이상한 것이 있으면 참."""
    rows = sorted(rows, key=lambda r: (r["target"].title, r["target"].kind))
    bad = [r for r in rows if r["bad"]]
    name = place.replace("/", "-").replace("?", "-")
    lines = [f"# {place}", "", f"{len(rows)}개를 눌러 봄. 이상한 것 {len(bad)}개. {took:.0f}초(컴퓨터의 부하 {os.getloadavg()[0]:.0f}).", "", f"![처음 모습]({name}/00.jpg)", ""]
    if long_stall(out.name) > 600:
        lines += [f"컴퓨터가 바빠서 {long_stall(out.name) / 1000:.1f}초보다 짧은 멈춤은 앱의 탓인지 알 수 없어 적지 않았다.", ""]
    if bad:
        lines += ["## 이상한 것", "", *(line(r, name) for r in bad), ""]
    if aside:
        lines += ["## 화면이 스스로 읽다가 거절당한 것", "", *(f"- {a}" for a in sorted(aside)), ""]
    lines += ["## 모두", "", "| 단추 | 누르면 | 1회 | 2회 | 3회 |", "|---|---|---|---|---|"]
    for r in rows:
        tries = r["tries"]
        first = next((t for t in tries if t.works), tries[0]) if tries else None
        cells = [result(t, first, not r["bad"]) for t in tries] + [""] * (3 - len(tries))
        lines.append("| " + " | ".join(cell(c) for c in [f"{r['target'].kind} **{r['target'].title}**", said(r, first), *cells]) + " |")
    if skipped:
        lines += ["", "## 눌러 보지 않은 것", "", *(f"- {s}" for s in skipped)]
    (out / f"{name}.md").write_text("\n".join(lines) + "\n")
    told = [{"title": r["target"].title, "kind": r["target"].kind, "box": r["target"].box, "bad": r["bad"], "say": [t.say() for t in r["tries"]]} for r in rows]
    (out / f"{name}.json").write_text(json.dumps({"place": place, "count": len(rows), "rows": told}, ensure_ascii=False, indent=1))
    return bool(bad)


def said(r, first):
    if not first:
        return ""
    if first.trouble or first.works or r["bad"]:
        return first.say()
    return "이미 골라져 있어 그대로" if r["target"].is_chosen else "달라지는 것 없음"


def line(r, name):
    seen = f" ([사진]({name}/{r['picture']}))" if r.get("picture") else ""
    return f"- {r['target'].kind} **{cell(r['target'].title)}**: {'. '.join(r['bad'])}{seen}"


def summary(out):
    """지금까지 눌러 본 화면들의 이상한 것만 모은다."""
    lines = ["# 이상한 것만", ""]
    for file in sorted(Path(out).glob("*.json")):
        told = json.loads(file.read_text())
        bad = [r for r in told["rows"] if r["bad"]]
        lines += [f"## {told['place']} ({told['count']}개 가운데 {len(bad)}개)", ""]
        lines += [f"- {r['kind']} **{cell(r['title'])}**: {'. '.join(r['bad'])}" for r in bad] + [""]
    (Path(out) / "나쁨.md").write_text("\n".join(lines))
