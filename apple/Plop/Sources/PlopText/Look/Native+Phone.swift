#if os(iOS)
import SwiftUI
import UIKit

typealias NativeFont = UIFont
typealias NativeColor = UIColor
typealias NativeImage = UIImage

/// 아이폰에서만 다른 값과 일.
public nonisolated enum Native {
    public static let bodySize: CGFloat = 16

    /// 글씨 크기를 1점의 몇 분의 1까지 가르나. 시스템이 글씨를 키울 때처럼 화면의 점에 맞춘다: 15.5 는 15.67.
    static let grain: CGFloat = 3

    /// 긴 글의 둘레.
    static func side(_ width: CGFloat) -> (across: CGFloat, top: CGFloat) { (20, 8) }

    @MainActor static func copy(_ text: String) { UIPasteboard.general.string = text }

    /// 화면 읽기에서 제목끼리 건너뛸 수 있게.
    static func heading(_ level: Int) -> [NSAttributedString.Key: Any] { [.accessibilityTextHeadingLevel: level] }

    static func symbol(_ name: String, size: CGFloat, weight: UIFont.Weight = .regular) -> UIImage? {
        UIImage(systemName: name, withConfiguration: UIImage.SymbolConfiguration(font: .systemFont(ofSize: size, weight: weight)))
    }

    /// 속이 빈 작은 동그라미.
    static func ring(_ size: CGFloat, line: CGFloat, _ color: UIColor) -> UIImage {
        UIGraphicsImageRenderer(size: CGSize(width: size, height: size)).image { _ in
            let path = UIBezierPath(ovalIn: CGRect(x: 0, y: 0, width: size, height: size).insetBy(dx: line / 2, dy: line / 2))
            path.lineWidth = line
            color.setStroke()
            path.stroke()
        }
    }
}

nonisolated extension Color {
    /// 밝은 화면과 어두운 화면에서의 밝기(0 검정, 1 흰색).
    public static func grey(_ light: Double, _ dark: Double) -> Color {
        Color(uiColor: UIColor { UIColor(white: $0.userInterfaceStyle == .dark ? dark : light, alpha: 1) })
    }
}

nonisolated extension Face {
    var native: UIFont {
        let w = UIFont.Weight(weight)
        var font = mono ? UIFont.monospacedSystemFont(ofSize: size, weight: w) : tabular ? UIFont.monospacedDigitSystemFont(ofSize: size, weight: w) : UIFont.systemFont(ofSize: size, weight: w)
        if let family, !mono {
            font = UIFont(descriptor: UIFontDescriptor(fontAttributes: [.family: family, .traits: [UIFontDescriptor.TraitKey.weight: w.rawValue]]), size: size)
        }
        guard italic, let d = font.fontDescriptor.withSymbolicTraits(.traitItalic) else { return font }
        return UIFont(descriptor: d, size: size)
    }

    var font: Font { Font(native as CTFont) }
}

nonisolated extension UIFont.Weight {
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

extension UIImage {
    func tinted(_ color: UIColor, inner: UIColor?) -> UIImage { withTintColor(color, renderingMode: .alwaysOriginal) }

    /// 화면 읽기가 이 그림을 부르는 말.
    func spoken(_ words: String) -> UIImage {
        accessibilityLabel = words
        return self
    }
}

extension Color {
    /// 지금 화면의 밝기에 맞춘 색.
    func native(in environment: EnvironmentValues) -> UIColor {
        let c = resolve(in: environment)
        return UIColor(red: CGFloat(c.red), green: CGFloat(c.green), blue: CGFloat(c.blue), alpha: CGFloat(c.opacity))
    }
}

extension View {
    /// 손가락으로 누르는 화면에는 모양이 바뀔 것이 없다.
    func pointing(_ on: Bool) -> some View { self }
}
#endif
