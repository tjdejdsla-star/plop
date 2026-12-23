import SwiftUI

/// 꾸밈이 정해진 고정 폭 글 한 조각. 코드와 출력이 쓴다.
nonisolated struct Strand: Sendable, Equatable {
    var text: String
    var face: Face
    var tone: Tone
    var strike = false
    var washed = false
}

/// 글 상자 하나에 담을 고정 폭 글.
nonisolated struct Weave: Sendable, Equatable {
    /// 찾은 자리(UTF-16)
    struct Mark: Sendable, Equatable {
        var range: Range<Int>
        var isCurrent: Bool
    }

    var strands: [Strand]
    var marks: [Mark] = []

    /// 글자로 그린 상자가 어긋나지 않게 한글을 영어 두 글자 폭에 맞춘다.
    var isArt = false
}

extension Weave {
    func native(_ setting: Setting, _ palette: Palette) -> NSAttributedString {
        let style = NSMutableParagraphStyle(), out = NSMutableAttributedString()
        style.minimumLineHeight = setting.codeLine
        style.maximumLineHeight = setting.codeLine
        style.tabStops = []
        style.defaultTabInterval = Setting.width("0000", setting.mono)
        for s in strands {
            var look: [NSAttributedString.Key: Any] = [.font: s.face.native, .foregroundColor: palette.color(s.tone), .paragraphStyle: style, .base: setting.code]
            if s.strike {
                look[.strikethroughStyle] = NSUnderlineStyle.single.rawValue
                look[.strikethroughColor] = palette.faint
            }
            if s.washed { look[.backgroundColor] = palette.mark }
            out.append(NSAttributedString(string: s.text, attributes: look))
        }
        if isArt { square(out, setting.mono) }
        for m in marks where m.range.upperBound <= out.length { out.addAttribute(.backgroundColor, value: palette.found(m.isCurrent), range: NSRange(m.range)) }
        return out
    }

    private func square(_ out: NSMutableAttributedString, _ face: Face) {
        let cell = Setting.width("0", face), wide = Setting.width("가", face), letters = out.string as NSString
        guard wide > 0, cell > 0 else { return }
        for i in 0..<letters.length where Unicode.Scalar(letters.character(at: i))?.isWide == true {
            out.addAttribute(.kern, value: cell * 2 - wide, range: NSRange(location: i, length: 1))
        }
    }

    /// 물방울 안에서 쓸 SwiftUI 글. 거기서는 글 상자가 보이지 않는다.
    func plain(_ setting: Setting) -> AttributedString {
        strands.reduce(into: AttributedString()) { out, s in
            var part = AttributedString(s.text)
            part.font = s.face.font
            part.foregroundColor = setting.color(s.tone)
            if s.strike { part.strikethroughStyle = Text.LineStyle(pattern: .solid, color: setting.look.faint) }
            out += part
        }
    }
}
