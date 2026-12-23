import Foundation
import SwiftUI
import Testing

@testable import PlopText

@MainActor struct TablePlanning {
    private func plan(_ text: String, _ room: CGFloat, flat: Bool = false) throws -> TablePlan {
        guard case .table(let t) = try #require(Writing(text).blocks.first).body else { throw NotATable() }
        return TablePlan(t, room: room, setting: Setting(.plain, flat: flat))
    }
    private struct NotATable: Error {}

    private let small = "| 요일 | 지난달 | 이번 달 |\n|---|---|---|\n| 화 | 128 | 1,143 |\n| 수 | 97 | 64 |"
    private let wordy = "| 방법 | 좋은 점 | 아쉬운 점 |\n|---|---|---|\n| 늘리기 | 이미 해 본 일이라 준비가 쉽고 단골이 좋아해요 | 자리가 스무 개뿐이라 더 많이 올 수는 없어요 |"
    private let wide = "| 지점 | 1월 | 2월 | 3월 | 4월 | 5월 | 6월 | 7월 | 8월 | 9월 |\n|---|---|---|---|---|---|---|---|---|---|\n| 언덕길 책방 | 1,204 | 1,204 | 1,204 | 1,204 | 1,204 | 1,204 | 1,204 | 1,204 | 1,204 |"

    @Test func numbers_line_up_on_the_right_without_being_told() throws {
        #expect(try plan(small, 700).align == [.leading, .trailing, .trailing])
        #expect(TablePlan.isNumeric(["12%", "-0.4", "240명", "₩3,000", "3.2 MB", "—"]))
        #expect(!TablePlan.isNumeric(["2026-12-03", "1.2.3", "3월에"]) && !TablePlan.isNumeric([]))
    }

    @Test func a_table_never_grows_past_its_room() throws {
        for room in [350.0, 420, 696, 760] {
            for text in [small, wordy] {
                let p = try plan(text, room)
                #expect(p.shape == .cards || p.total <= room, "\(room)")
            }
        }
    }

    @Test func the_shape_follows_the_room() throws {
        #expect(try plan(small, 350).shape == .fit)
        #expect(try plan(wordy, 350).shape == .cards)
        #expect(try plan(wordy, 696).shape == .fit)
        #expect(try plan(wide, 350).shape == .wide)
        #expect(try plan(wide, 350, flat: true).shape == .cards)
    }
}

@MainActor struct ChartReading {
    @Test func a_flowchart_keeps_shapes_labels_and_chains() throws {
        let c = try #require(Chart.read("flowchart LR\n A[시작] --> B{고르기}\n B -->|예| C & D\n B -- 아니오 --> E((끝))\n subgraph 묶음\n C -.-> F[(자료)]\n end\n style A fill:#fff"))
        guard case .flow(let f) = c else { Issue.record("흐름이 아니다"); return }
        #expect(f.across && f.nodes.map(\.text) == ["시작", "고르기", "C", "D", "끝", "자료"])
        #expect(f.edges.map(\.label) == [nil, "예", "예", "아니오", nil])
        #expect(f.nodes[1].shape == .diamond && f.nodes[4].shape == .circle && f.edges[4].stroke == .dotted)
        #expect(f.groups == ["묶음"] && f.nodes[5].group == 0)
    }

    @Test func a_sequence_keeps_who_said_what() throws {
        let c = try #require(Chart.read("sequenceDiagram\n participant A as 손님\n A->>+B: 있나요?\n B-->>-A: 네\n Note over A,B: 메모\n loop 날마다\n A->>A: 읽기\n end"))
        #expect(c.spoken == "손님 → B: 있나요?\nB → 손님: 네\n메모\n되풀이 · 날마다\n손님 → 손님: 읽기")
    }

    @Test func anything_unknown_stays_as_text() {
        #expect(Chart.read("pie\n \"가\" : 3") == nil)
        #expect(Chart.read("flowchart LR\n A[닫지 않음 --> B") == nil)
        #expect(outline(Writing("```mermaid\ngantt\n title 가\n```").blocks) == ["code mermaid gantt\n title 가"])
    }

