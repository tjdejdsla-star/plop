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

    @Test func columns_start_on_the_left_unless_told() throws {
        #expect(try plan(small, 700).align == [.leading, .leading, .leading])
        #expect(try plan("| 책 | 권수 |\n|---|---:|\n| 가 | 1 |", 700).align == [.leading, .trailing])
    }

    @Test func a_table_never_grows_past_its_room() throws {
        for room in [350.0, 420, 696, 760] {
            for text in [small, wordy] {
                let p = try plan(text, room)
                #expect(p.shape == .fit && p.total <= room, "\(room)")
            }
        }
    }

    @Test func the_shape_follows_the_room() throws {
        #expect(try plan(small, 350).shape == .fit)
        #expect(try plan(wordy, 350).shape == .fit)
        #expect(try plan(wordy, 696).shape == .fit)
        #expect(try plan(wide, 350).shape == .wide)
        // 말풍선 안에서는 옆으로 밀 수 없어 폭에 맞춰 줄인다
        let flat = try plan(wide, 350, flat: true)
        #expect(flat.shape == .fit && flat.total <= 350)
    }

    @Test func spare_room_goes_to_the_wordy_columns() throws {
        let p = try plan(wordy, 696), setting = Setting(.plain)
        #expect(p.widths[0] < setting.table * 5 && p.widths[1] > setting.table * 12 && p.widths[2] > setting.table * 12)
    }

    /// 긴 표에서 뒤쪽 줄에만 긴 글이 있어도 그 폭을 안다.
    @Test func late_rows_count_toward_the_width() throws {
        let rows = (0..<400).map { "| 책 \($0 == 333 ? "일천이백서른넷" : String($0 % 10)) | 1 |" }.joined(separator: "\n")
        let p = try plan("| 책 | 권수 |\n|---|---|\n" + rows, 600), setting = Setting(.plain)
        #expect(p.widths[0] >= setting.width("책 일천이백서른넷", face: setting.cell.with(.semibold)))
    }

    @Test func the_pinned_column_leaves_room_for_the_rest() throws {
        let row = "\n| 언덕길 아래 오래된 골목 책방과 그 옆 창고 |" + String(repeating: " 1,204 |", count: 9)
        let p = try plan(wide + String(repeating: row, count: 41), 350)
        #expect(p.shape == .wide && p.widths[0] <= 140)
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

    /// 보이는 글만 찾는다. 단계는 갈래까지, 그림은 아래에 적힌 말만.
    @Test func hits_in_steps_and_captions() async {
        let w = Writing("```flow\n포장 고르기\n→ 포장하기\n  - 상자 포장\n→ 보내기\n```\n\n![포장한 모습](a.png)\n\n![포장.png](b.png)"), finder = Finder()
        finder.look(for: "포장", in: w)
        await finder.settled()
        #expect(finder.hits.map(\.block) == [0, 0, 0, 1])
        guard case .steps(let steps) = w.blocks[0].body else { Issue.record("단계가 아니다"); return }
        let texts = steps.flatMap(\.texts)
        #expect(texts.count == steps.reduce(0) { $0 + $1.places } && finder.hits.prefix(3).allSatisfy { texts[$0.place].plain.contains("포장") })
    }

    @Test func each_move_is_claimed_once() async {
        let w = Writing("하나뿐인 낱말"), finder = Finder()
        #expect(!finder.claim())
        finder.look(for: "낱말", in: w)
        await finder.settled()
        #expect(finder.claim() && !finder.claim())
        finder.next()
        #expect(finder.index == 0 && finder.claim() && !finder.claim())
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
