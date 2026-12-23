#if DEBUG
import CoreGraphics
import SwiftUI
import Testing

@testable import PlopText

/// 그려진 점으로 확인한다. 자리와 글이 맞아도 화면에는 묵은 그림이 남아 있을 수 있다.
@MainActor @Suite(.serialized) struct Drawn {
    @Observable final class Screen {
        var writing = Writing("")
        var width: CGFloat = 390
        var isDark = false
        var isBrief = false
    }

    private struct Bench: View {
        let screen: Screen
        var body: some View {
            Group { if screen.isBrief { Snippet(screen.writing) } else { Page(screen.writing) } }
                .frame(width: screen.width).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).background(Look().paper).environment(\.colorScheme, screen.isDark ? .dark : .light)
        }
    }

    private static let size = CGSize(width: 390, height: 1_600)

    /// 자라난 글, 폭이 바뀐 글, 밝기가 바뀐 글은 처음부터 그렇게 연 글과 똑같이 보인다.
    @Test(arguments: ["자라기", "말풍선에서 자라기", "폭", "밝기"]) func a_changed_page_looks_like_a_fresh_one(kind: String) async throws {
        let whole = Writing(Sample.report), changed = Screen(), fresh = Screen()
        fresh.writing = whole
        if kind == "말풍선에서 자라기" { (changed.isBrief, fresh.isBrief) = (true, true) } else if kind != "자라기" { changed.writing = whole }
        if kind == "폭" { fresh.width = 330 }
        if kind == "밝기" { fresh.isDark = true }
        let a = try Camera.window(Bench(screen: changed), Self.size), b = try Camera.window(Bench(screen: fresh), Self.size)
        defer { [a, b].forEach(Camera.close) }
        try await Task.sleep(for: .milliseconds(300))
        switch kind {
        case "자라기", "말풍선에서 자라기":
            let live = Live(), text = Array(Sample.report)
            for start in stride(from: 0, to: text.count, by: 40) {
                live.add(String(text[start..<min(start + 40, text.count)]))
                await live.settled()
                changed.writing = live.writing
                try await Task.sleep(for: .milliseconds(4))
            }
            live.finish()
            await live.settled()
            changed.writing = live.writing
        case "폭": changed.width = 330
        default: changed.isDark = true
        }
        try await Task.sleep(for: .milliseconds(700))
        #expect(try Self.different(Camera.picture(a), Camera.picture(b)) < 40)
    }

    /// 한 줄씩 늘어난 출력도 한 번에 연 것과 같다.
    @Test func output_that_grew_looks_like_a_fresh_one() async throws {
        let lines = (0..<120).map { "\($0) 번째 줄을 살폈어요\n" }, grown = Output(), fresh = Output()
        fresh.add(lines.joined())
        let a = try Camera.window(Log(grown), Self.size), b = try Camera.window(Log(fresh), Self.size)
        defer { [a, b].forEach(Camera.close) }
        for line in lines {
            grown.add(line)
            try await Task.sleep(for: .milliseconds(4))
        }
        try await Task.sleep(for: .milliseconds(700))
        #expect(try Self.different(Camera.picture(a), Camera.picture(b)) < 40)
    }

    /// 눈에 띄게 다른 점의 수.
    private static func different(_ a: CGImage, _ b: CGImage) throws -> Int {
        let one = try grey(a), two = try grey(b)
        #expect(two.contains { $0 < 90 } && two.contains { $0 > 165 }, "아무것도 그려지지 않았다")
        return zip(one, two).count { abs(Int($0) - Int($1)) > 60 }
    }

    /// 한 점이 한 바이트인 회색 그림.
    private static func grey(_ image: CGImage) throws -> [UInt8] {
        let wide = Int(size.width), tall = Int(size.height)
        var bytes = [UInt8](repeating: 0, count: wide * tall)
        let g = try #require(CGContext(data: &bytes, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0))
        g.draw(image, in: CGRect(x: 0, y: 0, width: wide, height: tall))
        return bytes
    }
}
#endif
