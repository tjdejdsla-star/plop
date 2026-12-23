import Foundation

/// 맡긴 글이 글 칸에서 떠올라 그 위의 한 방울로 모인다. 글자가 녹아들수록 방울이 커지고, 다 녹으면 곧장 떠난다.
nonisolated struct Letters: Sendable {
    /// 글자 하나가 글 칸에 놓여 있던 자리와, 몇 번째 낱말인지.
    struct Letter: Sendable { let at: Point, word: Int }
    /// 지금의 글자 하나. size 는 줄어든 만큼, width 는 빨려 들며 옆으로 늘어난 만큼.
    struct Look: Sendable { let at: Point, size: Double, width: Double, ink: Double }

    private static let wait = 0.08, quick = 900.0       // 떠오르기 전의 한 박자와 나아가는 빠르기
    private static let way = 200.0, gap = 14.0          // 글자 하나가 가는 길과, 뒤따르는 낱말과의 사이
    private static let melted = 0.72                    // 길을 이만큼 가면 녹아서 보이지 않는다
    private static let above = 34.0                     // 방울이 맺히는 높이(글 칸 위)와 글자가 넘어가는 언덕

    private let all: [Letter], last: Double
    private let middle: Point
    /// 글 칸이 옮겨 간 만큼과, 방울이 맺히는 자리.
    private var moved = Point.zero, place: Point
    private(set) var at: Point, radius = 0.0
    private var speed = Point.zero, growth = 0.0
    private var time = 0.0, gone = -way

    /// top 은 글 칸의 윗변. 글자의 자리를 모르면 home 아래에서 방울만 맺힌다.
    init(_ letters: [Letter], top: Double, home: Double) {
        all = letters.isEmpty ? [Letter(at: Point(home, top + 20), word: 0)] : letters
        last = Double(all.map(\.word).max() ?? 0) * Self.gap
        let low = all.map(\.at).reduce(all[0].at, pointwiseMin), high = all.map(\.at).reduce(all[0].at, pointwiseMax)
        middle = (low + high) / 2
        place = Point(middle.x, top - Self.above)
        at = place + Point(0, 4)
    }

    /// 자판이 내려가며 글 칸이 옮겨지면 함께 간다.
    mutating func move(by off: Point) {
        moved += off
        place += off
    }

    /// 한 걸음 모인다. 다 녹았으면 참.
    mutating func step() -> Bool {
        time += Tuning.dt
        if time > Self.wait {
            let part = ((gone + Self.way) / max(240, last + Self.way)).capped
            gone += Self.quick * (0.8 + 0.45 * part) * min(1, 0.25 + (time - Self.wait) / 0.12) * Tuning.dt
        }
        let inside = all.reduce(0) { $0 + (progress($1) >= Self.melted ? 1 : 0) }
        let goal = inside > 0 ? 5 + 2.5 * Double(inside).squareRoot() : 3
        speed += (120 * (place - at) - 14 * speed) * Tuning.dt
        at += speed * Tuning.dt
        growth += (190 * (goal - radius) - 18 * growth) * Tuning.dt
        radius = max(0, radius + growth * Tuning.dt)
        return inside == all.count
    }

    private func progress(_ letter: Letter) -> Double { ((gone - Double(letter.word) * Self.gap + Self.way) / Self.way).capped }

    /// 글자마다의 지금 모습. 받은 차례 그대로다.
    func looks(_ show: (Int, Look) -> Void) {
        let ball = max(radius, 4)
        for (i, letter) in all.enumerated() {
            let from = letter.at + moved, u = progress(letter), e = u.eased, off = letter.at - middle
            let to = at + Point((off.x * 0.3).held(-0.7 * ball, 0.7 * ball), (off.y * 0.2).held(-0.5 * ball, 0.5 * ball))
            let over = Point((from.x + to.x) / 2, min(from.y, to.y) - Self.above)
            let now = from * ((1 - e) * (1 - e)) + over * (2 * e * (1 - e)) + to * (e * e), far = (now - at).length
            let ink = u > 0 ? (1 - ((u - 0.22) / 0.5).eased) * ((far - 0.9 * ball) / 34).eased : 1
            show(i, Look(at: now, size: 1 - 0.42 * (u / 0.9).eased, width: u > 0 ? 1.4 - 0.4 * ((far - ball) / 30).eased : 1, ink: ink))
        }
    }
}
