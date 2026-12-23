import Foundation

/// 자리와 방향. y 는 아래로 커진다.
typealias Point = SIMD2<Double>

nonisolated extension SIMD2<Double> {
    init(angle: Double) { self.init(cos(angle), sin(angle)) }
    var length: Double { (x * x + y * y).squareRoot() }
    var angle: Double { atan2(y, x) }
}

nonisolated extension Double {
    func held(_ low: Double, _ high: Double) -> Double { self < low ? low : (self > high ? high : self) }
    /// 0 과 1 사이로.
    var capped: Double { held(0, 1) }
    /// 천천히 떠나 천천히 닿는다.
    var eased: Double { let u = capped; return u * u * (3 - 2 * u) }
    /// 올랐다가 제자리로 내려온다.
    var hump: Double { sin(.pi * capped) }
    /// 버티며 늘어난다: 처음엔 쑥, 갈수록 더디게.
    var strained: Double { let u = capped; return (u * 2.2).eased * 0.28 + (1 - pow(1 - u, 2.4)) * 0.72 }
    /// 들어가서 머물다 돌아온다.
    func lingering(in a: Double, out b: Double) -> Double { (self / a).eased * (1 - ((self - b) / (1 - b)).eased) }
    /// 이 값만큼 간 a 와 b 사이.
    func between(_ a: Double, _ b: Double) -> Double { a + (b - a) * self }
}

nonisolated extension SIMD where Scalar == Double {
    /// 한도 가까이에서 점점 버틴다. 아무리 세게 끌어도 물이 찢어지거나 우그러지지 않는다.
    func resisted(from a: Double, to b: Double) -> Self {
        let size = (self * self).sum().squareRoot()
        guard size > a else { return self }
        return self * ((a + (b - a) * (1 - exp(-(size - a) / (b - a)))) / size)
    }
}

/// 늘 흐르는 잔흔들림. 같은 때 같은 결이면 늘 같은 값이다.
nonisolated func drift(_ time: Double, _ strand: Double) -> Double {
    0.5 * sin(time * 0.73 + strand * 1.7) + 0.3 * sin(time * 1.37 + strand * 4.1) + 0.2 * sin(time * 2.3 + strand * 2.9)
}

/// 씨앗이 같으면 늘 같은 차례로 나오는 주사위.
nonisolated struct Dice: Sendable {
    private var state: Int
    init(seed: Int) { state = max(1, abs(seed % 2_147_483_647)) }

    mutating func roll() -> Double {
        state = state * 16807 % 2_147_483_647
        return Double(state) / 2_147_483_647
    }
    mutating func between(_ a: Double, _ b: Double) -> Double { a + roll() * (b - a) }
    mutating func pick(_ count: Int) -> Int { Int(roll() * Double(count)) }
    mutating func side() -> Double { roll() < 0.5 ? -1 : 1 }
}
