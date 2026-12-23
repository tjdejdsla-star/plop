/// 한 벌을 다 쓰기 전에는 같은 것이 다시 나오지 않고, 벌이 바뀔 때도 잇달아 같은 것이 나오지 않는다.
nonisolated struct Deck<Card: Equatable & Sendable>: Sendable {
    private let all: [Card]
    private var left: [Card] = [], last: Card?

    init(_ all: [Card]) { self.all = all }

    /// 어울리는 것 하나를 뽑는다.
    mutating func draw(_ dice: inout Dice, where isFit: (Card) -> Bool = { _ in true }) -> Card? {
        if !left.contains(where: isFit) {
            left = all
            for i in stride(from: left.count - 1, to: 0, by: -1) { left.swapAt(i, dice.pick(i + 1)) }
            if left.count > 1, left[0] == last { left.append(left.removeFirst()) }
        }
        guard let i = left.firstIndex(where: isFit) else { return nil }
        last = left.remove(at: i)
        return last
    }
}

/// 때마다 고를 몸짓들.
nonisolated struct Decks: Sendable {
    private var gestures: [Situation: Deck<Gesture>] = [:]
    /// 처음 만졌을 때와, 방울이 나와 있을 때 또 만졌을 때.
    var burst = Deck([Gesture.burstPair, .burstWide, .burstLate, .burstOne])
    var again = Deck([Gesture.touchRipple, .touchTickle, .touchBounce, .touchSpread])
    var ears = Deck(Ear.Kind.allCases), speeches = Deck(Speech.Kind.allCases), returns = Deck(Engine.Return.allCases)

    init() { for situation in Situation.allCases { gestures[situation] = Deck(Gesture.all(in: situation)) } }

    mutating func draw(_ situation: Situation, _ dice: inout Dice, where isFit: (Gesture) -> Bool = { _ in true }) -> Gesture? {
        gestures[situation]?.draw(&dice, where: isFit)
    }
}
