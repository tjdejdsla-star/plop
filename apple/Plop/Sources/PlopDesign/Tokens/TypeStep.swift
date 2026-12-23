import SwiftUI

/// 글씨 단계. 크기, 줄 높이, 자간이 한 벌이다. `Text("…").type(.row)`
/// 읽는 글은 13 아래로 내려가지 않는다. 11 은 시각과 꼬리표에만 쓴다.
public nonisolated enum TypeStep: CaseIterable, Sendable {
    /// 시각, 꼬리표, 개수.
    case tag
    /// 둘째 줄, 설명.
    case sub
    /// 줄 제목, 단추.
    case row
    /// 대화와 읽는 글.
    case body
    /// 막대와 목록의 제목.
    case head
    /// 화면 제목.
    case title
    /// 첫 화면의 큰 글.
    case big
    /// 큰 숫자.
    case number

    /// 보통 크기일 때의 글씨 크기.
    public var size: CGFloat { measure.size }
    var tracking: CGFloat { measure.tracking }
    /// 줄과 줄 사이에 더할 빈 곳. 시스템 글씨는 크기의 1.2 배를 이미 차지한다.
    var gap: CGFloat { max(0, measure.line - measure.size * 1.2) }

    var weight: Font.Weight {
        switch self {
        case .tag: .medium
        case .sub, .row, .body, .number: .regular
        case .head, .title: .semibold
        case .big: .bold
        }
    }

    private var measure: (size: CGFloat, line: CGFloat, tracking: CGFloat) {
        switch self {
        case .tag: (11, 14, 0)
        case .sub: (13, 18, -0.04)
        case .row: pick((14, 20, -0.08), (15, 20, -0.14))
        case .body: pick((15, 24, -0.1), (16, 24, -0.16))
        case .head: pick((18, 24, -0.3), (16, 22, -0.2))
        case .title: (22, 28, -0.6)
        case .big: (28, 34, -0.9)
        case .number: pick((28, 34, -1), (34, 41, -1.2))
        }
    }

    /// 설정한 글자 크기에 따른 배율. 작은 글은 많이, 이미 큰 제목은 조금 자란다.
    public func factor(_ size: DynamicTypeSize) -> CGFloat {
        let full = Self.growth(size)
        switch self {
        case .tag: return min(full, 1.6)
        case .sub, .row, .body: return full
        case .head: return 1 + (full - 1) * 0.6
        case .title, .big, .number: return 1 + (full - 1) * 0.35
        }
    }

    private static func growth(_ size: DynamicTypeSize) -> CGFloat {
        switch size {
        case .xSmall: 0.9
        case .small: 0.94
        case .medium: 0.97
        case .large: 1
        case .xLarge: 1.1
        case .xxLarge: 1.2
        case .xxxLarge: 1.32
        case .accessibility1: 1.5
        case .accessibility2: 1.7
        case .accessibility3: 1.95
        case .accessibility4: 2.2
        case .accessibility5: 2.5
        @unknown default: 1
        }
    }

    /// 글씨만 필요할 때. 자간과 줄 사이까지 맞추려면 `type(_:)` 을 쓴다.
    public func font(_ factor: CGFloat = 1, _ weight: Font.Weight? = nil) -> Font {
        let font = Font.system(size: size * factor, weight: weight ?? self.weight)
        switch self {
        case .tag, .sub, .number: return font.monospacedDigit()
        default: return font
        }
    }
}

public extension View {
    /// 글씨 크기, 줄 사이, 자간을 한 번에 맞춘다. 설정한 글자 크기를 따른다.
    func type(_ step: TypeStep, _ weight: Font.Weight? = nil) -> some View {
        modifier(TypeModifier(step: step, weight: weight))
    }
}

private struct TypeModifier: ViewModifier {
    let step: TypeStep
    let weight: Font.Weight?
    @Environment(\.dynamicTypeSize) private var textSize

    func body(content: Content) -> some View {
        let factor = step.factor(textSize)
        content
            .font(step.font(factor, weight))
            .tracking(step.tracking * factor)
            .lineSpacing(step.gap * factor)
    }
}
