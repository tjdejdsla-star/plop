import CoreText
import SwiftUI

/// 맡긴 글의 글자들. 글 칸에 놓여 있던 모양 그대로 떠오른다.
struct Flying {
    private struct Glyph { let id: CGGlyph, font: CTFont, off: CGPoint }

    private(set) var letters: [Letters.Letter] = []
    private var glyphs: [Glyph] = []
    private static let mostLines = 5, most = 200

    init() {}

    /// frame 은 글이 놓인 자리. 넘쳐서 가려졌던 앞줄은 뜨지 않는다.
    init(_ text: String, size: Double, in frame: CGRect, unit: Double) {
        guard frame.width > 40, let font = CTFontCreateUIFontForLanguage(.system, size, nil) else { return }
        let words = NSAttributedString(string: text, attributes: [NSAttributedString.Key(kCTFontAttributeName as String): font])
        let setter = CTTypesetterCreateWithAttributedString(words), height = CTFontGetAscent(font) + CTFontGetDescent(font) + CTFontGetLeading(font)
        let lines = Self.lines(setter, words.length, frame.width).suffix(max(1, min(Self.mostLines, Int((frame.height + 2) / height))))
        let starts = Self.starts(of: text)
        for (row, line) in lines.enumerated() {
            let middle = min(frame.minY + height * (Double(row) + 0.5), max(frame.minY, frame.maxY - height) + height / 2)
            add(CTTypesetterCreateLine(setter, line), at: CGPoint(x: frame.minX, y: middle), lift: (CTFontGetAscent(font) - CTFontGetDescent(font)) / 2, starts, row, unit)
        }
    }

    private static func lines(_ setter: CTTypesetter, _ length: Int, _ width: Double) -> [CFRange] {
        var lines: [CFRange] = [], at = 0
        while at < length {
            let count = max(1, CTTypesetterSuggestLineBreak(setter, at, width))
            lines.append(CFRange(location: at, length: count))
            at += count
        }
        return lines
    }
    /// 글의 자리마다 몇 번째 낱말인지. 빈칸은 nil.
    private static func starts(of text: String) -> [Int?] {
        var word = 0, wasSpace = false, all: [Int?] = []
        for letter in text {
            if letter.isWhitespace { wasSpace = true } else if wasSpace { word += 1; wasSpace = false }
            all += [Int?](repeating: letter.isWhitespace ? nil : word, count: letter.utf16.count)
        }
        return all
    }

    private mutating func add(_ line: CTLine, at start: CGPoint, lift: Double, _ words: [Int?], _ row: Int, _ unit: Double) {
        for case let run as CTRun in CTLineGetGlyphRuns(line) as [AnyObject] where CFGetTypeID(run) == CTRunGetTypeID() {
            let count = CTRunGetGlyphCount(run), whole = CFRange(location: 0, length: 0)
            guard let font = (CTRunGetAttributes(run) as NSDictionary)[kCTFontAttributeName] as AnyObject?, CFGetTypeID(font) == CTFontGetTypeID() else { continue }
            var ids = [CGGlyph](repeating: 0, count: count), places = [CGPoint](repeating: .zero, count: count)
            var widths = [CGSize](repeating: .zero, count: count), from = [CFIndex](repeating: 0, count: count)
            CTRunGetGlyphs(run, whole, &ids)
            CTRunGetPositions(run, whole, &places)
            CTRunGetAdvances(run, whole, &widths)
            CTRunGetStringIndices(run, whole, &from)
            for i in 0..<count where letters.count < Self.most {
                guard words.indices.contains(from[i]), let word = words[from[i]] else { continue }
                let half = widths[i].width / 2
                letters.append(Letters.Letter(at: Point(start.x + places[i].x + half, start.y) / unit, word: word + row))
                glyphs.append(Glyph(id: ids[i], font: unsafeDowncast(font, to: CTFont.self), off: CGPoint(x: -half, y: -lift)))
            }
        }
    }

    func draw(_ letters: Letters, unit: Double, ink: CGColor, on page: CGContext) {
        page.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
        page.setFillColor(ink)
        letters.looks { i, look in
            guard glyphs.indices.contains(i), look.ink > 0.02 else { return }
            page.saveGState()
            page.setAlpha(look.ink)
            page.translateBy(x: look.at.x * unit, y: look.at.y * unit)
            page.scaleBy(x: look.size * look.width, y: look.size)
            withUnsafePointer(to: glyphs[i].id) { id in withUnsafePointer(to: glyphs[i].off) { CTFontDrawGlyphs(glyphs[i].font, id, $0, 1, page) } }
            page.restoreGState()
        }
    }
}

/// 글 칸에서 떠오르는 글자들을 그린다.
struct FlyingLetters: View {
    @Environment(\.self) private var around
    let water: WaterDirector

    var body: some View {
        if water.isSending {
            TimelineView(.animation) { time in
                Canvas { page, _ in
                    _ = time.date
                    page.withCGContext { water.drawLetters(ink: Color.primary.resolve(in: around).cgColor, on: $0) }
                }
            }
        }
    }
}
