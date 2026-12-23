import CoreText
import Foundation
import IOSurface

nonisolated extension Term {
    /// 그려 둔 줄 하나. 화면을 그리는 쪽이 베끼지 않고 그대로 읽는다.
    /// 그리는 쪽은 돌려받은 것만 다시 쓰므로 두 스레드가 한꺼번에 만지지 않는다.
    struct Tile: @unchecked Sendable {
        let surface: IOSurface
        let columns: Int
    }

    /// 줄을 그림으로 바꾼다. 화면 밖에서 돈다.
    final class Painter {
        let face: Face
        let measure: Measure
        private let palette: Palette
        private let fonts: [CTFont]
        private var glyphs: [UInt32: CGGlyph] = [:]
        private var others: [String: (line: CTLine, width: CGFloat)] = [:]
        private var spare: [Tile] = []
        private let space = CGColorSpace(name: CGColorSpace.sRGB)!

        init(_ face: Face) {
            self.face = face
            measure = Measure(face)
            palette = .of(face)
            fonts = [false, true].map { Measure.font(face.size, bold: $0) }
        }

        // MARK: 빈 판

        func take(back tiles: [Tile]) {
            // 화면에 떠 있던 만큼만 두면 넉넉하다
            spare += tiles.prefix(max(0, 200 - spare.count))
        }

        private func blank(_ columns: Int) -> Tile? {
            if let at = spare.firstIndex(where: { $0.columns == columns && !$0.surface.isInUse }) { return spare.remove(at: at) }
            let (width, height) = (Int((measure.width * CGFloat(columns) * face.scale).rounded()), Int((measure.height * face.scale).rounded()))
            guard let surface = IOSurface(properties: [.width: width, .height: height, .bytesPerElement: 4, .pixelFormat: 0x4247_5241]) else { return nil }
            if let named = space.name { IOSurfaceSetValue(surface, "IOSurfaceColorSpace" as CFString, named) }
            return Tile(surface: surface, columns: columns)
        }

        // MARK: 그리기

        func paint(_ cells: ArraySlice<Cell>, columns: Int, joined: [String]) -> Tile? {
            guard let tile = blank(columns) else { return nil }
            let surface = tile.surface
            surface.lock(options: [], seed: nil)
            defer { surface.unlock(options: [], seed: nil) }
            guard let pen = CGContext(
                data: surface.baseAddress, width: surface.width, height: surface.height, bitsPerComponent: 8, bytesPerRow: surface.bytesPerRow,
                space: space, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
            ) else { return nil }
            pen.scaleBy(x: face.scale, y: face.scale)
            pen.setShouldSmoothFonts(false)
            fill(pen, CGRect(x: 0, y: 0, width: measure.width * CGFloat(columns), height: measure.height), palette.paper)
            let row = Array(cells.prefix(columns))
            papers(pen, row)
            letters(pen, row, joined)
            lines(pen, row)
            return tile
        }

        /// 커서가 덮은 칸. 글자와 바탕의 색을 바꿔 그린다.
        func cursor(_ cell: Cell, joined: [String]) -> Tile? {
            var cell = cell
            (cell.ink, cell.paper) = (Self.exact(palette.paper), Self.exact(palette.ink))
            cell.style.subtract([.inverse, .dim, .hidden, .tail])
            var tail = cell
            (tail.code, tail.style) = (32, .tail)
            let isWide = cell.style.contains(.wide)
            return paint(isWide ? [cell, tail] : [cell], columns: isWide ? 2 : 1, joined: joined)
        }

        private static func exact(_ color: UInt32) -> Ink { .exact(Int(color >> 16 & 0xFF), Int(color >> 8 & 0xFF), Int(color & 0xFF)) }

        private func fill(_ pen: CGContext, _ rect: CGRect, _ color: UInt32) {
            pen.setFillColor(cg(color))
            pen.fill(rect)
        }

        private func cg(_ color: UInt32) -> CGColor {
            CGColor(colorSpace: space, components: [CGFloat(color >> 16 & 0xFF) / 255, CGFloat(color >> 8 & 0xFF) / 255, CGFloat(color & 0xFF) / 255, 1])!
        }

        /// 이웃한 칸을 모아 같은 것끼리 한 번에 한다.
        private func runs<Kind: Equatable>(_ row: [Cell], _ kind: (Cell) -> Kind?, _ act: (Range<Int>, Kind) -> Void) {
            var from = 0
            while from < row.count {
                let now = kind(row[from])
                var to = from + 1
                while to < row.count, kind(row[to]) == now { to += 1 }
                if let now { act(from..<to, now) }
                from = to
            }
        }

        private func box(_ range: Range<Int>, y: CGFloat = 0, height: CGFloat? = nil) -> CGRect {
            CGRect(x: CGFloat(range.lowerBound) * measure.width, y: y, width: CGFloat(range.count) * measure.width, height: height ?? measure.height)
        }

        private func papers(_ pen: CGContext, _ row: [Cell]) {
            runs(row, { palette.colors($0).paper }) { range, color in fill(pen, box(range), color) }
        }

        private func lines(_ pen: CGContext, _ row: [Cell]) {
            let thin = max(1 / face.scale, (face.size / 14 * face.scale).rounded() / face.scale)
            runs(row, { $0.style.contains(.underline) || $0.link != 0 ? palette.colors($0).ink : nil }) { range, color in
                fill(pen, box(range, y: max(0, measure.base - thin * 2.5), height: thin), color)
            }
            runs(row, { $0.style.contains(.strike) ? palette.colors($0).ink : nil }) { range, color in
                fill(pen, box(range, y: measure.base + face.size * 0.26, height: thin), color)
            }
        }

        // MARK: 글자

        private struct Dress: Equatable { let ink: UInt32, isBold: Bool, isItalic: Bool }

        private func letters(_ pen: CGContext, _ row: [Cell], _ joined: [String]) {
            runs(row, { Dress(ink: palette.colors($0).ink, isBold: $0.style.contains(.bold), isItalic: $0.style.contains(.italic)) }) { range, dress in
                pen.setFillColor(cg(dress.ink))
                pen.textMatrix = dress.isItalic ? CGAffineTransform(a: 1, b: 0, c: 0.2, d: 1, tx: 0, ty: 0) : .identity
                var (known, spots): ([CGGlyph], [CGPoint]) = ([], [])
                for x in range where row[x].code != 32 && row[x].style.isDisjoint(with: .silent) {
                    let cell = row[x]
                    let left = CGFloat(x) * measure.width
                    if cell.code >= 0x2500, cell.code < 0x25A0, Drawn.draw(cell.code, pen, CGRect(x: left, y: 0, width: measure.width, height: measure.height), face.scale) {
                        continue
                    }
                    if let glyph = glyph(cell.code, dress.isBold) {
                        known.append(glyph)
                        spots.append(CGPoint(x: left, y: measure.base))
                    } else {
                        other(pen, Term.word(cell, joined), dress.isBold, CGPoint(x: left, y: measure.base), cell.style.contains(.wide) ? 2 : 1)
                    }
                }
                // 줄 단위로 그린 것은 글자 자리를 옮겨 놓고 간다
                pen.textPosition = .zero
                if !known.isEmpty { CTFontDrawGlyphs(fonts[dress.isBold ? 1 : 0], known, spots, known.count, pen) }
            }
        }

        /// 고른 글꼴에 있는 글자. 없으면 nil.
        private func glyph(_ code: UInt32, _ bold: Bool) -> CGGlyph? {
            guard code & Cell.joined == 0, code < 0x10000 else { return nil }
            let key = code | (bold ? 0x100_0000 : 0)
            if let glyph = glyphs[key] { return glyph == 0 ? nil : glyph }
            var (letter, glyph) = (UniChar(code), CGGlyph(0))
            CTFontGetGlyphsForCharacters(fonts[bold ? 1 : 0], &letter, &glyph, 1)
            glyphs[key] = glyph
            return glyph == 0 ? nil : glyph
        }

        /// 한글, 한자, 이모지는 시스템이 골라 주는 글꼴로 칸의 가운데에.
        private func other(_ pen: CGContext, _ word: String, _ bold: Bool, _ at: CGPoint, _ cells: Int) {
            let key = bold ? word + "\u{1}" : word
            let made = others[key] ?? make(word, bold)
            others[key] = made
            let room = measure.width * CGFloat(cells)
            // 이모지는 두 칸보다 넓을 때가 있다
            let fit = min(1, room / max(made.width, 1))
            pen.saveGState()
            pen.translateBy(x: at.x + (room - made.width * fit) / 2, y: at.y)
            pen.scaleBy(x: fit, y: fit)
            pen.textPosition = .zero
            CTLineDraw(made.line, pen)
            pen.restoreGState()
        }

        private func make(_ word: String, _ bold: Bool) -> (line: CTLine, width: CGFloat) {
            if others.count > 4000 { others.removeAll() }
            // 한글은 같은 크기의 영문보다 작아 보여 조금 키운다
            let font = CTFontCreateCopyWithAttributes(fonts[bold ? 1 : 0], face.size * 1.16, nil, nil)
            let attributes: [CFString: Any] = [kCTFontAttributeName: font, kCTForegroundColorFromContextAttributeName: true]
            let line = CTLineCreateWithAttributedString(CFAttributedStringCreate(nil, word as CFString, attributes as CFDictionary))
            return (line, CTLineGetTypographicBounds(line, nil, nil, nil))
        }
    }
}
