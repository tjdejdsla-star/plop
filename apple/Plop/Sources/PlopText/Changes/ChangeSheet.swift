import CoreText
import SwiftUI

/// 바뀐 줄을 판에 놓는 일. 더한 줄은 짙은 바탕, 뺀 줄은 흐린 글씨. 달라진 낱말만 한 번 더 짚는다.
struct ChangeSheet: Equatable {
    let setting: Setting
    let palette: Palette
    /// 줄 번호의 자릿수
    let digits: Int
    let width: CGFloat
    /// 번호를 하나만 보인다
    let isNarrow: Bool

    private var gutter: CGFloat { (CGFloat(digits) * setting.small * 0.63 + setting.small * 0.9).rounded() }

    func slate(_ line: Patch.Line) -> Slate {
        let out = Slate(), numbers = isNarrow ? [line.new ?? line.old] : [line.old, line.new]
        let tall = put(line, numbers, x: 0, width: width, out)
        ground(line, CGRect(x: 0, y: 0, width: width, height: tall), out)
        return out
    }

    /// 왼쪽에 전, 오른쪽에 후.
    func slate(_ old: Patch.Line?, _ new: Patch.Line?) -> Slate {
        let out = Slate(), half = ((width - 1) / 2).rounded(.down)
        let tall = max(put(old, [old?.old], x: 0, width: half, out), put(new, [new?.new], x: half + 1, width: width - half - 1, out))
        ground(old, CGRect(x: 0, y: 0, width: half, height: tall), out)
        ground(new, CGRect(x: half + 1, y: 0, width: width - half - 1, height: tall), out)
        out.fill(CGRect(x: half, y: 0, width: 1, height: tall), palette.line)
        return out
    }

    private func put(_ line: Patch.Line?, _ numbers: [Int?], x left: CGFloat, width: CGFloat, _ out: Slate) -> CGFloat {
        guard let line else { return setting.codeLine }
        let face = Face(size: setting.small, mono: true), em = setting.code, tall = setting.codeLine
        var x = left
        for n in numbers {
            if let n { out.set(NSAttributedString(string: String(n), attributes: [.font: face.native, .foregroundColor: palette.faint]), x: x, y: 0, width: gutter, align: .trailing, em: em, line: tall) }
            x += gutter
        }
        let sign = (em * 1.4).rounded()
        if line.kind != .same {
            out.set(NSAttributedString(string: line.kind == .added ? "+" : "−", attributes: [.font: setting.mono.native, .foregroundColor: palette.soft]), x: x, y: 0, width: sign, align: .center, em: em, line: tall)
        }
        x += sign
        return out.set(text(line), x: x, y: 0, width: max(em * 4, left + width - x - em * 0.8), em: em, line: tall)
    }

    private func ground(_ line: Patch.Line?, _ rect: CGRect, _ out: Slate) {
        switch line?.kind {
        case .same: out.reach(CGPoint(x: rect.maxX, y: rect.maxY))
        case .added: out.fill(rect, palette.added, behind: true)
        case .removed, nil: out.fill(rect, palette.removed, behind: true)
        }
    }

    /// 뺀 줄은 흐리고, 달라진 낱말에만 줄을 긋는다. 짝이 없으면 줄 전체에.
    private func text(_ line: Patch.Line) -> NSAttributedString {
        let whole = line.text.utf8.count > CodeSheet.longestLine ? String(line.text.prefix(CodeSheet.longestLine / 2)) + "…" : line.text
        let tone = line.kind == .removed ? palette.faint : line.kind == .added ? palette.ink : palette.text
        let out = NSMutableAttributedString(string: whole, attributes: [.font: setting.mono.native, .foregroundColor: tone])
        if whole.utf8.contains(0x09) { out.addAttribute(.init(kCTParagraphStyleAttributeName as String), value: tabs, range: NSRange(location: 0, length: out.length)) }
        if line.kind == .removed, line.words.isEmpty, let first = whole.firstIndex(where: { !$0.isWhitespace }) {
            out.addAttribute(.strikethroughColor, value: palette.faint, range: NSRange(first..<whole.endIndex, in: whole))
        }
        let bytes = whole.utf8
        for r in line.words {
            guard let a = bytes.index(bytes.startIndex, offsetBy: r.lowerBound, limitedBy: bytes.endIndex), let z = bytes.index(a, offsetBy: r.count, limitedBy: bytes.endIndex) else { break }
            let look: [NSAttributedString.Key: Any] = line.kind == .added
                ? [.wash: palette.addedWord, .font: setting.mono.with(.semibold).native]
                : [.wash: palette.removedWord, .foregroundColor: palette.soft, .strikethroughColor: palette.soft]
            out.addAttributes(look, range: NSRange(a..<z, in: whole))
        }
        return out
    }

    /// 탭 하나를 네 글자 폭으로.
    private var tabs: CTParagraphStyle {
        var gap = Setting.width("0000", setting.mono), stops = [] as CFArray
        return withUnsafePointer(to: &gap) { gap in
            withUnsafePointer(to: &stops) { stops in
                CTParagraphStyleCreate([
                    CTParagraphStyleSetting(spec: .defaultTabInterval, valueSize: MemoryLayout<CGFloat>.size, value: gap),
                    CTParagraphStyleSetting(spec: .tabStops, valueSize: MemoryLayout<CFArray>.size, value: stops),
                ], 2)
            }
        }
    }
}

/// 바뀐 줄 하나. 나란히 볼 때는 전과 후가 한 줄이다.
struct ChangeLine: View {
    let sheet: ChangeSheet
    let old: Patch.Line?
    let new: Patch.Line?
    let isBeside: Bool
    let isPicked: Bool

    var body: some View {
        SlateView(slate: isBeside ? sheet.slate(old, new) : (new ?? old).map(sheet.slate) ?? Slate())
            .overlay(alignment: .leading) { if isPicked { sheet.setting.look.ink.frame(width: 2.5) } }
            .contentShape(.rect)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(spoken)
    }

    private var spoken: String {
        let lines = old == new ? [new] : [old, new]
        return lines.compactMap { $0.map { "\(Words.line($0.kind, $0.new ?? $0.old ?? 0)), \($0.text)" } }.joined(separator: ". ")
    }
}
