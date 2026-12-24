#if os(macOS)
import AppKit
import SwiftUI

typealias NativeFont = NSFont
typealias NativeColor = NSColor
typealias NativeImage = NSImage

/// Mac 에서만 다른 값과 일.
public nonisolated enum Native {
    public static let bodySize: CGFloat = 15

    /// 글씨 크기를 1점의 몇 분의 1까지 가르나.
    static let grain: CGFloat = 2

    /// 긴 글의 둘레.
    static func side(_ width: CGFloat) -> (across: CGFloat, top: CGFloat) { width > 480 ? (44, 44) : (28, 28) }

    @MainActor static func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    /// Mac 의 글 상자에는 제목을 따로 알리는 길이 없다.
    static func heading(_ level: Int) -> [NSAttributedString.Key: Any] { [:] }

    static func symbol(_ name: String, size: CGFloat, weight: NSFont.Weight = .regular) -> NSImage? {
        NSImage(systemSymbolName: name, accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: size, weight: weight))
    }

    /// 속이 빈 작은 동그라미.
    static func ring(_ size: CGFloat, line: CGFloat, _ color: NSColor) -> NSImage {
        NSImage(size: CGSize(width: size, height: size), flipped: false) { box in
            let path = NSBezierPath(ovalIn: box.insetBy(dx: line / 2, dy: line / 2))
            path.lineWidth = line
            color.setStroke()
            path.stroke()
            return true
        }
    }
}

nonisolated extension Color {
    /// 밝은 화면과 어두운 화면에서의 밝기(0 검정, 1 흰색).
    public static func grey(_ light: Double, _ dark: Double) -> Color {
        Color(nsColor: NSColor(name: nil) { NSColor(white: $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light, alpha: 1) })
    }
}

nonisolated extension Face {
    var native: NSFont {
        let w = NSFont.Weight(weight)
        var font = mono ? NSFont.monospacedSystemFont(ofSize: size, weight: w) : tabular ? NSFont.monospacedDigitSystemFont(ofSize: size, weight: w) : NSFont.systemFont(ofSize: size, weight: w)
        if let family, !mono {
            let d = NSFontDescriptor(fontAttributes: [.family: family, .traits: [NSFontDescriptor.TraitKey.weight: w.rawValue]])
            font = NSFont(descriptor: d, size: size) ?? font
        }
        return italic ? NSFont(descriptor: font.fontDescriptor.withSymbolicTraits(.italic), size: size) ?? font : font
    }

    var font: Font { Font(native as CTFont) }
}

nonisolated extension NSFont.Weight {
    init(_ w: Font.Weight) {
        self = switch w {
        case .medium: .medium
        case .semibold: .semibold
        case .bold: .bold
        case .heavy: .heavy
        default: .regular
        }
    }
}

nonisolated extension NSImage {
    /// 채운 기호는 두 색(표시, 바탕)으로 칠해야 속의 표시가 보인다.
    func tinted(_ color: NSColor, inner: NSColor?) -> NSImage {
        withSymbolConfiguration(symbolConfiguration.applying(.init(paletteColors: inner.map { [$0, color] } ?? [color]))) ?? self
    }

    /// 화면 읽기가 이 그림을 부르는 말.
    func spoken(_ words: String) -> NSImage {
        accessibilityDescription = words
        return self
    }
}

extension Color {
    /// 지금 화면의 밝기에 맞춘 색.
    func native(in environment: EnvironmentValues) -> NSColor {
        let c = resolve(in: environment)
        return NSColor(srgbRed: CGFloat(c.red), green: CGFloat(c.green), blue: CGFloat(c.blue), alpha: CGFloat(c.opacity))
    }
}

extension View {
    /// 링크 위에서는 손가락 모양.
    func pointing(_ on: Bool) -> some View { pointerStyle(on ? .link : nil) }
}
#endif
