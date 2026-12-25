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
    private static let edge: CGFloat = 12
    /// 쓰는 칸 위의 빈 곳. 글을 쓰는 동안 물방울은 칸의 윗변까지를 제 방으로 보고 그 가운데에 앉는다.
    private static let lip: CGFloat = 22

    init(top: CGFloat, radius: CGFloat, gap: CGFloat, rows: CGFloat, answerMost: CGFloat) {
        (self.top, self.radius, self.gap, self.rows, self.answerMost) = (top, radius, gap, rows, answerMost)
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
        let height = phone.size.height + (phone.isTyping ? Self.lip : 0), scale = min(1.25, phone.size.width / 370)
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
