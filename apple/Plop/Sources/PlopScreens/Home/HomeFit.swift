import Foundation

/// 첫 화면의 자리 나누기. 위에서부터 물방울, 답, 줄.
///
/// 답이 나와도 줄은 되도록 그 자리에 있다: 물방울이 먼저 올라가고, 모자라면 작아지고, 그래도 모자랄 때만 줄이 밀린다.
nonisolated struct HomeFit: Equatable {
    /// 물방울 위의 빈 곳.
    let top: CGFloat
    let radius: CGFloat
    /// 물방울 아래부터 줄까지. 답은 이 안에 놓인다.
    let gap: CGFloat
    /// 줄이 쓸 수 있는 높이.
    let rows: CGFloat
    /// 답이 이보다 길면 그 안에서 구른다.
    let answerMost: CGFloat

    /// 물방울과 답 사이, 답과 줄 사이.
    static let over: CGFloat = 20, under: CGFloat = 16
    static let least: CGFloat = 34
    private static let edge: CGFloat = 12

    /// rows 는 줄들이 다 보이려면 드는 높이, answer 는 답의 높이(없으면 0).
    init(height: CGFloat, largest: CGFloat, rows wanted: CGFloat, answer: CGFloat) {
        let height = max(height, 1), hasRows = wanted > 0
        // 줄이 많으면 물방울이 작아지고, 가장 작아져도 넘치면 줄이 구른다
        let free = max(height - wanted, Self.least * 2 + 48)
        let whole = min(largest * 2, max(Self.least * 2, free * (hasRows ? 0.52 : 0.67)))
        let slack = max(0, free - whole), rest = max(Self.edge, slack * 0.42)
        let start = hasRows ? min(height, rest + whole + min(64, max(18, slack * 0.34))) : height
        let taken = answer > 0 ? Self.over + answer + Self.under : 0
        let side = answer > 0 ? min(whole, max(Self.least * 2, start - Self.edge - taken)) : whole
        top = answer > 0 ? max(Self.edge, min(rest + (whole - side) / 2, start - taken - side)) : rest
        radius = side / 2
        gap = max(start - top - side, taken)
        rows = max(0, height - top - side - gap)
        answerMost = max(60, height - Self.edge - Self.least * 2 - Self.over - Self.under - (hasRows ? min(wanted, 72) : 0))
    }
}
