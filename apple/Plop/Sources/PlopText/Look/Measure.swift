import CoreText
import SwiftUI

/// 글이 차지할 폭과 높이. 표와 그림은 그리기 전에 자리를 정해야 해서 미리 잰다.
nonisolated extension Setting {
    /// 줄을 바꾸지 않았을 때의 폭. 줄이 여럿이면 가장 긴 줄.
    func width(_ inline: Inline, face: Face) -> CGFloat {
        var widest: CGFloat = 0, now: CGFloat = 0
        for piece in inline.pieces {
            let d = Dress(piece.style, link: false, face: face, tone: .text, hangul: piece.text.hasHangul)
            for (i, part) in piece.text.split(separator: "\n", omittingEmptySubsequences: false).enumerated() {
                if i > 0 { (widest, now) = (max(widest, now), 0) }
                now += Self.width(String(part), d.face)
            }
        }
        return max(widest, now).rounded(.up)
    }

    /// 나눌 수 없는 가장 긴 낱말의 폭.
    func longestWord(_ inline: Inline, face: Face) -> CGFloat {
        inline.plain.split(whereSeparator: \.isWhitespace).max { $0.utf8.count < $1.utf8.count }.map { Self.width(String($0), face) } ?? 0
    }

    static func width(_ text: String, _ face: Face) -> CGFloat {
        guard !text.isEmpty else { return 0 }
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [.font: face.native, .kern: face.tracking]))
        return CTLineGetTypographicBounds(line, nil, nil, nil)
    }

    /// 이 폭에 줄을 바꿔 담았을 때의 크기.
    static func size(_ text: String, _ face: Face, line: CGFloat, within width: CGFloat) -> CGSize {
        let style = NSMutableParagraphStyle()
        style.minimumLineHeight = line
        style.maximumLineHeight = line
        style.lineBreakStrategy = .standard
        let setter = CTFramesetterCreateWithAttributedString(NSAttributedString(string: text, attributes: [.font: face.native, .kern: face.tracking, .paragraphStyle: style]))
        let s = CTFramesetterSuggestFrameSizeWithConstraints(setter, CFRange(), nil, CGSize(width: width, height: 100_000), nil)
        return CGSize(width: s.width.rounded(.up), height: (s.height / line).rounded() * line)
    }
}

/// 한 번 셈한 것을 재료가 그대로인 동안 들고 있는다. 화면이 다시 그려질 때마다 셈하지 않는다.
final class Kept<Key: Equatable, Value> {
    private var last: (key: Key, value: Value)?

    func callAsFunction(_ key: Key, _ make: () -> Value) -> Value {
        if let last, last.key == key { return last.value }
        let value = make()
        last = (key, value)
        return value
    }
}
