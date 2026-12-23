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
    public static let card: CGFloat = pick(16, 20)
}

/// 높이와 너비 가운데 여러 곳이 함께 쓰는 것.
public nonisolated enum Extent {
    /// 한 줄짜리 줄.
    public static let row: CGFloat = pick(40, 48)
    /// 둘째 줄이 있는 줄.
    public static let rowTall: CGFloat = pick(54, 62)
    /// 위 막대.
    public static let bar: CGFloat = pick(48, 52)
    /// 손가락이나 마우스가 닿는 가장 작은 크기.
    public static let touch: CGFloat = pick(28, 44)
    /// Mac 왼쪽 메뉴.
    public static let rail: CGFloat = 68
    /// 홈 본문.
    public static let home: CGFloat = 760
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
        .easeOut(duration: 0.14), .spring(response: 0.34, dampingFraction: 0.84)
    )
    /// 옮겨 가는 판의 앞선 끝과 따라가는 끝. 둘의 차이만큼 물방울처럼 늘어났다 모인다.
    static let lead: Animation = .spring(response: pick(0.2, 0.26), dampingFraction: 0.86)
    static let trail: Animation = .spring(response: pick(0.27, 0.36), dampingFraction: 0.9)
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
