import PlopData
import Testing

@testable import PlopText

/// 덩이를 한 줄 글로 줄여 적는다. 시험이 모양까지 한눈에 읽히게.
func outline(_ blocks: [Block]) -> [String] {
    blocks.map { b in
        let pad = String(repeating: "›", count: b.quote) + String(repeating: " ", count: b.depth)
        let text = switch b.body {
        case .heading(let h): "h\(h.level)\(h.folds ? "+" : "") \(shown(h.text))"
        case .paragraph(let t): "p \(shown(t))"
        case .item(.dot, let t): "• \(shown(t))"
        case .item(.number(let n), let t): "\(n). \(shown(t))"
        case .item(.check(let on), let t): "[\(on ? "x" : " ")] \(shown(t))"
        case .callout(let c): "\(c.kind.rawValue): \(shown(c.text))"
        case .code(let c): "code \(c.language ?? "-")\(c.open ? "…" : "") \(c.text)"
        case .table(let t): "table \(t.head.map { $0.map(shown).joined(separator: "|") } ?? "-") / " + t.rows.map { $0.map(shown).joined(separator: "|") }.joined(separator: " / ")
        case .picture(let p): "picture \(p.source) \(p.alt)"
        case .rule: "rule"
        case .steps(let s): "steps " + s.map { $0.title.plain + ($0.more.map { "(\($0.plain))" } ?? "") + $0.branches.map { "+" + $0.title.plain }.joined() }.joined(separator: " > ")
        case .chart(let c): "chart \(c.spoken.replacing("\n", with: " / "))"
        case .math(let s): "math \(s)"
        }
        return pad + text
    }
}

/// 꾸밈을 표시로 되돌려 적는다: <b>, <i>, <s>, <c>(코드), <m>(수식), [글](주소)
func shown(_ t: Inline) -> String {
    t.pieces.map { p in
        var s = p.text
        for (style, name) in [(Piece.Style.code, "c"), (.math, "m"), (.strike, "s"), (.italic, "i"), (.bold, "b"), (.raised, "^"), (.marked, "h")] where p.style.contains(style) { s = "<\(name)>\(s)</\(name)>" }
        return p.link.map { "[\(s)](\($0))" } ?? s
    }.joined()
}

func read(_ text: String) -> [String] { outline(Writing(text).blocks) }
func line(_ text: String) -> String { shown(InlineReader.read(text)) }

struct BlockReading {
    @Test func headings_paragraphs_and_rules() {
        #expect(read("# 큰 제목\n## 둘째 ##\n글 한 줄\n둘째 줄\n\n---\n\n다음 글") == ["h1 큰 제목", "h2 둘째", "p 글 한 줄\n둘째 줄", "rule", "p 다음 글"])
        #expect(read("##제목\n#태그는 글") == ["h2 제목", "p #태그는 글"])
        #expect(read("제목\n===\n글") == ["h1 제목", "p 글"])
        #expect(read("**굵은 한 줄**\n\n글 **일부**") == ["h4 굵은 한 줄", "p 글 <b>일부</b>"])
    }

    @Test func lists_keep_depth_numbers_and_checks() {
        #expect(read("- 하나\n  - 둘\n    - 셋\n- 넷") == [" • 하나", "  • 둘", "   • 셋", " • 넷"])
        #expect(read("1. 가\n1. 나\n1. 다") == [" 1. 가", " 2. 나", " 3. 다"])
        #expect(read("1. 가\n- 딸린 것\n2. 나") == [" 1. 가", "  • 딸린 것", " 2. 나"])
        #expect(read("1. 가\n   - 딸린 것\n- 새 목록") == [" 1. 가", "  • 딸린 것", " • 새 목록"])
        #expect(read("- [ ] 할 일\n- [x] 한 일") == [" [ ] 할 일", " [x] 한 일"])
        #expect(read("3) 셋\n4) 넷") == [" 3. 셋", " 4. 넷"])
        #expect(read("• 점\n· 가운데") == [" • 점", " • 가운데"])
    }

    @Test func text_under_an_item_stays_with_the_item() {
        #expect(read("1. 가\n\n   딸린 글\n\n   ```sh\n   ls\n   ```\n2. 나") == [" 1. 가", " p 딸린 글", " code sh ls", " 2. 나"])
        #expect(read("- 가\n  이어진 글\n\n목록 밖") == [" • 가\n이어진 글", "p 목록 밖"])
    }

    @Test func a_date_is_not_a_list() {
        #expect(read("2026. 12. 3. 에 만났어요") == ["p 2026. 12. 3. 에 만났어요"])
        #expect(read("-5 도") == ["p -5 도"])
    }

    @Test func quotes_and_callouts() {
        #expect(read("> 인용\n> 둘째\n\n글") == ["›p 인용\n둘째", "p 글"])
        #expect(read("> [!주의] 조심해요\n> 둘째") == ["warn: 조심해요\n둘째"])
        #expect(read("> 겉\n>> 속") == ["›p 겉", "››p 속"])
    }

