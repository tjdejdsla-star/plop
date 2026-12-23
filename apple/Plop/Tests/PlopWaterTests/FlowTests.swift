import Foundation
import Testing
@testable import PlopWater

/// 눈에 보이는 약속: 거의 닿아서야 이어지고, 이어지면 묽게 빨려 들고, 도중에 멈칫하지 않고, 찌그러진 채 머물지 않는다.
struct FlowTests {
    nonisolated static let homecomings = Engine.Return.allCases.map { "\($0)" }
        + Gesture.allCases.filter { [.sending, .finishing].contains($0.situation) || "\($0)".hasPrefix("burst") }.map(\.rawValue)

    @Test(arguments: homecomings, [1234, 77])
    @concurrent nonisolated func a_returning_drop_flows_in_without_a_pause(_ name: String, seed: Int) async {
        let journeys = Journey.all(name, seed: seed).filter { $0.way.count > 20 }
        #expect(!journeys.isEmpty)
        for drop in journeys {
            // 살갗만 닿고 있다 합쳐지는 몸짓은 이미 닿은 채로 이어진다.
            if name != "sendKiss" { #expect((1.7...3.8).contains(drop.linkGap), "이어지는 틈 \(drop.linkGap)") }
            #expect((0.12...0.32).contains(drop.sinkTime), "합쳐지는 시간 \(drop.sinkTime)")
            // 마중 나가는 몸은 돌아설 때 다가가는 빠르기가 조금 준다. 맡길 때의 마중은 방울이 떠나기 전이라 견주지 않는다.
            if name != "sendMeet" { #expect(drop.dip < (name == "greeted" ? 0.12 : 0.10), "멈칫 \(drop.dip)") }
        }
    }

    @Test(arguments: Gesture.allCases.map(\.rawValue) + Ear.Kind.allCases.map { "\($0)" })
    @concurrent nonisolated func the_body_never_stays_out_of_shape(_ name: String) async {
        var play = Rehearsal(name), look = Lingering()
        for i in 0..<1680 {
            play.step(i)
            look.see(play.engine.body)
        }
        #expect(look.longest < 0.6, "\(look.longest)초 동안 찌그러져 있다")
    }

    @Test func a_quick_drag_leaves_drops_that_follow_and_join() {
        let journeys = Journey.all("trail", seed: 1234)
        #expect(journeys.count == 2)
        for drop in journeys {
            // 되돌아온 몸이 덮친 방울은 목이 끊긴 적이 없어 이어지는 틈도 없다.
            #expect(drop.isIn && (drop.linkGap.isNaN || drop.linkGap < 3.8) && drop.sinkTime < 0.32, "틈 \(drop.linkGap) 시간 \(drop.sinkTime)")
        }
        #expect(journeys.contains { $0.linkGap > 0 })
    }
}

/// 돌아온 방울 하나가 온 길.
private nonisolated struct Journey {
    /// 돌아오기 시작한 뒤로 큰 물방울에 다가온 빠르기.
    var way: [Double] = []
    /// 이어지는 순간의 틈과, 4픽셀까지 다가온 때부터 튀어나온 언덕이 2픽셀 아래로 사라질 때까지의 시간.
    var linkGap = Double.nan, sinkTime = Double.nan, isIn = false
    private var near: Int?

    /// 앞뒤보다 뚝 느려진 골의 깊이(0~1).
    var dip: Double {
        var rising: [Double] = [], worst = 0.0, top = 0.0
        for v in way { top = max(top, v); rising.append(top) }
        top = 0
        for (i, v) in way.enumerated().reversed() {
            top = max(top, v)
            let peak = min(rising[i], top)
            if peak > 60 { worst = max(worst, 1 - v / peak) }
        }
        return worst
    }

    static func all(_ name: String, seed: Int) -> [Journey] {
        var play = Rehearsal(name, seed: seed), found: [Int: Journey] = [:]
        let rows = Set(play.engine.rows.compactMap(\.drop))
        for i in 0..<1200 {
            play.step(i)
            for drop in play.engine.drops where drop.isReturning && !rows.contains(drop.id) { found[drop.id, default: Journey()].see(drop, play.engine, i) }
            for id in found.keys where !play.engine.isOut(id) { found[id]?.isIn = true }
        }
        return found.sorted { $0.key < $1.key }.map(\.value)
    }

    private mutating func see(_ drop: Drop, _ engine: Engine, _ i: Int) {
        let body = engine.body, off = drop.at - body.at, far = off.length, to = off / max(far, 1e-9), edge = body.reach(to.x, to.y)
        let gap = far - edge - drop.reach(-to.x, -to.y), width = drop.neck.width ?? 0
        way.append((drop.speed - body.speed).length)
        if linkGap.isNaN, !drop.neck.isJoined, width > 2 * gap { linkGap = gap }
        if near == nil, gap < 4 { near = i }
        guard let near, sinkTime.isNaN else { return }
        // 큰 물방울과 방울을 부드럽게 이은 겉면이 어디까지 나와 있나.
        func depth(_ d: Double) -> Double {
            let side = d < far ? -1.0 : 1.0, a = d - edge, b = abs(d - far) - drop.reach(side * to.x, side * to.y), k = max(width, 0.01)
            let h = (0.5 + 0.5 * (b - a) / k).capped
            return h.between(b, a) - k * h * (1 - h)
        }
        var out = body.radius * 2.2
        while out > 0, depth(out) > 0 { out -= 0.25 }
        if out - edge < 2 { sinkTime = Double(i - near) / 240 }
    }
}

/// 출렁임을 지우고(0.30초 평균) 머무는 모양만 본다.
private nonisolated struct Lingering {
    private static let window = 72, sides = 48
    private var recent: [[Double]] = [], sum = [Double](repeating: 0, count: sides), stay = 0
    private(set) var longest = 0.0

    mutating func see(_ body: Body) {
        guard !body.isHidden, body.radius >= 14 else { self = Lingering(longest: longest); return }
        let rim = (0..<Self.sides).map { i in
            let g = Point(angle: 2 * .pi * Double(i) / Double(Self.sides))
            return body.reach(g.x, g.y)
        }
        let mean = rim.reduce(0, +) / Double(rim.count), shape = rim.map { $0 / mean - 1 }
        recent.append(shape)
        for i in sum.indices { sum[i] += shape[i] }
        if recent.count > Self.window { for (i, old) in recent.removeFirst().enumerated() { sum[i] -= old } }
        guard recent.count == Self.window, let high = sum.max(), let low = sum.min() else { return }
        stay = (high - low) / Double(Self.window) > 0.06 ? stay + 1 : 0
        longest = max(longest, Double(stay) / 240)
    }

    init(longest: Double = 0) { self.longest = longest }
}
