#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""출력 양식·비주얼 UI 개선(plop-483) 시험. 임시 DB·메모리로만 돈다.
python3 tests/output_ui_483_test.py"""
import os, sys, tempfile, types
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HUB = os.environ.get("HUB_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HUB)
import readable as R
import store as S
import dispatch as D

ok = 0


def check(name, cond, got=None):
    global ok
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or got is None else "  ← %r" % (got,)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok += 1


# ---- 1. doc_blocks: 표·흐름도(분기 포함)·강조 카드·언어별 코드 카드·인라인 강조
md = """# 로컬 AI 구동 가이드

가장 많이 쓰는 **4비트(`Q4_K_M`)** 기준 최소 **24GB**, 권장 **32GB** 이상이에요.

| 양자화 수준 | 모델 크기 | 최소 RAM |
| --- | --- | --- |
| **Q4_K_M** | 약 21GB | 24GB |
| **Q6_K** | 약 29GB | 32GB |

## ① 실행 흐름

```flow
모델 선택: Q4_K_M 기준 -> 웹 UI 실행: 브라우저 접속
  - BGM용 | ACE-Step 1.5
  - 효과음용 | Stable Audio Open
-> 결과 저장: .wav 출력
```

> [!핵심] 메모리 24GB 환경에서는 `Q4_K_M` 모델이 가장 안정적이에요.

> [!주의] 내부 설정 `secret.key` 와 `server.py` 는 외부에 공유하지 마세요.

## ② 프롬프트 예시

```text
카드 팩 개봉 시뮬레이터를 만들어 줘.
1. 대기: 중앙에 은박 카드팩 배치
```
"""

blocks = R.doc_blocks(md)
kinds = [b["t"] for b in blocks]
check("블록 종류 차례", kinds == ["h", "p", "table", "h", "flow", "callout", "callout", "h", "code"], kinds)
check("문단 굵게·인라인 코드 유지", "**4비트(`Q4_K_M`)**" in blocks[1]["text"], blocks[1]["text"])
check("표 첫 열 굵게 유지", blocks[2]["head"] is True and blocks[2]["rows"][1][0] == "**Q4_K_M**", blocks[2])
fl = blocks[4]
check("흐름도 단계·분기 파싱", len(fl["steps"]) == 3 and len(fl["steps"][1].get("branch") or []) == 2 and "→" in fl["text"], fl)
co1, co2 = blocks[5], blocks[6]
check("핵심 강조 카드", co1["kind"] == "key" and co1["label"] == "핵심" and "`Q4_K_M`" in co1["text"], co1)
check("주의 카드에서 파일 이름 숨김", co2["kind"] == "warn" and "server.py" not in co2["text"] and "secret.key" not in co2["text"], co2)
cd = blocks[8]
check("코드 블록 언어 유지", cd.get("lang") == "text" and "카드 팩" in cd["text"], cd)

# ---- 2. doc_html: 비주얼 UI 요소 + XSS 안전성
html_page = R.doc_html("로컬 AI 구동 가이드", blocks)
check("HTML 표 래퍼", '<div class="tbl-wrap">' in html_page and "<thead>" in html_page)
check("HTML 흐름도 카드", 'class="flow-card"' in html_page and 'class="flow-br"' in html_page)
check("HTML 강조 카드", 'class="callout co-key"' in html_page and 'class="co-tag">핵심<' in html_page)
check("HTML 코드 카드·복사 단추", 'class="code-card"' in html_page and "Plaintext" in html_page and 'class="copy-btn"' in html_page)
check("HTML 인라인 코드·굵게", '<code class="ic">Q4_K_M</code>' in html_page and "<strong>24GB</strong>" in html_page)

xss_blocks = R.doc_blocks("테스트 <script>alert(1)</script> [링크](javascript:alert(1)) [안전](https://example.com)")
xss_html = R.doc_html("보안", xss_blocks)
check("XSS 차단 및 https 링크만 허용", "<script>" not in xss_html and "javascript:" not in xss_html and 'href="https://example.com"' in xss_html, xss_html[-400:])

# ---- 3. 대화(talk)에서 평문 text 호환성 유지 + rich·blocks 동시 제공
tmp = tempfile.mkdtemp(prefix="hub483-")
st = S.Store(os.path.join(tmp, "hub.db"))
D.ensure(st)
st.add_talk("me", "로컬 사양 표로 알려 줘")
tid_msg = st.add_talk("hub", "| 수준 | RAM |\n|---|---|\n| **Q4** | 24GB |\n\n```flow\n설치 -> 실행\n```")
st.add_talk("me", "고마워")
tid_plain = st.add_talk("hub", "도움이 되어 기뻐요.")

items = st.talk_list()
R.decorate_talk(st, items)
by_id = {x["id"]: x for x in items}
check("표 포함 답: text 는 평문 호환 유지", by_id[tid_msg]["text"].startswith("수준 · RAM"), by_id[tid_msg]["text"])
check("표 포함 답: rich 마크다운 포함", "| 수준 | RAM |" in (by_id[tid_msg].get("rich") or ""), by_id[tid_msg].get("rich"))
check("표 포함 답: blocks 에 table·flow 포함", [b["t"] for b in by_id[tid_msg].get("blocks") or []] == ["table", "flow"], by_id[tid_msg].get("blocks"))
check("단순 평문 답: 불필요한 rich·blocks 없음", "rich" not in by_id[tid_plain] and "blocks" not in by_id[tid_plain], by_id[tid_plain])

# ---- 4. 프롬프트 지시문 반영 확인
for fn, kw in (("prompts/talk.md", "```flow"), ("prompts/quick.md", "마크다운 표"), ("prompts/work.md", "output-ui-483")):
    body = open(os.path.join(HUB, fn), encoding="utf-8").read()
    check("지시문 반영: " + fn, kw in body)

print("output-ui-483: %d개 모두 통과" % ok)