    @Test func code_fences() {
        #expect(read("```swift\nlet a = 1\n\nlet b = 2\n```\n글") == ["code swift let a = 1\n\nlet b = 2", "p 글"])
        #expect(read("~~~\na\n~~~") == ["code - a"])
        #expect(read("```\n닫지 않은 코드\n# 제목 아님") == ["code - 닫지 않은 코드\n# 제목 아님"])
        #expect(read("````md\n```js\n1\n```\n````") == ["code md ```js\n1\n```"])
        #expect(read("글\n\n    네 칸\n      여섯 칸\n\n글") == ["p 글", "code - 네 칸\n  여섯 칸", "p 글"])
    }

    @Test func tables() {
        #expect(read("| 이름 | 값 |\n|---|---:|\n| 가 | 1 |\n| 나 | `a|b` |") == ["table 이름|값 / 가|1 / 나|<c>a|b</c>"])
        #expect(read("이름 | 값\n--- | ---\n가 | 1\n\n글") == ["table 이름|값 / 가|1", "p 글"])
        #expect(read("| 가 | 1 |\n| 나 | 2 |") == ["table - / 가|1 / 나|2"])
        #expect(read("| 가 | 나 |\n|---|---|\n| - | - |\n| 1 |") == ["table 가|나 / -|- / 1|"])
        guard case .table(let t) = Writing("| a | b | c |\n|:--|:-:|--:|\n| 1 | 2 | 3 |").blocks[0].body else { Issue.record("표가 아니다"); return }
        #expect(t.align == [.leading, .center, .trailing])
        #expect(read("절댓값 |x| 는 3 보다 작다") == ["p 절댓값 |x| 는 3 보다 작다"])
    }

    @Test func pictures_stand_on_their_own() {
        #expect(read("앞 글 ![그림 설명](a/b c.png) 뒷글") == ["p 앞 글  뒷글", "picture a/b c.png 그림 설명"])
        #expect(read("[![배지](b.png)](https://a.com)") == ["picture b.png 배지"])
        #expect(read("<img src=\"x.png\" alt=\"설명\">") == ["picture x.png 설명"])
    }

    @Test func asides_fold_until_the_next_heading() {
        let w = Writing("## 결과\n글\n## 기술 메모\n속 글\n- 속 항목\n## 다음\n글")
        #expect(outline(w.blocks) == ["h2 결과", "p 글", "h2+ 기술 메모", "p 속 글", " • 속 항목", "h2 다음", "p 글"])
        #expect(w.blocks.map(\.under) == [nil, nil, nil, 2, 2, nil, nil])
        let d = Writing("<details>\n<summary>더 보기</summary>\n\n속\n\n</details>\n\n밖")
        #expect(outline(d.blocks) == ["h4+ 더 보기", "p 속", "p 밖"])
        #expect(d.blocks.map(\.under) == [nil, 0, nil])
    }

    @Test func math_reads_as_plain_words() {
        #expect(read("$$\n\\frac{a+b}{2} \\times x^2\n$$") == ["math (a+b)/2 × x²"])
        #expect(read("$$a^2$$ 이 답이다\n\n$$\nb_1\n$$ 끝") == ["p <m>a²</m> 이 답이다", "math b₁", "p 끝"])
        #expect(line("넓이는 $\\pi r^2$ 예요. $5 와 $10") == "넓이는 <m>π r²</m> 예요. $5 와 $10")
    }

    @Test func steps_from_a_flow_fence() {
        #expect(read("```flow\n1. 받기: 글을 읽어요 -> 나누기\n  - 표\n  - 코드\n-> 그리기\n```") == ["steps 받기(글을 읽어요) > 나누기+표+코드 > 그리기"])
        #expect(read("```flow\n그냥 글\n```") == ["code - 그냥 글"])
    }

    @Test func front_matter_comments_and_link_tables_are_not_text() {
        #expect(read("---\ntitle: 글\ntags: [a]\n---\n# 제목") == ["h1 제목"])
        #expect(read("앞\n<!-- 숨은\n말 -->\n뒤") == ["p 앞", "p 뒤"] || read("앞\n<!-- 숨은\n말 -->\n뒤") == ["p 앞\n뒤"])
        #expect(read("[글][a] 와 [b]\n\n[a]: https://a.com \"설명\"\n[b]: https://b.com") == ["p [글](https://a.com) 와 [b](https://b.com)"])
    }

    @Test func windows_line_endings_leave_nothing_behind() {
        #expect(read("# 제목\r\n\r\n- 하나\r\n- 둘\r\n\r\n```\r\na\r\nb\r\n```\r\n") == ["h1 제목", " • 하나", " • 둘", "code - a\nb"])
    }
}

