import SwiftUI
import Testing

@testable import PlopText

/// 찾은 곳으로 가기. 화면에 띄우지 않은 창에서 굴러간 자리를 본다.
@MainActor @Suite(.serialized) struct Revealing {
    /// 찾은 낱말이 긴 조각의 끝에 있어도, 조각의 머리가 아니라 그 낱말이 보여야 한다.
    @Test(arguments: ["낱말찾기", "코드속낱말"]) func going_to_a_hit_shows_the_word_itself(word: String) async throws {
        let code = "```swift\n" + (0..<22).map { "let line\($0) = \($0)" }.joined(separator: "\n") + "\nlet 코드속낱말 = 1\n```"
        let stage = try Stage(Self.filler + ["여기에 낱말찾기 가 있어요", code] + Self.filler)
        defer { stage.close() }
        try await stage.find(word)
        #expect(await stage.settles { stage.shows(word) })
    }

    /// 표와 단계는 글 상자가 아니라서 표지로 자리를 안다. 접힌 긴 표는 펼쳐지고, 붙박은 머리 줄이 찾은 줄을 가리지 않는다.
    @Test(arguments: ["책 97", "책 95", "상자 33", "칸9-20", "마지막에 살피기"]) func a_hit_outside_text_boxes_is_shown_too(word: String) async throws {
        let long = "| 책 | 권수 |\n|---|---:|\n" + (0..<120).map { "| 책 \($0) | \($0 * 7) |" }.joined(separator: "\n")
        let short = "| 상자 | 권수 |\n|---|---:|\n" + (0..<36).map { "| 상자 \($0) | \($0 * 7) |" }.joined(separator: "\n")
        let wide = "|" + (0..<10).map { " 이름\($0) |" }.joined() + "\n|" + String(repeating: "---|", count: 10) + "\n" + (0..<30).map { r in "|" + (0..<10).map { " 칸\($0)-\(r) 자리 |" }.joined() }.joined(separator: "\n")
        let steps = "```flow\n" + (0..<20).map { "\($0 + 1)단계 준비하기" }.joined(separator: "\n→ ") + "\n→ 마지막에 살피기\n```"
        let stage = try Stage([long, short, wide, steps].flatMap { Self.filler + [$0] } + Self.filler)
        defer { stage.close() }
        try await stage.find(word)
        #expect(await stage.settles { (stage.beacon?.y ?? 0) >= 40 }, "\(String(describing: stage.beacon))")
    }

    /// 옆으로 굴린 표에서 왼쪽 칸으로 돌아올 때, 붙박은 첫 칸이 찾은 글을 가리지 않는다. 표지는 첫 칸의 폭만큼 왼쪽까지 덮는다.
    @Test func the_pinned_column_does_not_cover_a_hit() async throws {
        let rows = (0..<8).map { r in "|" + (0..<10).map { c in (r, c) == (2, 9) || (r, c) == (5, 1) ? " 여기요 |" : " 칸\(c)-\(r) 자리 |" }.joined() }
        let stage = try Stage([(["|" + String(repeating: " 이름 |", count: 10), "|" + String(repeating: "---|", count: 10)] + rows).joined(separator: "\n")])
        defer { stage.close() }
        try await stage.find("여기요", count: 2)
        #expect(await stage.settles { (stage.beacon?.x ?? 0) > 100 }, "\(String(describing: stage.beacon))")
        stage.finder.next()
        #expect(await stage.settles { stage.beacon.map { $0.x < 100 } ?? false }, "\(String(describing: stage.beacon))")
    }

    /// 한 번 보여 준 뒤에는 읽는 사람이 굴린 대로 둔다. 그래도 "다음"을 누르면 찾은 곳이 하나뿐이어도 다시 그리로 간다.
    @Test func the_reader_is_not_dragged_back() async throws {
        let stage = try Stage(Self.filler + ["여기에 낱말찾기 가 있어요"] + Self.filler)
        defer { stage.close() }
        try await stage.find("낱말찾기")
        #expect(await stage.settles { stage.shows("낱말찾기") })
        try await stage.rest()
        let found = Camera.top(stage.window)
        try await stage.scroll(to: 0)
        // 찾은 글이 든 조각이 다시 만들어지지만 낱말은 아직 화면 아래에 있는 자리
        try await stage.scroll(to: found - 330)
        #expect(abs(Camera.top(stage.window) - (found - 330)) < 2 && !stage.shows("낱말찾기"), "\(Camera.top(stage.window)) \(found)")
        stage.finder.next()
        #expect(await stage.settles { stage.shows("낱말찾기") }, "조각은 보이고 낱말만 안 보일 때")
        try await stage.scroll(to: 0)
        stage.finder.next()
        #expect(await stage.settles { stage.shows("낱말찾기") }, "조각이 멀리 있을 때")
    }

    private static let filler = (0..<60).map { "문단 \($0). 지난 석 달의 자료를 모아 보니 평일 저녁이 주말보다 많이 팔렸어요. 손님은 줄지 않았는데 한 사람이 사는 양이 늘었어요." }
}

/// 화면에 띄우지 않은 창에 놓은 긴 글 한 편.
@MainActor private struct Stage {
    let finder = Finder(), writing: Writing, window: NativeWindow

    init(_ parts: [String]) throws {
        writing = Writing(parts.joined(separator: "\n\n"))
        window = try Camera.window(Page(writing, finder: finder), CGSize(width: Camera.widths.count > 1 ? 600 : 390, height: 500))
    }

    func close() { Camera.close(window) }

    func rest() async throws {
        for _ in 0..<6 {
            try await Task.sleep(for: .milliseconds(50))
            Camera.settle(window)
        }
    }

    func scroll(to y: CGFloat) async throws {
        Camera.scroll(window, to: y)
        try await rest()
    }

    func find(_ word: String, count: Int = 1) async throws {
        try await rest()
        finder.look(for: word, in: writing)
        await finder.settled()
        #expect(finder.hits.count == count)
    }

    /// 굴러가기를 기다려 본다.
    func settles(_ isDone: () -> Bool) async -> Bool {
        for _ in 0..<60 {
            if isDone() { return true }
            try? await Task.sleep(for: .milliseconds(50))
            Camera.settle(window)
        }
        return false
    }

    /// 글 상자 안의 낱말이 온전히 보이는가.
    func shows(_ word: String) -> Bool {
        Camera.all(ProseView.self, in: window).contains { box in
            let r = (box.inside.storage.string as NSString).range(of: word)
            return r.location != NSNotFound && Camera.seen(box.inside.place(r), of: box) != nil
        }
    }

    /// 온전히 보이는 표지의 자리.
    var beacon: CGPoint? {
        Camera.all(BeaconView.self, in: window).lazy.filter { !$0.bounds.isEmpty }.compactMap { Camera.seen($0.bounds, of: $0) }.first
    }
}
