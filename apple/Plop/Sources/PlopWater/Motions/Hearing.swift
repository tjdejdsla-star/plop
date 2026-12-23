import Foundation

/// 듣는 모습.
nonisolated struct Ear: Sendable {
    /// 귀 기울이기, 글자마다 톡, 가까이 듣기, 맞장구, 가만히 듣기, 쫑긋.
    enum Kind: CaseIterable, Sendable { case lean, tap, near, agree, hush, perk }
    /// 지금 듣는 모습. 듣지 않으면 nil.
    var kind: Kind?
    var count = 0
    /// 가까이 듣기: 바라는 가까움과 지금 가까움.
    var want = 0.0, near = 0.0, nearing = 0.0
}

/// 듣는 중: 글자 하나가 들어올 때마다 답한다.
nonisolated extension Engine {
    mutating func startHearing(_ kind: Ear.Kind) {
        ear = Ear(kind: kind)
        situation = .hearing
        switch kind {
        case .lean: also(.pose(.lean))
        case .near: also(.pose(.near))
        case .hush: also(.pose(.hushed))
        case .perk: also(.perk)
        case .tap, .agree: break
        }
    }

    /// 글자 하나를 들었다. isSpace 는 낱말이 끝났다는 뜻.
    mutating func hearLetter(isSpace: Bool) {
        switch ear.kind {
        case .lean:
            press(dice.between(-0.15, 0.15), 0.72, 2.9, 0.17)
            push(0, 10)
            kick(-0.18)
        case .tap:
            let g = dice.between(0, 2 * .pi), at = Point(angle: g) * dice.between(0.1, 0.7)
            press(at.x, at.y, 5, 0.16)
            kick(-0.42, g)
            push(at.x * 9, at.y * 9)
        case .near:
            guard isSpace else { press(dice.between(-0.12, 0.12), 0.7, 1.7, 0.13); return }
            ear.want = min(3, ear.want + 1)
            kickDeep(0.7)
            plop(0, 0.5, 3.6, 0.2)
        case .agree:
            guard isSpace else { press(dice.between(-0.2, 0.2), 0.6, 1.9, 0.14); return }
            also(ear.count % 2 == 1 ? .beat(0.065, over: 0.30) : .nod(0.55, slow: 0.55))
            ear.count += 1
        case .hush: press(0, 0.8, 1.1, 0.1)
        case .perk:
            defer { if !isSpace { ear.count += 1 } }
            guard isSpace || ear.count % 4 == 0 else { return }
            kick(0.8)
            push(0, -9)
            press(0, 0.62, 3.6, 0.16)
        case nil: break
        }
    }

    mutating func stopHearing() {
        releasePoses()
        switch ear.kind {
        case .tap: kick(1.1)
        case .near: kick(1.3)
        case .agree: also(.nod(0.85, slow: 0.8))
        case .hush: also(.nudge)
        case .lean, .perk, nil: break
        }
        ear.kind = nil
    }

    mutating func comeNear(_ b: Double) {
        ear.nearing += (60 * (ear.want - ear.near) - 9.5 * ear.nearing) * Tuning.dt
        ear.near += ear.nearing * Tuning.dt
        wish.size += 0.055 * ear.near * b
        wish.depth -= 17 * ear.near * b
        wish.offset.y += 3.5 * ear.near * b
    }

    mutating func perk(_ c: inout Cursor) -> Bool {
        if let (u, _) = c.during(0.13) {
            stretch(-0.06 * u.eased)
            wish.offset.y += 5 * u.eased
            return false
        }
        if c.once() { push(0, -80); kick(2.0) }
        if c.waits(0.22) { return false }
        if ear.kind == .perk { also(.pose(.perked)) }
        return true
    }

    mutating func nudge(_ c: inout Cursor) -> Bool {
        if c.waits(0.10) { return false }
        kick(1.9)
        push(0, -20)
        plop(0, 0.2, 6, 0.28)
        return true
    }
}
