import Foundation

/// 큰 물방울의 겉면에 이는 물결. 네모 칸에서 파동을 풀고, 둥근 가장자리에서 되돌아온다.
nonisolated struct Ripples: Sendable {
    /// 한 줄의 칸. 칸 전체가 덮는 너비는 반지름의 2.4배.
    static let side = 72
    static let span = 2.4

    private var height = [Float](repeating: 0, count: side * side)
    private var speed = [Float](repeating: 0, count: side * side)
    /// 지금 일렁이는 세기.
    private(set) var energy = 0.0
    private let pond = Pond()

    var isStill: Bool { energy < Tuning.Ripple.still }

    /// 겉면의 그 자리(반지름 기준)를 누른다.
    mutating func press(_ at: Point, depth: Double, width: Double) {
        let grid = Double(Self.side), size = max(width, Tuning.Ripple.narrowest) / Self.span * grid
        let depth = depth * Tuning.Ripple.depth / (1 + Tuning.Ripple.crowd * energy.squareRoot())
        let mid = (at + Self.span / 2) / Self.span * grid, reach = (size * 3).rounded(.up)
        energy = max(energy, 1e-4)
        let low = pointwiseMax(Point(1, 1), (mid - reach).rounded(.down)), high = pointwiseMin(Point(grid - 1, grid - 1), mid + reach)
        guard low.x < high.x, low.y < high.y else { return }
        // 누른 모양은 가로와 세로의 곱이라 칸마다 셈할 것이 적다.
        let columns = Int(low.x)..<Int(high.x.rounded(.up))
        for y in Int(low.y)..<Int(high.y.rounded(.up)) {
            let dy = (Double(y) + 0.5 - mid.y) / size, row = depth * exp(-dy * dy / 2)
            for x in columns {
                let dx = (Double(x) + 0.5 - mid.x) / size
                speed[y * Self.side + x] -= Float(row * exp(-dx * dx / 2) * (1 - (dx * dx + dy * dy) / 2))
            }
        }
    }

    mutating func calm(_ keep: Double) {
        guard energy > 0 else { return }
        for i in height.indices { height[i] *= Float(keep); speed[i] *= Float(keep) }
        if keep == 0 { energy = 0 }
    }

    mutating func step() {
        guard !isStill else { return }
        energy = Double(Self.flow(&height, &speed, pond)) / Double(Self.side * Self.side)
    }

    /// 그 자리(반지름 기준)의 높이. 물 밖은 가장 가까운 가장자리의 높이로 친다.
    func height(_ at: Point) -> Double {
        let far = at.length, edge = 30.2 / Double(Self.side) * Self.span, inside = far > edge ? at / far * edge : at
        let p = (inside + Self.span / 2) / Self.span * Double(Self.side) - 0.5, low = p.rounded(.down), f = p - low
        let i = Int(low.y) * Self.side + Int(low.x)
        let top = f.x.between(Double(height[i]), Double(height[i + 1]))
        return f.y.between(top, f.x.between(Double(height[i + Self.side]), Double(height[i + Self.side + 1])))
    }

    /// 한 걸음 흐르고, 빠르기의 제곱을 모두 더해 준다.
    private static func flow(_ height: inout [Float], _ speed: inout [Float], _ pond: Pond) -> Float {
        let dt = Float(Tuning.dt), cells = Tuning.Ripple.speed / span * Double(side)
        let stiff = Float(cells * cells * Tuning.dt), keep = Float(1 - Tuning.Ripple.drag * Tuning.dt)
        let thick = Float(Tuning.Ripple.thick) * dt, settle = Float(Tuning.Ripple.keep)
        var total = Lane.zero
        height.withUnsafeMutableBytes { h in
            speed.withUnsafeMutableBytes { v in
                pond.walls.withUnsafeBytes { w in
                    for at in pond.lanes {
                        let now = (v.lane(at) + stiff * bend(h, at, w)) * keep
                        v.storeBytes(of: now * w.wall(at, 0), toByteOffset: at * 4, as: Lane.self)
                    }
                    for at in pond.lanes {
                        let now = v.lane(at), next = (h.lane(at) + now * dt + bend(v, at, w) * thick) * settle
                        h.storeBytes(of: next * w.wall(at, 0), toByteOffset: at * 4, as: Lane.self)
                        total += now * now
                    }
                }
            }
        }
        return total.sum()
    }

    /// 네 이웃보다 얼마나 낮은가. 물 밖의 이웃은 제 높이로 쳐서 물결이 가장자리에서 되돌아온다.
    @inline(__always)
    private static func bend(_ h: UnsafeMutableRawBufferPointer, _ at: Int, _ w: UnsafeRawBufferPointer) -> Lane {
        let here = h.lane(at)
        let across = (h.lane(at - 1) - here) * w.wall(at, 1) + (h.lane(at + 1) - here) * w.wall(at, 2)
        return across + (h.lane(at - side) - here) * w.wall(at, 3) + (h.lane(at + side) - here) * w.wall(at, 4)
    }
}

private typealias Lane = SIMD8<Float>

/// 물결이 이는 둥근 자리. 한 번만 셈해 둔다.
private nonisolated final class Pond: Sendable {
    /// 여덟 칸씩 묶은 자리의 첫 칸.
    let lanes: [Int]
    /// 칸마다 다섯: 물인가, 왼쪽·오른쪽·위·아래도 물인가.
    let walls: [Float]

    init() {
        let side = Ripples.side
        let water = (0..<side * side).map { at in
            let p = (Point(Double(at % side), Double(at / side)) + 0.5) / Double(side) * Ripples.span - Ripples.span / 2
            return p.x * p.x + p.y * p.y < 1.05
        }
        var walls = [Float](repeating: 0, count: side * side * 5), lanes: [Int] = []
        for y in 1..<(side - 1) {
            let wet = (y * side + 1..<(y + 1) * side - 1).filter { water[$0] }
            for at in wet {
                for (k, next) in [0, -1, 1, -side, side].enumerated() where water[at + next] { walls[k * side * side + at] = 1 }
            }
            if let first = wet.first, let last = wet.last { lanes += stride(from: first, through: last, by: 8) }
        }
        self.walls = walls
        self.lanes = lanes
    }
}

private nonisolated extension UnsafeRawBufferPointer {
    @inline(__always) func wall(_ at: Int, _ k: Int) -> Lane {
        loadUnaligned(fromByteOffset: (k * Ripples.side * Ripples.side + at) * 4, as: Lane.self)
    }
}
private nonisolated extension UnsafeMutableRawBufferPointer {
    @inline(__always) func lane(_ at: Int) -> Lane { loadUnaligned(fromByteOffset: at * 4, as: Lane.self) }
}
