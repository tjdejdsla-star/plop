#if DEBUG && os(macOS)
import AppKit
import SwiftUI
import Testing

@testable import PlopText

/// 화면 읽기가 듣게 될 말. 화면 밖의 창에 그리고 접근성 나무를 따라가며 모은다.
@MainActor @Suite(.serialized) struct Spoken {
    private func hear(_ view: some View, _ size: CGSize) async throws -> [String] {
        let window = try Camera.window(view, size)
        defer { Camera.close(window) }
        return try await listen(window).map(\.words)
    }

    private func listen(_ window: NSWindow) async throws -> [(words: String, node: AnyObject)] {
        // 화면 읽기가 켜졌을 때 이 시험 프로그램이 받는 신호. 그때부터 SwiftUI 가 접근성 나무를 만든다
        NSApplication.shared.perform(NSSelectorFromString("accessibilitySetValue:forAttribute:"), with: true as NSNumber, with: "AXEnhancedUserInterface")
        var out: [(words: String, node: AnyObject)] = []
        for _ in 0..<3 {
            Camera.settle(window)
            try await Task.sleep(for: .milliseconds(200))
            out = []
            if let host = window.contentView { walk(host, 0, &out) }
        }
        return out
    }

    private static let value = NSSelectorFromString("accessibilityValue")

    /// SwiftUI 의 마디는 정해진 규약을 따른다고 밝히지 않으므로, 할 줄 아는지 물어 가며 부른다.
    private func walk(_ node: AnyObject, _ depth: Int, _ out: inout [(words: String, node: AnyObject)]) {
        guard depth < 60 else { return }
        let label = node.accessibilityLabel?() ?? nil, value = node.responds?(to: Self.value) == true ? node.perform(Self.value)?.takeUnretainedValue() as? String : nil
        let words = [label, value].compactMap(\.self).filter { !$0.isEmpty }
        if !words.isEmpty { out.append((words.joined(separator: " / "), node)) }
        for child in (node.accessibilityChildren?() ?? nil) ?? [] { walk(child as AnyObject, depth + 1, &out) }
    }

    @Test func tables_code_and_charts_are_read_sensibly() async throws {
        let heard = try await hear(Page(Writing(Sample.report)), CGSize(width: 760, height: 3_400))
        for words in [
            "표, 4줄 4칸", "요일, 지난달, 이번 달, 바뀐 정도", "요일 화요일, 지난달 128, 이번 달 143, 바뀐 정도 +11.7%", "Swift 코드, 6줄", "2, 날짜 정하기, 첫째 수요일, 셋째 수요일", "기술 메모 / 접혀 있어요",
        ] { #expect(heard.contains(words), "\(words)") }
        #expect(heard.contains { $0.hasPrefix("흐름 그림") && $0.contains("자료 모으기 → 낭독회가 있나") })
        // 표가 제 설명 다음에, 인용이라는 말이 인용한 글 앞에
        let quote = heard.firstIndex(of: "인용") ?? 0
        #expect(quote > 0 && heard[quote + 1].hasPrefix("책을 사러 온 게 아니라"))
        #expect(!heard.contains { $0.contains("**") || $0.contains("|--") || $0.contains("```") })
    }

    @Test func changed_lines_are_read_with_their_numbers() async throws {
        let heard = try await hear(Changes(Patch(patchText)) { _ in }, CGSize(width: 700, height: 1_200))
        #expect(heard.contains("shelf.swift, 더한 줄 3, 뺀 줄 2 / 펼쳐져 있어요"))
        #expect(heard.contains { $0.hasPrefix("뺀 13줄, ") && $0.contains("func count() -> Int") }, "\(heard)")
        #expect(heard.contains { $0.hasPrefix("더한 13줄, ") && $0.contains("sold: Bool") })
        #expect(heard.contains("new name.txt / 펼쳐져 있어요"))
    }

    /// 끝으로 가는 단추는 위로 올라갔을 때만 들리고, 누르면 끝으로 간다.
    @Test func the_way_back_to_the_end_is_offered_after_going_up() async throws {
        let output = Output((0..<200).map { "\($0) 번째 줄을 살폈어요\n" }.joined()), window = try Camera.window(Log(output), CGSize(width: 390, height: 500))
        defer { Camera.close(window) }
        await output.settled()
        #expect(try await !listen(window).contains { $0.words == "맨 아래로" } && Camera.left(window) < 12)
        Camera.scroll(window, to: Camera.top(window) - 900)
        let way = try #require(try await listen(window).first { $0.words == "맨 아래로" })
        #expect(Camera.left(window) > 600)
        #expect(way.node.accessibilityPerformPress?() == true)
        _ = try await listen(window)
        #expect(Camera.left(window) < 12)
    }
}
#endif
