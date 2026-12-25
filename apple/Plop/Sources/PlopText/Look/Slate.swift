import CoreText
import SwiftUI

/// 자리를 정해 둔 글들을 한 번에 그리는 판. 표와 바뀐 줄은 글 조각이 수백 개라,
/// 조각마다 뷰를 만들면 굴릴 때 화면 한 장 안에 끝나지 않는다.
final class Slate {
    private struct Row {
        let line: CTLine
        let x, top, base, width, height: CGFloat
    }

    private struct Fill {
        let rect: CGRect
        let color: CGColor
    }

    private var rows: [Row] = []
    /// 글 뒤에 까는 바탕과, 글 위에 긋는 줄
    private var under: [Fill] = [], over: [Fill] = []
    private(set) var size = CGSize.zero
    private(set) var hasLinks = false
    /// 지금 보는 찾은 글의 자리
    private(set) var spot: CGRect?
    /// 붙박은 첫 칸이 왼쪽에서 가리는 폭
    var covered: CGFloat = 0

    // MARK: 놓기

    /// 글을 폭 안에 앉히고, 차지한 높이를 돌려준다. `em` 은 글자 크기, `line` 은 줄 높이.
    @discardableResult
    func set(_ text: NSAttributedString, x: CGFloat, y: CGFloat, width: CGFloat, align: Block.Table.Align = .leading, em: CGFloat, line height: CGFloat) -> CGFloat {
        let letters = text.string as NSString, setter = CTTypesetterCreateWithAttributedString(text)
        var start = 0, top = y
        for count in Self.breaks(letters, setter, width) {
            let line = CTTypesetterCreateLine(setter, CFRange(location: start, length: count))
            let wide = CTLineGetTypographicBounds(line, nil, nil, nil) - CTLineGetTrailingWhitespaceWidth(line)
            let left = align == .leading ? x : align == .center ? x + (width - wide) / 2 : x + width - wide
            let row = Row(line: line, x: left, top: top, base: top + (height / 2 + em * 0.36).rounded(), width: wide, height: height)
            rows.append(row)
            dress(row, em: em)
            (start, top) = (start + count, top + height)
        }
        let used = max(top, y + height) - y
        reach(CGPoint(x: x + width, y: y + used))
        return used
    }

    /// `behind` 면 이미 깐 바탕보다도 뒤에.
    func fill(_ rect: CGRect, _ color: NativeColor, behind: Bool = false) {
        under.insert(Fill(rect: rect, color: color.cgColor), at: behind ? 0 : under.count)
        reach(CGPoint(x: rect.maxX, y: rect.maxY))
    }

    /// 적어도 여기까지는 판이다.
    func reach(_ end: CGPoint) { size = CGSize(width: max(size.width, end.x), height: max(size.height, end.y)) }

    /// 이 폭에 앉히면 몇 줄이 되는가.
    static func lines(_ text: NSAttributedString, width: CGFloat) -> Int {
        let letters = text.string as NSString, setter = CTTypesetterCreateWithAttributedString(text)
        return max(1, breaks(letters, setter, width).count)
    }

    /// 줄마다의 글자 수. 끝줄에 낱말 하나만 남으면 앞줄의 끝 낱말을 함께 내린다. 시스템이 글을 앉히는 법과 같다.
    private static func breaks(_ text: NSString, _ setter: CTTypesetter, _ width: CGFloat) -> [Int] {
        var counts: [Int] = [], start = 0
        while start < text.length {
            let count = fitting(text, from: start, setter, width)
            counts.append(count)
            start += count
        }
        guard counts.count > 1, let last = counts.last else { return counts }
        let line = counts[counts.count - 2], from = text.length - last - line
        let above = text.substring(with: NSRange(location: from, length: line)), below = text.substring(from: from + line)
        guard above.hasSuffix(" "), !below.contains(where: \.isWhitespace), let gap = above.dropLast().lastIndex(of: " ") else { return counts }
        let kept = above[...gap].utf16.count
        guard fitting(text, from: from + kept, setter, width) == line - kept + last else { return counts }
        counts.replaceSubrange((counts.count - 2)..., with: [kept, line - kept + last])
        return counts
    }

