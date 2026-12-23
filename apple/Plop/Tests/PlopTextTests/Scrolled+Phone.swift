#if os(iOS)
import SwiftUI
import Testing
import UIKit

@testable import PlopText

/// 시뮬레이터의 창에서 굴려 본다.
@MainActor @Suite(.serialized) struct Scrolled {
    /// 시스템은 한 번 그린 것을 굴려도 다시 그리지 않는다. 처음에 화면 밖이던 줄도 그려져 있어야 한다.
    @Test(arguments: ["글", "표", "코드", "바뀐 줄", "출력"]) func rows_that_started_off_screen_are_drawn(kind: String) async throws {
        let window = try Camera.window(Self.view(kind), CGSize(width: 390, height: 500))
        defer { Camera.close(window) }
        try await Task.sleep(for: .milliseconds(500))
        let scroll = try #require(Self.scrolls(in: window).max { $0.contentSize.height < $1.contentSize.height })
        #expect(scroll.contentSize.height > 1_400)
        for y in [0.0, 420, 900] {
            scroll.setContentOffset(CGPoint(x: 0, y: y), animated: false)
            try await Task.sleep(for: .milliseconds(300))
            #expect(try Self.blanks(Camera.picture(window)) == [], "\(y) 까지 굴렸을 때 빈 띠")
        }
    }

    @ViewBuilder private static func view(_ kind: String) -> some View {
        switch kind {
        case "표": Page(Writing("| 책 | 권수 |\n|---|---:|\n" + (0..<38).map { "| 책 \($0) | \($0 * 7) |" }.joined(separator: "\n")))
        case "코드": Page(Writing((0..<5).map { n in "```\n" + (0..<22).map { "let line\(n)_\($0) = \($0)" }.joined(separator: "\n") + "\n```" }.joined(separator: "\n\n")))
        case "바뀐 줄": Changes(Patch("--- a/a.txt\n+++ b/a.txt\n@@ -1,0 +1,120 @@\n" + (0..<120).map { "+책 \($0)권을 새로 들였어요" }.joined(separator: "\n") + "\n"))
        case "출력": Log(output)
        default: Page(Writing((0..<60).map { "문단 \($0). 지난 석 달의 자료를 모아 보니 평일 저녁이 주말보다 많이 팔렸어요." }.joined(separator: "\n\n")))
        }
    }

    private static var output: Output {
        let output = Output()
        output.add((0..<200).map { "\($0) 번째 줄을 살폈어요\n" }.joined())
        return output
    }

    private static func scrolls(in view: UIView) -> [UIScrollView] {
        view is UITextView ? [] : ((view as? UIScrollView).map { [$0] } ?? []) + view.subviews.flatMap(scrolls)
    }

    /// 화면을 가로 띠 여덟으로 나누어, 글자가 하나도 없는 띠의 번호.
    private static func blanks(_ image: CGImage) throws -> [Int] {
        let wide = 390, tall = 500, band = wide * tall / 8
        var bytes = [UInt8](repeating: 255, count: wide * tall)
        let g = try #require(CGContext(data: &bytes, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0))
        g.draw(image, in: CGRect(x: 0, y: 0, width: wide, height: tall))
        return (0..<8).filter { i in !bytes[i * band..<(i + 1) * band].contains { $0 < 110 } }
    }
}
#endif