    @Test func boxes_never_overlap_and_fit_the_drawing() throws {
        for text in ["flowchart TD\n A-->B\n A-->C\n A-->D\n B-->E\n C-->E\n D-->E\n A-->E\n E-->A\n E-->F\n G-->F", "flowchart LR\n A-->B-->C-->D\n A-->D\n B-->A\n C-->C", "stateDiagram-v2\n [*] --> 대기\n 대기 --> 하는중: 시작\n 하는중 --> [*]"] {
            let plan = ChartPlan.make(try #require(Chart.read(text)), room: 700, setting: Setting(.plain))
            for (i, a) in plan.boxes.enumerated() {
                #expect(CGRect(origin: .zero, size: plan.size).contains(a.rect))
                for b in plan.boxes[(i + 1)...] { #expect(!a.rect.intersects(b.rect), "\(a.text) \(b.text)") }
            }
        }
    }
}

@MainActor struct Finding {
    @Test func hits_in_text_tables_and_code() async {
        let w = Writing("# 합계 보기\n\n글의 **합계**는\n\n| 이름 | 합계 |\n|---|---|\n| 가 | 1 |\n\n```\na\n합계 = 3\n```")
        let finder = Finder()
        finder.look(for: "합계", in: w)
        await finder.settled()
        #expect(finder.hits.map(\.block) == [0, 1, 2, 3])
        #expect(finder.hits.map(\.place) == [0, 0, 1, 1])
        #expect(finder.hits[1].range == 3..<5)
        finder.previous()
        #expect(finder.current?.block == 3)
        finder.next()
        #expect(finder.current?.block == 0)
        finder.look(for: "", in: w)
        #expect(finder.hits.isEmpty && finder.current == nil)
    }
}

@MainActor struct Copying {
    @Test func copied_text_reads_like_plain_writing() {
        let w = Writing("첫 문단\n둘째 줄\n\n1. 하나\n   - 안쪽\n- [x] 끝냄\n\n**굵은** [링크](https://a.com)")
        let body = ProseBody()
        body.show(w.parts[0].blocks, with: ProseText(setting: Setting(.plain), palette: Palette(.plain, in: EnvironmentValues()), acts: Errands()))
        #expect(body.plain(NSRange(location: 0, length: body.storage.length)) == "첫 문단\n둘째 줄\n1. 하나\n  • 안쪽\n☑ 끝냄\n굵은 링크")
    }

    /// 글이 늘어날 때 끝만 바꾼 글 상자는 처음부터 만든 것과 같다.
    @Test func growing_storage_equals_a_fresh_one() {
        let text = ProseText(setting: Setting(.plain), palette: Palette(.plain, in: EnvironmentValues()), acts: Errands())
        var reader = Reader()
        let growing = ProseBody()
        for c in "# 제목\n\n글이 **늘어나**요\n\n- 하나\n- 둘\n  - 셋\n\n끝 [링크](https://a.com) 글" {
            reader.append(String(c))
            guard let part = reader.parts.first else { continue }
            growing.show(part.blocks, with: text)
            let fresh = ProseBody()
            fresh.show(part.blocks, with: text)
            #expect(growing.storage.string == fresh.storage.string)
            #expect(growing.height(300) == fresh.height(300))
        }
    }

    @Test func plain_text_of_a_whole_writing() {
        #expect(Writing("# 제목\n\n- 하나\n- 둘\n\n| a | b |\n|---|---|\n| 1 | 2 |").plain == "제목\n\n• 하나\n• 둘\n\na\tb\n1\t2")
    }
}

#if os(macOS)
/// 화면 밖의 창에서 굴러간 자리를 본다.
@MainActor struct Revealing {
    /// 찾은 낱말이 긴 조각의 끝에 있어도, 조각의 머리가 아니라 그 낱말이 보여야 한다.
    @Test(arguments: ["낱말찾기", "코드속낱말"]) func going_to_a_hit_shows_the_word_itself(word: String) async throws {
        let filler = (0..<90).map { "문단 \($0). 지난 석 달의 자료를 모아 보니 평일 저녁이 주말보다 많이 팔렸어요. 손님은 줄지 않았는데 한 사람이 사는 책이 늘었어요." }
        let code = "```swift\n" + (0..<22).map { "let line\($0) = \($0)" }.joined(separator: "\n") + "\nlet 코드속낱말 = 1\n```"
        let writing = Writing((filler + ["여기에 낱말찾기 가 있어요", code] + filler).joined(separator: "\n\n")), finder = Finder()
        let window = NSWindow(contentRect: CGRect(x: -30_000, y: -30_000, width: 600, height: 500), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: Page(writing, finder: finder).frame(width: 600, height: 500))
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(200))
        finder.look(for: word, in: writing)
        await finder.settled()
        #expect(finder.hits.count == 1)
        var seen = CGRect.null
        for _ in 0..<40 where seen.isNull {
            try await Task.sleep(for: .milliseconds(50))
            host.layoutSubtreeIfNeeded()
            seen = Self.spot(of: word, in: host) ?? .null
        }
        #expect(!seen.isNull && host.bounds.contains(seen), "낱말이 놓인 자리 \(seen)")
        window.close()
    }

    /// 화면 안에 보이는 글 상자에서 낱말이 놓인 자리(창의 자리로).
    private static func spot(of word: String, in view: NSView) -> CGRect? {
        if let box = view as? ProseView {
            let r = (box.inside.storage.string as NSString).range(of: word)
            guard r.location != NSNotFound else { return nil }
            let place = box.inside.place(r)
            return box.visibleRect.contains(place) ? box.convert(place, to: nil) : nil
        }
        return view.subviews.lazy.compactMap { spot(of: word, in: $0) }.first
    }
}
#endif