struct InlineReading {
    @Test func emphasis_next_to_korean_particles() {
        #expect(line("**값(원)**은 *기울임*과 ~~취소~~") == "<b>값(원)</b>은 <i>기울임</i>과 <s>취소</s>")
        #expect(line("***둘 다***") == "<b><i>둘 다</i></b>")
        #expect(line("** 띄어 쓴 굵게 **는") == "<b> 띄어 쓴 굵게 </b>는" || line("** 띄어 쓴 굵게 **는") == "<b>띄어 쓴 굵게</b>는")
    }

    @Test func highlighter_marks_are_not_comparisons() {
        #expect(InlineReader.read("값은 ==91==이에요").pieces == [Piece("값은 "), Piece("91", .marked), Piece("이에요")])
        for plain in ["a == b", "x==y==z", "값==3", "a === b", "if (a ==", "=="] { #expect(line(plain) == plain) }
    }

    @Test func symbols_that_are_not_marks_stay() {
        #expect(line("2 * 3 * 4, 2**3, snake_case_name, __init__.py") == "2 * 3 * 4, 2**3, snake_case_name, __init__.py")
        #expect(line("3~5개, 10~20원") == "3~5개, 10~20원")
        #expect(line("\\*별\\* 그대로") == "*별* 그대로")
    }

    @Test func unclosed_marks_do_not_show() {
        #expect(line("**닫지 않은 굵게") == "닫지 않은 굵게")
        #expect(line("`닫지 않은 코드") == "닫지 않은 코드")
    }

    @Test func code_spans() {
        #expect(line("`a*b*c` 와 ``x`y``") == "<c>a*b*c</c> 와 <c>x`y</c>")
    }

    @Test func links_and_bare_addresses() {
        #expect(line("[이름](https://a.com/b) 끝") == "[이름](https://a.com/b) 끝")
        #expect(line("https://example.com/path를 보세요.") == "[https://example.com/path](https://example.com/path)를 보세요.")
        #expect(line("(https://a.com/b_(c))") == "([https://a.com/b_(c)](https://a.com/b_(c)))")
        #expect(line("mail@example.com 으로") == "[mail@example.com](mailto:mail@example.com) 으로")
        #expect(line("<https://a.com>") == "[https://a.com](https://a.com)")
        #expect(line("**[굵은 링크](https://a.com)**") == "[<b>굵은 링크</b>](https://a.com)")
    }

    @Test func tags_and_entities() {
        #expect(line("H<sub>2</sub>O &amp; <b>굵게</b><br>둘째 &lt;T&gt;") == "H2O & <b>굵게</b>\n둘째 <T>")
        #expect(line("Array<Int> 와 a < b") == "Array<Int> 와 a < b")
        #expect(line("각주[^1]") == "각주<^>1</^>")
    }
}

struct ServedReading {
    @Test func blocks_from_the_server_become_the_same_types() {
        let w = Writing(served: [
            "title": "보고서",
            "blocks": [
                ["t": "h", "level": 2, "text": "결과"],
                ["t": "p", "text": "**굵게** `코드` [이름](https://a.com)"],
                ["t": "li", "text": "첫째", "depth": 0, "n": 1], ["t": "li", "text": "안쪽", "depth": 1],
                ["t": "callout", "kind": "warn", "label": "주의", "text": "조심"],
                ["t": "table", "head": true, "rows": [["가", "나"], ["1", "2"]]],
                ["t": "code", "text": "ls", "lang": "sh"], ["t": "img", "url": "/f/1.png", "alt": "그림"],
                ["t": "flow", "steps": [["title": "받기", "sub": "읽어요"], ["title": "그리기", "branch": [["title": "표"]]]], "text": ""],
                ["t": "h", "level": 2, "text": "기술 메모", "fold": true], ["t": "p", "text": "속", "in_fold": true], ["t": "새것", "text": "모르는 갈래"],
            ],
        ])
        #expect(w.title == "보고서")
        #expect(outline(w.blocks) == [
            "h2 결과", "p <b>굵게</b> <c>코드</c> [이름](https://a.com)", " 1. 첫째", "  • 안쪽", "warn: 조심", "table 가|나 / 1|2", "code sh ls", "picture /f/1.png 그림",
            "steps 받기(읽어요) > 그리기+표", "h2+ 기술 메모", "p 속", "p 모르는 갈래",
        ])
        #expect(w.blocks.map(\.id) == Array(0..<12))
        #expect(w.blocks[10].under == 9 && w.blocks[11].under == nil)
    }

    @Test func broken_blocks_are_skipped() {
        #expect(Writing(served: ["blocks": [nil, 3, ["t": "p"], ["t": "table", "rows": []], ["t": "p", "text": "남은 글"]]]).blocks.count == 1)
        #expect(Writing(served: nil).isEmpty)
    }
}
