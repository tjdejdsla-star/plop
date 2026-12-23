import Foundation

/// 쉬는 중과 내 차례.
nonisolated extension Engine {
    /// 꾸벅: 동그란 채로 스르르 가라앉다가 퐁 떠오른다. 한 번 얕게, 한 번 깊게.
    mutating func drowse(_ c: inout Cursor) -> Bool {
        for isDeep in 0..<2 {
            let d = isDeep == 1 ? 1 : 0.6
            if let (u, _) = c.during(1.75 * d) {
                let b = pow(u.eased, 1.5) * d
                wish.offset.y += 24 * b
                wish.depth -= 10 * b
                wish.size += 0.03 * b
                wish.gloss.y += 0.22 * b
                return false
            }
            if c.once() {
                push(0, -96 * d)
                kick(1.9 * d)
                if isDeep == 1 { plop(0, -0.45, 5, 0.18) }
            }
            if c.waits(isDeep == 1 ? 0.2 : 0.55) { return false }
        }
        return settles(&c, 1.5)
    }

    /// 여기저기 저 혼자 물결이 인다.
    mutating func rippleAlone(_ c: inout Cursor) -> Bool {
        for i in 0..<3 {
            let at = i == 0 ? Point(-0.3, -0.25) : i == 1 ? Point(0.35, 0.2) : Point(0, 0.45)
            if c.once() {
                plop(at.x, at.y, 10, 0.12)
                kick(-0.55, at.angle)
                push(at.x * 10, at.y * 10)
            }
            let gap = c.note(dice.between(0.6, 0.95))
            if c.waits(gap) { return false }
        }
        return settles(&c, 1)
    }

    /// 부르르: 움츠렸다가 물기를 턴다. 떨림은 갈수록 빨라지고 잦아든다.
    mutating func shake(_ c: inout Cursor) -> Bool {
        if let (u, _) = c.during(0.38) {
            let b = u.strained
            stretch(-0.06 * b)
            wish.offset.y += 7 * b
            wish.size -= 0.03 * b
            return false
        }
        if c.once() { push(0, -30) }
        if let (u, t) = c.during(1.05) {
            let b = (u / 0.14).eased * pow(1 - u, 1.1), beat = 2 * .pi * (3.3 * t + 0.5 * t * t)
            stretch(0.13 * b * sin(beat), .pi / 4)
            tip(0.012 * b * sin(beat - 1.1), -0.6)
            wish.offset.x += 2.2 * b * sin(beat)
            return false
        }
        if c.once() { kick(1.2) }
        return settles(&c, 1.4)
    }

    /// 골골: 부푼 채로 잔잔히 떤다.
    mutating func purr(_ c: inout Cursor) -> Bool {
        if let (u, t) = c.during(3.4) {
            let b = u.lingering(in: 0.18, out: 0.80) * (0.62 + 0.38 * sin(t * 3.7 - 1))
            press(0, 0.55, 0.30 * b * sin(t * 2 * .pi * 4.5), 0.30)
            wish.size += 0.062 * b
            wish.offset.y += 7 * b
            wish.gloss.y += 0.12 * b
            return false
        }
        if c.once() { kick(0.9) }
        return settles(&c, 1.1)
    }

    /// 잠꼬대: 가라앉아 자다가 움찔움찔.
    mutating func dream(_ c: inout Cursor) -> Bool {
        if c.once() { also(.pose(.doze)) }
        if c.waits(0.75) { return false }
        for i in 0..<3 {
            let a = i == 0 ? 1 : i == 1 ? 0.55 : 0.95
            if c.once() {
                let g = dice.between(0, 2 * .pi), way = Point(angle: g)
                kick(1.8 * a, g)
                kickTip(0.8 * a, g)
                push(way.x * 34 * a, way.y * 34 * a)
                plop(way.x * 0.5, way.y * 0.5, 4.6 * a, 0.16)
            }
            if c.waits(i == 0 ? 0.75 : i == 1 ? 0.17 : 1.15) { return false }
        }
        if c.once() { releasePoses() }
        return settles(&c, 1.5)
    }

    /// 똑똑: 화면을 두 번 두드린다.
    mutating func knock(_ c: inout Cursor) -> Bool {
        for i in 0..<2 {
            let f = i == 0 ? 0.8 : 1.12
            if let (u, _) = c.during(0.12) {
                wish.size -= 0.035 * u.eased * f
                wish.depth += 12 * u.eased * f
                return false
            }
            if c.once() { kickDeep(2.1 * f); plop(0, 0.18, 4.6 * f, 0.3) }
            if let (u, _) = c.during(0.25) {
                let b = pow(u, 0.62).hump
                wish.size += 0.19 * b * f
                wish.depth -= 36 * b * f
                wish.offset.y -= 3 * b
                return false
            }
        }
        return settles(&c, 1.8)
    }

    /// 물결로 부르기: 아래에서 위로 세 번, 갈수록 크게.
    mutating func beckon(_ c: inout Cursor) -> Bool {
        for i in 0..<3 {
            let f = 1 + 0.32 * Double(i)
            if let (u, _) = c.during(0.14) {
                stretch(-0.05 * u.eased * f)
                wish.offset.y += 4 * u.eased * f
                return false
            }
            if c.once() {
                plop(0, 0.62, 3.7 * f, 0.24)
                push(0, -26 * f)
                kick(-1.0 * f)
            }
            if let (u, _) = c.during(0.44) {
                let b = pow(u, 0.7).hump
                wish.size += 0.024 * f * b
                wish.depth -= 9 * f * b
                return false
            }
        }
        return settles(&c, 1.6)
    }
}
