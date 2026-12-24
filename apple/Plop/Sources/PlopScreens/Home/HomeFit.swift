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
    /// 줄이 있을 때 물방울이 남은 자리에서 차지하는 몫.
    private static let share: CGFloat = 0.52

    /// 놓을 줄 수. 물방울이 이 화면의 주인공이라, 일이 많아도 물방울이 작아지는 대신 줄을 줄인다.
    static func most(height: CGFloat, largest: CGFloat, row: CGFloat, others: CGFloat) -> Int {
        let room = height - largest * 2 * 0.95 / share - others
        return min(6, max(3, Int(room / max(row, 1))))
    }

    /// rows 는 줄들이 다 보이려면 드는 높이, answer 는 답의 높이(없으면 0).
    init(height: CGFloat, largest: CGFloat, rows wanted: CGFloat, answer: CGFloat) {
        let height = max(height, 1), hasRows = wanted > 0
        // 줄이 많으면 물방울이 작아지고, 가장 작아져도 넘치면 줄이 구른다
        let free = max(height - wanted, Self.least * 2 + 56)
        let whole = min(largest * 2, max(Self.least * 2, free * (hasRows ? Self.share : 0.67)))
        let slack = max(0, free - whole), rest = max(Self.edge, slack * 0.42)
        let start = hasRows ? min(height, rest + whole + min(64, max(28, slack * 0.34))) : height
        let taken = answer > 0 ? Self.over + answer + Self.under : 0
        let side = answer > 0 ? min(whole, max(Self.least * 2, start - Self.edge - taken)) : whole
        top = answer > 0 ? max(Self.edge, min(rest + (whole - side) / 2, start - taken - side)) : rest
        radius = side / 2
        gap = max(start - top - side, taken)
        rows = max(0, height - top - side - gap)
        answerMost = max(60, height - Self.edge - Self.least * 2 - Self.over - Self.under - (hasRows ? min(wanted, 72) : 0))
    }

    /// 아이폰의 첫 화면에 무엇이 놓이나.
    struct Phone {
        /// 머리줄과 쓰는 칸 사이의 빈 곳.
        let size: CGSize
        /// 쓰는 칸과 아래 탭이 덮는 높이.
        let dock: CGFloat
        let lines: Int
        let hasPill: Bool
        /// 묶음 하나를 펼쳤다.
        let isOpen: Bool
        let isTyping: Bool
        let answer: CGFloat
    }

    /// 물방울은 줄이 적으면 크고, 줄이 넘치면 위에 작게 남아 줄만 그 아래에서 구른다.
    /// 물방울이 놓이는 네모(box)의 지름은 0.84, 높이는 0.92 만큼이다.
    init(phone: Phone) {
        let height = phone.size.height, scale = min(1.25, phone.size.width / 370)
        let big = (155 * scale).rounded(), small = (90 * scale).rounded()
        let pill: CGFloat = phone.hasPill ? 64 : 0, wanted = CGFloat(phone.lines) * 66 + 18
        var box = big, above: CGFloat, below: CGFloat
        if phone.isTyping {
            box = min(big, max(1, (height * 0.67).rounded(.down)))
            let slack = max(0, height - box * 0.92)
            above = max(0, (slack / 2 - min(10, box * 0.065)).rounded())
            below = slack - above
        } else if phone.lines == 0, !phone.hasPill, phone.answer == 0 {
            above = max(90, ((height + phone.dock) * 0.4 - box * 0.46).rounded())
            below = max(0, height - above - box * 0.92)
        } else {
            let isOver = wanted > max(200 - phone.dock, height - small - 32 - pill - 18)
            let free = isOver ? small + 32 : max(small + 32, height - wanted - pill - 30)
            box = min(big, max(small, (free / 2).rounded()))
            above = max(12, ((free - box) / 2).rounded())
            below = max(isOver ? 30 : 18, free - box - above)
            if phone.isOpen {
                box = min(phone.answer > 0 ? small : box, small + 28)
                (above, below) = (16, 46 - (box - small) * 0.92)
            }
        }
        let least = min(small, box), kept: CGFloat = phone.lines > 0 && !phone.isTyping ? 72 : 0
        if phone.answer > 0 {
            // 물방울이 먼저 올라가고, 모자라면 작아지고, 그래도 모자랄 때만 줄이 밀린다
            let need = Self.over + phone.answer + 14, room = above + below
            if need <= room - Self.edge {
                above = min(above, room - need)
                below = 14 + room - need - above
            } else {
                let lack = need + Self.edge - room, whole = box
                box = max(least, (whole - lack / 0.92).rounded(.down))
                (above, below) = (Self.edge, 14 + max(0, (whole - box) * 0.92 - lack))
            }
        }
        top = above + box * 0.04
        radius = box * 0.42
        gap = box * 0.04 + below + (phone.answer > 0 ? Self.over + phone.answer : 0)
        rows = max(0, height - top - radius * 2 - gap)
        answerMost = max(60, height - (phone.isTyping ? 0 : pill) - Self.edge - least * 0.92 - 34 - kept)
    }
}
