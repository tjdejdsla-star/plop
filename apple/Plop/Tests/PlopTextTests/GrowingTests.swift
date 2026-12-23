import Foundation
import Testing

@testable import PlopText

/// 지어낸 보고서. 덩이의 갈래가 골고루 들어 있다.
let sample = """
# 이번 달 정리

**핵심만** 먼저 적어요. 지난달보다 `12%` 늘었고, [자세한 표](https://example.com/a?b=1)는 아래에 있어요.
줄을 바꿔 쓴 글도 그대로 보여요.

## 무엇을 했나

1. 첫째로 자료를 모았어요
   - 설문 **240명**
   - 만난 사람 12명
2. 둘째로 나눴어요

   딸린 문단이에요.
3. 셋째로 적었어요

- [x] 끝낸 일
- [ ] 남은 일

> 인용한 글이에요.
> 둘째 줄

> [!주의] 숫자는 어림이에요.

| 이름 | 지난달 | 이번 달 |
|:---|---:|---:|
| 방문 | 1,200 | 1,344 |
| 가입 | 80 | 91 |

```swift
struct Point {
    var x = 0

    var y = 0
}
```

```mermaid
flowchart LR
A[받기] --> B{나누기}
B -->|표| C[그리기]
```

$$ a^2 + b^2 = c^2 $$

---

![그림](https://example.com/p.png)

### 다음에 할 일
*기울임*과 ~~지운 글~~, https://example.com/page 를 봐요. 끝이에요.
"""

struct Growing {
    /// 어디서 잘라 건네도 다 온 뒤에는 한꺼번에 읽은 것과 같다.
    @Test(arguments: [1, 2, 3, 7, 40, 200]) func pieces_end_up_the_same_as_the_whole(size: Int) {
        let bytes = Array(sample.utf8)
        var r = Reader()
        for start in stride(from: 0, to: bytes.count, by: size) { r.append(Data(bytes[start..<min(start + size, bytes.count)])) }
        r.finish()
        let whole = Writing(sample)
        #expect(r.blocks == whole.blocks)
        #expect(r.parts == whole.parts)
        #expect(outline(r.blocks) == outline(whole.blocks))
    }

    /// 마지막 덩이 말고는 한번 보인 것이 바뀌지 않는다. 바뀌면 화면이 깜빡인다.
    @Test func earlier_blocks_never_change_while_growing() {
        var r = Reader(), before: [Block] = []
        for c in sample {
            r.append(String(c))
            #expect(r.blocks.map(\.id) == Array(0..<r.blocks.count))
            let settled = before.dropLast()
            #expect(Array(r.blocks.prefix(settled.count)) == Array(settled))
            before = r.blocks
        }
    }

    /// 쓰는 도중 어느 순간에도 표시가 글로 보이지 않는다.
    @Test func half_written_marks_never_show() {
        var r = Reader()
        for c in sample {
            r.append(String(c))
            for b in r.blocks {
                if case .code = b.body { continue }
                #expect(!b.plain.contains("**") && !b.plain.contains("](") && !b.plain.contains("```") && !b.plain.contains("|--") && !b.plain.contains("$$"), "\(b.plain)")
            }
        }
    }

    @Test func an_open_code_block_says_it_is_open() {
        var r = Reader()
        r.append("```js\nlet a")
        #expect(outline(r.blocks) == ["code js… let a"])
        r.append(" = 1\n``")
        #expect(outline(r.blocks) == ["code js… let a = 1"])
        r.append("`\n끝")
        #expect(outline(r.blocks) == ["code js let a = 1", "p 끝"])
    }

    @Test func a_late_address_reaches_an_early_name() {
        var r = Reader()
        r.append("[글][a]\n\n둘째\n\n")
        r.append("[a]: https://a.com")
        r.finish()
        #expect(outline(r.blocks) == ["p [글](https://a.com)", "p 둘째"])
    }

    @Test @MainActor func the_live_holder_reads_what_it_is_given() async {
        let live = Live()
        for piece in sample.split(separator: " ", omittingEmptySubsequences: false) { live.add(piece + " ") }
        live.finish()
        await live.settled()
        #expect(!live.isGrowing)
        #expect(outline(live.writing.blocks) == outline(Writing(sample.replacing(" ", with: " ") + " ").blocks))
        live.show("# 새로\n")
        live.show("# 새로\n글")
        await live.settled()
        #expect(outline(live.writing.blocks) == ["h1 새로", "p 글"])
    }
}

