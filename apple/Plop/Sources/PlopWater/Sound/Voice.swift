import Foundation

/// 물에서 일어난 일이 어떤 소리로, 얼마나 크게 나는지 정한다.
/// 물소리는 한 번에 하나이고, 눈에 보이는 움직임만큼만 크다.
nonisolated struct Voice: Sendable {
    enum Name: String, CaseIterable, Sendable { case burst, pinch, drip, join, gulp, done, land, send, answer }
    struct Sound: Sendable, Equatable {
        let name: Name
        /// 0 보다 크면 울리던 소리를 이만큼(초)에 거두고 낸다.
        let cut: Double
        /// 제 크기에서 줄일 만큼.
        let decibels: Double
    }

    private static let gap = 0.02, fade = 0.03, tapGap = 0.09   // 소리 사이의 틈, 거두는 시간, 손으로 친 소리끼리의 틈
    private static let least = 0.05, perHalf = 5.0              // 이보다 작은 일은 소리가 없고, 움직임이 반이면 5dB 작다
    private static let sentLevel = -5.0

    /// 맡긴 방울과 돌아온 방울은 몸짓마다 한 번만 큰 소리로 들어온다.
    private var isMainJoin = false
    private var last: (at: Double, length: Double, rank: Int)?

    /// time 은 지금, length 는 그 소리의 길이.
    mutating func hear(_ item: Mind.Felt, at time: Double, length: (Name) -> Double) -> Sound? {
        switch item {
        case .scene(let scene):
            isMainJoin = scene == .sending || scene == .finishing
            return nil
        case .hand: return nil
        case .sent: return pass(.send, Self.sentLevel, time, length)
        case .opened: return pass(.answer, 0, time, length)
        case .tapped(let gesture): return pass(.burst, Self.level(.burst, Self.size(of: gesture)), time, length, isHand: true)
        case .cue(let cue, let strength, _, let radius, let scene, _):
            guard strength >= Self.least, ![.working, .idle, .asking, .hearing].contains(scene), let name = name(cue, scene) else { return nil }
            return pass(name, Self.level(name, Self.size(name, cue, strength, radius)), time, length)
        }
    }

    private mutating func name(_ cue: Cue, _ scene: Situation) -> Name? {
        switch cue {
        case .tap, .touch: return nil
        case .snap: return scene == .trail ? .drip : .pinch
        case .seat, .land: return .land
        case .join:
            guard isMainJoin else { return .join }
            isMainJoin = false
            return scene == .sending ? .gulp : .done
        }
    }

    /// 울리던 소리보다 앞서야 새 소리가 난다.
    private mutating func pass(_ name: Name, _ decibels: Double, _ time: Double, _ length: (Name) -> Double, isHand: Bool = false) -> Sound? {
        var isRinging = false
        if let last, time < last.at + last.length + Self.gap {
            isRinging = true
            if Self.rank(name) <= last.rank, !isHand || time - last.at < Self.tapGap { return nil }
        }
        last = (time, length(name), Self.rank(name))
        return Sound(name: name, cut: isRinging ? Self.fade : 0, decibels: decibels)
    }
    private static func rank(_ name: Name) -> Int {
        switch name {
        case .drip: 1
        case .land: 3
        case .pinch: 4
        case .join: 5
        case .send, .gulp, .answer: 6
        case .burst: 7
        case .done: 8
        }
    }

    /// 만졌을 때 몸이 실제로 움직인 크기.
    static func size(of gesture: Gesture) -> Double {
        switch gesture {
        case .burstPair, .burstWide: 0.62
        case .burstLate: 0.56
        case .burstOne: 0.48
        case .touchRipple: 0.38
        case .touchTickle: 0.52
        case .touchBounce: 0.66
        case .touchSpread: 0.29
        default: 0.3
        }
    }
    /// 눈에 보이는 움직임의 크기. radius 는 큰 물방울이 62 일 때로 맞춘 방울의 반지름.
    private static func size(_ name: Name, _ cue: Cue, _ strength: Double, _ radius: Double) -> Double {
        switch name {
        case .gulp, .done: (1 + 8.5 * strength) / 9
        case .join: strength / 0.35
        case .drip: strength / 0.7
        default: cue == .land ? 1 : strength * radius / 20
        }
    }
    private static func level(_ name: Name, _ size: Double) -> Double {
        let low = switch name { case .done: -6.0; case .pinch, .land: -8.0; default: -12.0 }
        return max(low, min(0, perHalf * log2(max(size, 0.01))))
    }
}
