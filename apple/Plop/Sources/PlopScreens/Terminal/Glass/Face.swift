import CoreText
import PlopDesign
import SwiftUI

nonisolated extension Term {
    static let isMac: Bool = pick(true, false)

    /// 글자를 그리는 데 드는 모든 것: 크기, 화면의 촘촘함, 밝음과 어두움.
    struct Face: Hashable, Sendable {
        var size: CGFloat
        var scale: CGFloat
        var isDark: Bool

        static let usual: CGFloat = isMac ? 13 : 12.5
        static let sizes: ClosedRange<CGFloat> = 9...24
    }

    /// 한 칸의 크기. 점이 어긋나지 않게 화면의 점에 맞춘다.
    struct Measure: Equatable, Sendable {
        let width: CGFloat
        let height: CGFloat
        /// 칸의 아래에서 글자의 밑줄까지.
        let base: CGFloat

        init(_ face: Face) {
            let font = Measure.font(face.size, bold: false)
            var (letter, glyph, advance) = (UniChar(77), CGGlyph(0), CGSize.zero)
            CTFontGetGlyphsForCharacters(font, &letter, &glyph, 1)
            CTFontGetAdvancesForGlyphs(font, .horizontal, &glyph, &advance, 1)
            let (up, down) = (CTFontGetAscent(font), CTFontGetDescent(font))
            let snap = { (value: CGFloat) in (value * face.scale).rounded() / face.scale }
            width = max(snap(advance.width), 1 / face.scale)
            height = snap((up + down) * 1.16)
            base = snap(down + (height - up - down) / 2)
        }

        static func font(_ size: CGFloat, bold: Bool) -> CTFont {
            #if os(macOS)
            NSFont.monospacedSystemFont(ofSize: size, weight: bold ? .bold : .regular)
            #else
            UIFont.monospacedSystemFont(ofSize: size, weight: bold ? .bold : .regular)
            #endif
        }
    }

    /// 색의 표. 처음 열여섯은 밝은 바탕과 어두운 바탕에서 모두 읽히게 따로 고른다.
    struct Palette: Sendable {
        let ink: UInt32
        let paper: UInt32
        private let table: [UInt32]

        static let light = Palette(ink: isMac ? 0x3C3C3C : 0x1A1A1A, paper: isMac ? 0xEFEFEF : 0xF4F4F4, first: [
            0x1A1A1A, 0xC3272B, 0x1E7F37, 0x8A6100, 0x2458C5, 0x9A30A8, 0x0B7285, 0x8A8A8A,
            0x707070, 0xD9363A, 0x23863B, 0x966900, 0x2F6FDB, 0xB23CC1, 0x107F94, 0x5F5F5F,
        ])
        static let dark = Palette(ink: isMac ? 0xC4C4C4 : 0xECECEC, paper: isMac ? 0x121212 : 0x000000, first: [
            0x3A3A3A, 0xFF6B68, 0x6BCB77, 0xE5C07B, 0x7AA7FF, 0xD78BFA, 0x5CCFE6, 0xC4C4C4,
            0x8A8A8A, 0xFF8A87, 0x8BE08F, 0xF2D58F, 0x9CC0FF, 0xE5AAFF, 0x86E1F2, 0xF5F5F5,
        ])
        static func of(_ face: Face) -> Palette { face.isDark ? dark : light }

        private init(ink: UInt32, paper: UInt32, first: [UInt32]) {
            (self.ink, self.paper) = (ink, paper)
            let steps: [UInt32] = [0, 95, 135, 175, 215, 255]
            let cube = steps.flatMap { r in steps.flatMap { g in steps.map { b in r << 16 | g << 8 | b } } }
            table = first + cube + (0..<24).map { UInt32(8 + $0 * 10) * 0x010101 }
        }

        private func color(_ ink: Ink) -> UInt32? { ink.rgb ?? ink.number.map { table[$0] } }

        /// 그 칸의 글자색과 바탕색. 바탕이 화면의 바탕 그대로면 nil.
        func colors(_ cell: Cell) -> (ink: UInt32, paper: UInt32?) {
            var (front, back) = (color(cell.ink) ?? ink, color(cell.paper))
            if cell.style.contains(.inverse) { (front, back) = (back ?? paper, front) }
            if cell.style.contains(.dim) { front = Self.mix(front, back ?? paper, 0.42) }
            if cell.style.contains(.hidden) { front = back ?? paper }
            return (front, back)
        }

        static func mix(_ a: UInt32, _ b: UInt32, _ part: Double) -> UInt32 {
            [16, 8, 0].reduce(UInt32(0)) { sum, shift in
                let (x, y) = (Double(a >> UInt32(shift) & 0xFF), Double(b >> UInt32(shift) & 0xFF))
                return sum | UInt32(x + (y - x) * part) << UInt32(shift)
            }
        }
    }
}
