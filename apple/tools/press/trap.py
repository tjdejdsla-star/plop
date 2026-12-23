"""함정마다 도구가 해야 할 말. 하나라도 놓치거나 멀쩡한 것을 탓하면 도구가 틀린 것이다."""

# 멀쩡한 것은 빈 글
MUST = {
    "하나 더하기": "", "켜고 끄기": "", "할 말": "", "작은 메뉴": "", "할 말 › 할 말": "", "할 말 › 보내기": "",
    "작은 메뉴 › 메뉴의 좋은 줄": "", "작은 메뉴 › 메뉴의 나쁜 줄": "아무 일도 없음", "작은 메뉴 › 메뉴의 지우기": "",
    "작은 메뉴 › 메뉴의 지우기 › 정말 지우기": "", "그냥 글을 누르면 셈": "",
    "아무 일도 안 하는 단추": "아무 일도 없음", "한 번만 되는 단추": "처음 한 번만 됨", "세 번째에 안 되는 단추": "될 때도 있고 안 될 때도 있음",
    "앱이 죽는 단추": "앱이 죽음", "오래 멈추는 단추": "초 멈춤", "(이름 없음)": "이름이 없음",
    "보이지 않는 것에 덮인 단추": "가려졌거나", "반만 덮인 단추": "왼쪽 끝이 눌리지 않음", "빈 곳이 안 눌리는 줄, 끝": "가운데, 오른쪽 끝이 눌리지 않음",
    "굴려야 보이는 단추": "", "굴려야 보이는 나쁜 단추": "아무 일도 없음", "글쇠로도 되는 단추": "", "글쇠로도 되는 단추 ⌘K": "",
    "둘레를 여백으로 넓힌 단추": "", "길게 누르면 하위 메뉴가 나오는 글": "", "길게 누르면 하위 메뉴가 나오는 글 › 옮기기 › 옮기기": "", "길게 누르면 하위 메뉴가 나오는 글 › 옮기기 › 나쁜 곳": "아무 일도 없음",
}
ONLY_MAC = {"둘레를 모양으로 넓힌 단추": "왼쪽 끝, 오른쪽 끝이 눌리지 않음", "오른쪽 단추 메뉴": "", "오른쪽 단추 메뉴 › 고정": "", "오른쪽 단추 메뉴 › 나쁜 메뉴 줄": "아무 일도 없음"}
ONLY_PHONE = {"두 번 누르면 셈": "", "보이지 않는 것에 덮인 단추": "아무 일도 없음", "오른쪽 단추 메뉴": "", "오른쪽 단추 메뉴 › 고정": "", "오른쪽 단추 메뉴 › 나쁜 메뉴 줄": "아무 일도 없음"}


def check(rows, kind):
    want = {**MUST, **(ONLY_MAC if kind == "mac" else ONLY_PHONE)}
    if kind == "phone":
        want.pop("글쇠로도 되는 단추 ⌘K")
    said = {}
    for r in rows:
        said.setdefault(" ".join(r["target"].title.split()), []).extend(r["bad"] or [""])
    wrong = 0
    for title, must in want.items():
        got = said.get(title)
        is_right = got is not None and (any(must in g for g in got) if must else not any(got))
        wrong += not is_right
        print(("  맞음 " if is_right else "✘ 틀림 ") + f"{title}: {'눌러 보지 못함' if got is None else ', '.join(g or '멀쩡함' for g in got)}" + ("" if is_right else f"  (와야 할 말: {must or '멀쩡함'})"))
    for title in said:
        if title not in want:
            print(f"  더 누른 것 {title}: {', '.join(g or '멀쩡함' for g in said[title])}")
    print(f"함정 {len(want)}개 가운데 {len(want) - wrong}개를 맞게 말함")
    return 1 if wrong else 0