@Suite(.serialized) struct Hostile {
    /// 이 줄기가 실제로 일한 시간(ms). 다른 프로그램이 바쁠 때 기다린 시간은 넣지 않는다.
    private func time(_ work: () -> Void) -> Double {
        let start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        work()
        return Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start) / 1e6
    }

    /// 표시만 수만 개 늘어놓은 글. 길이가 네 배가 되면 시간도 네 배 언저리여야 한다(제곱이면 열여섯 배).
    @Test(arguments: [
        "*", "**a ", "_a", "`", "`a ", "``a` ", "[", "[a](", "[a](b", "![", "<", "<a ", "<!--", "$a", "$$", "\\(", "\\[\n", "~~a", "&#", "> ", ">", "- ", "  - a\n", "1. ", "|", "|a", "| a |\n", "a|b\n",
        "```\n", "~~~a\n", "#", "# a\n", "[a]: b\n", "[a][b]", "[^a]", "https://", "a@b.", "**[a](b)**", "[[a](b)](c)", "<details>\n", "***a** b*", "*a_b*c_", "\\", "&amp;", "    a\n", "\n>", "--\n", "a\n---\n",
        "가**나**", "==", "==a ", "가==", "(((", "<b>", "</b>", "x\u{0301}", "\u{0}", "\r", "\r\n", "\t", "👨‍👩‍👧",
    ]) func any_flood_of_marks_takes_linear_time(unit: String) {
        let small = String(repeating: unit, count: 12_000 / unit.utf8.count), large = String(repeating: small, count: 4)
        _ = Writing(small)
        // 바쁜 기계에서는 한쪽만 느린 코어에 걸리기도 한다. 가장 빨랐던 것끼리 견주고, 넘었을 때만 몇 번 더 잰다
        var a = Double.infinity, b = Double.infinity
        for turn in 0..<8 where turn < 2 || b >= max(a * 9, 60) {
            a = min(a, time { _ = Writing(small) })
            b = min(b, time { _ = Writing(large) })
        }
        #expect(b < max(a * 9, 60), "\(unit.debugDescription): \(a) ms → \(b) ms")
    }

    @Test func one_enormous_line_is_split_but_keeps_every_letter() {
        let text = String(repeating: "끝없이 이어지는 글입니다. ", count: 20_000)
        let w = Writing(text)
        #expect(w.blocks.count > 50)
        #expect(w.blocks.dropFirst().allSatisfy { $0.follows })
        #expect(w.blocks.map(\.plain).joined() == text.trimmed)
        #expect(w.parts.count > 50)
    }

    @Test func a_line_without_any_gap_is_split_between_letters() {
        let text = String(repeating: "가", count: 20_000)
        #expect(Writing(text).blocks.map(\.plain).joined() == text)
    }

    @Test func deep_nesting_stops_at_a_limit() {
        let list = (0..<200).map { String(repeating: "  ", count: $0) + "- \($0)" }.joined(separator: "\n")
        #expect(Writing(list).blocks.count == 200)
        #expect(Writing(list).blocks.allSatisfy { $0.depth <= 12 })
        #expect(Writing(String(repeating: ">", count: 5_000) + " 글").blocks.map(\.quote) == [4])
        #expect(!Writing("$$" + String(repeating: "{", count: 9_000) + "$$").blocks.contains { $0.plain.contains("{") })
    }

    @Test func broken_bytes_do_not_stop_the_reader() {
        var bytes = Data("# 제목\n**가".utf8)
        bytes.append(contentsOf: [0xFF, 0xC0, 0xE3, 0x80, 0x0A, 0xF0, 0x9F])
        #expect(Writing(bytes: bytes).blocks.count >= 2)
        for n in 0..<2_000 {
            var seed = UInt64(n) &* 0x9E37_79B9_7F4A_7C15
            let signs = Array("*_`[]()<>!#-|$\\~&\n> 1.:가a\"' =".unicodeScalars)
            var text = ""
            for _ in 0..<60 {
                seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
                text.unicodeScalars.append(signs[Int(seed >> 33) % signs.count])
            }
            var r = Reader()
            for c in text { r.append(String(c)) }
            r.finish()
            let same = r.blocks == Writing(text).blocks
            #expect(same, "\(text.debugDescription)\n\(outline(r.blocks))\n\(outline(Writing(text).blocks))")
        }
    }

    @Test func a_megabyte_is_read_quickly() {
        let long = String(repeating: sample + "\n\n", count: 1_048_576 / sample.utf8.count + 1)
        let whole = (0..<3).map { _ in time { _ = Writing(long) } }.min() ?? 0
        var r = Reader()
        r.append(long)
        let pieces = sample.split(separator: " ", omittingEmptySubsequences: false).map { String($0) + " " }
        var worst = 0.0
        let all = time { for i in 0..<500 { worst = max(worst, time { r.append(pieces[i % pieces.count]) }) } }
        var small = Reader()
        let short = time { for i in 0..<500 { small.append(pieces[i % pieces.count]) } }
        print("측정: 글 \(long.utf8.count) 바이트 한 번에 \(whole) ms, 그 뒤에 500번 붙이기 \(all) ms(가장 긴 것 \(worst)), 빈 글에 500번 \(short) ms, 덩이 \(r.blocks.count)")
        #expect(whole < 2_000)
        #expect(all < 5_000)
    }
}