    /// 이 줄에 들어갈 글자 수. 한글은 낱말 한가운데서 끊지 않는다.
    private static func fitting(_ text: NSString, from start: Int, _ setter: CTTypesetter, _ width: CGFloat) -> Int {
        let count = CTTypesetterSuggestLineBreak(setter, start, width), end = start + count
        guard end < text.length, end > start, (0xAC00...0xD7A3).contains(text.character(at: end)) else { return max(1, count) }
        var i = end
        while i > start, text.character(at: i - 1) != 0x20, text.character(at: i - 1) != 0x0A, text.character(at: i - 1) != 0x2028 { i -= 1 }
        return i > start ? i - start : max(1, count)
    }

    /// CoreText 가 그려 주지 않는 것: 글 뒤의 바탕과 가운데 줄.
    private func dress(_ row: Row, em: CGFloat) {
        guard let runs = CTLineGetGlyphRuns(row.line) as? [CTRun] else { return }
        for run in runs {
            guard let look = CTRunGetAttributes(run) as? [NSAttributedString.Key: Any] else { continue }
            let back = look[.wash] as? NativeColor, strike = look[.strikethroughColor] as? NativeColor
            if look[.link] != nil { hasLinks = true }
            guard back != nil || strike != nil else { continue }
            let x = row.x + CTLineGetOffsetForStringIndex(row.line, CTRunGetStringRange(run).location, nil)
            let wide = min(CTRunGetTypographicBounds(run, CFRange(), nil, nil, nil), row.x + row.width - x), box = CGRect(x: x, y: row.top, width: wide, height: row.height)
            if let back { wash(box, back.cgColor) }
            if look[.here] != nil { spot = spot?.union(box) ?? box }
            if let strike { over.append(Fill(rect: CGRect(x: x, y: row.base - em * 0.33, width: wide, height: 1), color: strike.cgColor)) }
        }
    }

    /// 낱말 가운데서 글씨가 바뀌어도 바탕은 갈라져 보이지 않게 앞의 것에 잇는다.
    private func wash(_ box: CGRect, _ color: CGColor) {
        if let last = under.last, last.color == color, last.rect.minY == box.minY, abs(last.rect.maxX - box.minX) < 1 {
            under[under.count - 1] = Fill(rect: last.rect.union(box), color: color)
        } else {
            under.append(Fill(rect: box, color: color))
        }
    }

    // MARK: 그리기와 누르기

    /// 보이는 곳만 골라 그리면 안 된다. 아이폰은 한 번 그린 것을 적어 두었다가, 굴러서 새로 드러난 곳에도 그것을 쓴다.
    func draw(in g: CGContext) {
        for f in under { paint(f, g) }
        g.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
        for r in rows {
            g.textPosition = CGPoint(x: r.x, y: r.base)
            CTLineDraw(r.line, g)
        }
        for f in over { paint(f, g) }
    }

    private func paint(_ f: Fill, _ g: CGContext) {
        g.setFillColor(f.color)
        g.fill(f.rect)
    }

    func link(at spot: CGPoint) -> URL? {
        guard hasLinks, let row = rows.first(where: { spot.y >= $0.top && spot.y < $0.top + $0.height && spot.x >= $0.x - 2 && spot.x <= $0.x + $0.width + 2 }) else { return nil }
        let i = CTLineGetStringIndexForPosition(row.line, CGPoint(x: spot.x - row.x, y: 0))
        for run in CTLineGetGlyphRuns(row.line) as? [CTRun] ?? [] {
            let r = CTRunGetStringRange(run)
            if i >= r.location, i <= r.location + r.length, let url = (CTRunGetAttributes(run) as? [NSAttributedString.Key: Any])?[.link] as? URL { return url }
        }
        return nil
    }
}

/// 판을 그대로 그린다. 시스템 뷰를 쓰지 않아 물방울 안에서도 보인다.
struct SlateView: View {
    let slate: Slate
    @Environment(\.errands) private var acts
    @State private var isOver = false

    var body: some View {
        if slate.hasLinks {
            canvas
                .contentShape(.rect)
                .onTapGesture { spot in if let url = slate.link(at: spot) { acts.open(url) } }
                .onContinuousHover { phase in
                    if case .active(let spot) = phase { isOver = slate.link(at: spot) != nil } else { isOver = false }
                }
                .pointing(isOver)
        } else {
            canvas
        }
    }

    private var canvas: some View {
        Canvas { context, _ in context.withCGContext { slate.draw(in: $0) } }
            .frame(width: slate.size.width, height: slate.size.height)
            .background(alignment: .topLeading) {
                if let spot = slate.spot {
                    Beacon().frame(width: spot.width + slate.covered, height: spot.height).offset(x: spot.minX - slate.covered, y: spot.minY).allowsHitTesting(false)
                }
            }
    }
}
