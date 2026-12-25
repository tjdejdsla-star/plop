import SwiftUI

/// 글씨 단계. 크기, 줄 높이, 자간이 한 벌이다. `Text("…").type(.row)`
/// 읽는 글은 13 아래로 내려가지 않는다. 11 은 시각과 꼬리표에만 쓴다.
public nonisolated enum TypeStep: CaseIterable, Sendable {
    /// 시각, 꼬리표, 개수.
    case tag
    /// 둘째 줄, 설명.
    case sub
    /// 줄 제목.
    case row
    /// 줄 오른쪽의 값과 위 탭의 이름. 아이폰에서는 줄 제목보다 반 단계 작다.
    case value
    /// 알약만 한 단추.
    case pill
    /// 한 줄을 다 쓰는 큰 단추.
    case action
    /// 대화와 읽는 글.
    case body
    /// 카드의 물음과 결과의 첫 줄.
    case ask
    /// 카드의 풀이와 단추.
    case plain
    /// 카드의 작은 글: 명령 보기, 걸린 시간.
    case aside
    /// 막대와 목록의 제목.
    case head
    /// 화면 제목.
    case title
    /// 결과와 일의 큰 제목.
    case big
    /// 화면 맨 위의 큰 이름.
    case page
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
        case .sub, .row, .value, .body, .plain, .aside, .number: .regular
        case .pill, .action, .ask, .head, .title, .big, .page: .semibold
        }
    }

    private var measure: (size: CGFloat, line: CGFloat, tracking: CGFloat) {
        switch self {
        case .tag: pick((11, 14, 0), (12, 16, 0))
        case .sub: (13, 18, pick(-0.04, 0))
        case .row: pick((14, 20, -0.08), (16, 21, -0.2))
        case .value: pick((14, 20, -0.08), (15.5, 21, 0))
        case .pill: pick((14, 20, -0.08), (14.5, 19, -0.15))
        case .action: pick((14, 20, -0.08), (17, 22, -0.3))
        case .body: pick((15, 24, -0.1), (16, 25, -0.16))
        case .ask: pick((15, 22, 0), (17, 24.4, 0))
        case .plain: pick((13.5, 19.2, 0), (15, 21, 0))
        case .aside: pick((12.5, 15, 0), (13.5, 16.2, 0))
        case .head: pick((18, 24, -0.3), (16, 22, -0.2))
        case .title: (22, 28, -0.6)
        case .big: (28, 34, -1)
        case .page: pick((22, 28, -0.7), (34, 41, -1.2))
        case .number: pick((28, 34, -1), (34, 41, -1.2))
        }
    }

    /// 설정한 글자 크기에 따른 배율. 보통의 크기에서는 모두 함께, 손쉬운 사용의 크기에서는 이미 큰 제목이 덜 자란다.
    public func factor(_ size: DynamicTypeSize) -> CGFloat {
        let full = Self.growth(size)
        switch self {
        case .tag: return min(full, 1.6)
        case .sub, .row, .value, .pill, .action, .body, .ask, .plain, .aside: return full
        case .head: return Self.calm(full, 0.6)
        case .title, .big, .page, .number: return Self.calm(full, 0.35)
        }
    }

    /// 줄 앞의 그림은 글보다 덜 자란다. 줄의 왼쪽 자리가 정해져 있다.
    static func markFactor(_ size: DynamicTypeSize) -> CGFloat { 1 + (growth(size) - 1) * 0.6 }

    private static func calm(_ full: CGFloat, _ share: CGFloat) -> CGFloat {
        let less = 1 + (full - 1) * share
        return pick(less, min(full, max(1.3, less)))
    }

    private static func growth(_ size: DynamicTypeSize) -> CGFloat {
        switch size {
        case .xSmall: 0.87
        case .small: 0.91
        case .medium: 0.96
        case .large: 1
        case .xLarge: 1.09
        case .xxLarge: 1.18
        case .xxxLarge: 1.3
        case .accessibility1: 1.5
        case .accessibility2: 1.7
        case .accessibility3: 1.95
        case .accessibility4: 2.2
        case .accessibility5: 2.5
        @unknown default: 1
        }
    }

    /// 아이폰은 글씨 크기를 화면의 점에 맞춘다. 시스템이 글씨를 키울 때 하는 것과 같아, 세 배 화면에서 15.5 는 15.67 이 된다.
    static func snap(_ size: CGFloat) -> CGFloat {
        #if os(iOS)
        let scale = max(1, UITraitCollection.current.displayScale)
        return (size * scale).rounded() / scale
        #else
        return size
        #endif
    }

    /// 글씨만 필요할 때. 자간과 줄 사이까지 맞추려면 `type(_:)` 을 쓴다.
    /// 숫자는 글과 같은 너비다. 자꾸 바뀌거나 위아래로 줄을 맞출 숫자에만 `.monospacedDigit()` 을 붙인다.
    public func font(_ factor: CGFloat = 1, _ weight: Font.Weight? = nil) -> Font {
        let font = Font.system(size: Self.snap(size * factor), weight: weight ?? self.weight)
        switch self {
        case .number: return font.monospacedDigit()
        default: return font
        }
    }
}

public extension View {
    /// 글씨 크기, 줄 사이, 자간을 한 번에 맞춘다. 설정한 글자 크기를 따른다.
    /// `tight` 는 카드의 두 줄 제목처럼 줄 사이를 더 비우지 않을 때.
    func type(_ step: TypeStep, _ weight: Font.Weight? = nil, tight: Bool = false) -> some View {
        modifier(TypeModifier(step: step, weight: weight, isTight: tight))
    }

    /// 단계에 없는 크기. Mac 창의 틀처럼 지금 앱의 값을 그대로 따르는 작은 글에만 쓴다.
    func type(_ size: CGFloat, _ weight: Font.Weight = .regular) -> some View { modifier(SizeModifier(size: size, weight: weight)) }
}

public extension EnvironmentValues {
    /// 글씨 단계의 자간을 쓰지 않는 화면(잇기와 첫 실행).
    @Entry var isUntracked = false
}

private struct SizeModifier: ViewModifier {
    let size: CGFloat
    let weight: Font.Weight
    @Environment(\.dynamicTypeSize) private var textSize

    func body(content: Content) -> some View {
        content.font(.system(size: TypeStep.snap(size * TypeStep.row.factor(textSize)), weight: weight)).tracking(0).lineSpacing(0)
    }
}

private struct TypeModifier: ViewModifier {
    let step: TypeStep
    let weight: Font.Weight?
    let isTight: Bool
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.isUntracked) private var isUntracked

    func body(content: Content) -> some View {
        let factor = step.factor(textSize)
        content
            .font(step.font(factor, weight))
            .tracking(isUntracked ? 0 : step.tracking * factor)
            .lineSpacing(isTight ? 0 : step.gap * factor)
    }
}
