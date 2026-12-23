import Foundation

/// 겉면이 둥근 공에서 벗어난 만큼. 물방울이 떠는 결을 둘째 것과 셋째 것까지만 센다.
nonisolated struct Shape: Sendable {
    /// 늘어남과 눌림. 다섯만 쓴다.
    var long = SIMD8<Double>.zero
    /// 한쪽이 무거움.
    var heavy = SIMD4<Double>.zero

    /// 그 방향으로 늘인다. 0 보다 작으면 누른다.
    mutating func stretch(_ a: Double, _ way: Point) { long += Self.stretched(a, way.x, way.y, 0) }
    /// 화면 쪽에서 누르거나 당긴다.
    mutating func stretchDeep(_ a: Double) { long += Self.stretched(a, 0, 0, 1) }
    /// 그 방향이 무거워진다.
    mutating func tip(_ a: Double, _ g: Double) {
        heavy += SIMD4(0.625 * a * cos(3 * g), 0.625 * a * sin(3 * g), -0.375 * a * sin(g), -0.375 * a * cos(g))
    }

    static func stretched(_ a: Double, _ x: Double, _ y: Double, _ z: Double) -> SIMD8<Double> {
        let s = 1.5 * a
        return SIMD8(s * (x * x - y * y) / 2, s * x * y, a * (z * z - (x * x + y * y) / 2), s * x * z, s * y * z, 0, 0, 0)
    }

    /// 겉면까지의 거리를 반지름으로 나눈 값. way 는 길이 1. 그리는 쪽(Water.metal)의 겉면과 같은 식이다.
    func reach(_ x: Double, _ y: Double, _ z: Double) -> Double {
        var d = long[0] * (x * x - y * y) + long[1] * 2 * x * y + long[2] * 1.5 * (z * z - 0.3333) + 2 * z * (long[3] * x + long[4] * y)
        d = 1 / max(1 - Tuning.Shape.give * d, 0.2).squareRoot()
        d += heavy[0] * x * (x * x - 3 * y * y) + heavy[1] * y * (3 * x * x - y * y)
        return d + (heavy[2] * y + heavy[3] * x) * (5 * z * z - 1)
    }

    /// 늘거나 눌려도 물의 양이 그대로이게 반지름에 곱할 값.
    static func swell(_ q: SIMD8<Double>) -> Double {
        let g = Tuning.Shape.give
        let x = 1 - g * (q[0] - 0.5 * q[2]), y = 1 - g * (-q[0] - 0.5 * q[2]), z = 1 - g * q[2]
        let p = -g * q[1], s = -g * q[3], r = -g * q[4]
        let box = x * (y * z - r * r) - p * (p * z - r * s) + s * (p * r - y * s)
        return pow(box.held(0.12, 3), 1.0 / 6)
    }
}
