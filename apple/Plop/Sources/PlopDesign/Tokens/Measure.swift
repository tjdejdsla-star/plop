import SwiftUI

/// 빈 곳. 모두 4 의 배수다.
public nonisolated enum Space {
    public static let tight: CGFloat = 4
    public static let small: CGFloat = 8
    public static let medium: CGFloat = 12
    public static let large: CGFloat = 16
    public static let wide: CGFloat = 24
    public static let far: CGFloat = 32
    public static let huge: CGFloat = 48
    /// 화면 양옆.
    public static let side: CGFloat = pick(16, 20)
    /// 묶음과 묶음 사이.
    public static let group: CGFloat = pick(24, 28)
    /// 카드 안쪽.
    public static let card: CGFloat = pick(16, 18)
    /// 묶음(`Rows`) 안 줄의 양옆. 아이폰의 묶음은 카드가 아니라 종이라 화면의 양옆과 한 줄에 선다.
    public static let row: CGFloat = pick(16, 0)
}

/// 높이와 너비 가운데 여러 곳이 함께 쓰는 것.
public nonisolated enum Extent {
    /// 한 줄짜리 줄.
    public static let row: CGFloat = pick(40, 44)
    /// 둘째 줄이 있는 줄.
    public static let rowTall: CGFloat = pick(54, 60)
    /// 위 막대.
    public static let bar: CGFloat = pick(48, 52)
    /// 손가락이나 마우스가 닿는 가장 작은 크기.
    public static let touch: CGFloat = pick(28, 44)
    /// Mac 왼쪽 메뉴.
    public static let rail: CGFloat = 68
    /// 홈 본문.
    public static let home: CGFloat = 760
    /// 작성칸의 옆 여백. Mac 에서는 내용의 양 끝과 한 줄에 서고, 아이폰에서는 화면의 둥근 모서리를 따라 조금 더 넓다.
    public static let barSide: CGFloat = pick(16, 12)
    /// 설정과 문서 본문.
    public static let reading: CGFloat = 640
}

/// 둥글기.
public nonisolated enum Round {
    public static let small: CGFloat = pick(8, 12)
    public static let medium: CGFloat = pick(12, 16)
    /// 말풍선과 카드에서 가장 큰 값.
    public static let large: CGFloat = pick(16, 24)
}

/// 움직임. 화면이 바뀌는 것 하나, 작은 것 하나.
public nonisolated enum Move {
    /// 화면이 오가는 움직임.
    public static let screen: Animation = pick(
        .easeOut(duration: 0.18), .timingCurve(0.32, 0.72, 0, 1, duration: 0.5)
    )
    /// 단추, 줄, 표시, 접고 펴기.
    public static let small: Animation = pick(
        .easeOut(duration: 0.14), .spring(response: 0.38, dampingFraction: 0.74)
    )
    /// 목록에서 줄이 들고 나거나 자리를 옮길 때.
    public static let list: Animation = pick(small, .timingCurve(0.2, 0.8, 0.2, 1, duration: 0.46))
    /// 접어 둔 것을 펴고 접을 때.
    public static func fold(opens: Bool) -> Animation { pick(small, .timingCurve(0.28, 0.07, 0.2, 1, duration: opens ? 0.38 : 0.31)) }
    /// 고른 자리의 판. 앞선 끝이 먼저 닿고 따라가는 끝이 늦게 닿아, 물방울처럼 늘어났다 모인다.
    static func drop(forward: Bool) -> Animation {
        let lead = Spring(response: pick(0.2, 0.26), dampingRatio: 0.86)
        let trail = Spring(response: pick(0.28, 0.38), dampingRatio: 0.9)
        return Animation(forward ? Stretch(start: trail, end: lead) : Stretch(start: lead, end: trail))
    }
}

/// 두 끝을 한 시계로 재되 서로 다른 빠르기로 옮긴다. 움직임을 둘로 나누면 떠나는 순간이 어긋나 판이 찌그러질 때가 있다.
private nonisolated struct Stretch: CustomAnimation {
    let start: Spring
    let end: Spring

    func animate<V: VectorArithmetic>(value: V, time: TimeInterval, context: inout AnimationContext<V>) -> V? {
        guard time < max(start.settlingDuration, end.settlingDuration) else { return nil }
        guard var ends = value as? AnimatablePair<CGFloat, CGFloat> else { return end.value(target: value, time: time) }
        ends.first = start.value(target: ends.first, time: time)
        ends.second = end.value(target: ends.second, time: time)
        return ends as? V
    }
}

/// 말풍선, 카드, 알림이 함께 쓰는 모양. 짧은 변의 36%만큼 둥글고 `Round.large` 를 넘지 않는다.
public nonisolated struct Bubble: InsettableShape {
    private var amount: CGFloat = 0

    public init() {}

    public func path(in rect: CGRect) -> Path {
        let radius = min(Round.large, min(rect.width, rect.height) * 0.36)
        let inner = rect.insetBy(dx: amount, dy: amount)
        return Path(roundedRect: inner, cornerRadius: max(0, radius - amount), style: .circular)
    }

    public func inset(by amount: CGFloat) -> Bubble {
        var copy = self
        copy.amount += amount
        return copy
    }
}

public extension Shape where Self == Bubble {
    /// 말풍선 모양.
    static var bubble: Bubble { Bubble() }
}
