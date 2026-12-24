import QuartzCore
import SwiftUI

/// plop 의 표식: 기울어진 고리를 도는 여섯 방울.
public struct WaterLogo: View {
    /// 반 바퀴만 돌아도 거의 제 모양이라 어디서 멈춰도 표식이다.
    public enum Turn: Sendable { case whole, half }

    @Environment(\.accessibilityReduceMotion) private var isCalm
    @State private var lap = Lap()
    private let height: Double, spin: Int, turn: Turn

    /// spin 이 바뀔 때마다 한 바퀴나 반 바퀴 돈다.
    public init(height: Double = 22, spin: Int = 0, turn: Turn = .whole) {
        (self.height, self.spin, self.turn) = (height, spin, turn)
    }

    public var body: some View {
        Ring(turned: lap.turned)
            .frame(width: height * Ring.box.width / Ring.box.height, height: height)
            .onChange(of: spin) {
                guard !isCalm else { return }
                if turn == .whole { lap.run(1, in: 1.35) } else { lap.run(0.5, in: 0.9) }
            }
            .onDisappear { lap.stop() }
            .accessibilityHidden(true)
    }
}

/// 도는 동안만 가는 시계. SwiftUI 의 애니메이션은 아이폰에서 60장에 묶여, 화면의 박자를 직접 센다.
@Observable
final class Lap {
    /// 지금까지 돈 바퀴.
    private(set) var turned = 0.0
    @ObservationIgnored private var link: CADisplayLink?
    @ObservationIgnored private var from = 0.0
    @ObservationIgnored private var goal = 0.0
    @ObservationIgnored private var start = 0.0
    @ObservationIgnored private var length = 1.0

    /// 지금 자리에서 part 바퀴를 length 초에 더 돈다.
    func run(_ part: Double, in length: Double) {
        link?.invalidate()
        (from, self.length, start) = (turned, length, CACurrentMediaTime())
        goal += part
        #if os(macOS)
        link = NSScreen.main?.displayLink(target: self, selector: #selector(tick))
        #else
        link = CADisplayLink(target: self, selector: #selector(tick))
        #endif
        guard let link else { return stop() }
        link.preferredFrameRateRange = .lively
        link.add(to: .main, forMode: .common)
    }
    func stop() {
        link?.invalidate()
        link = nil
        if turned != goal { turned = goal }
    }

    @objc private func tick(_ link: CADisplayLink) {
        let time = (link.targetTimestamp - start) / length
        if time < 1 { turned = from + (goal - from) * Self.part(of: time) } else { stop() }
    }

    /// 앞뒤 18%만 부드럽게 빨라지고 느려진다.
    static func part(of time: Double) -> Double {
        let ramp = 0.18, speed = 1 / (1 - ramp), edge = max(0, min(time, 1 - time))
        let part = edge < ramp ? edge * edge * speed / ramp / 2 : speed * (edge - ramp / 2)
        return time < 0.5 ? part : 1 - part
    }
}

nonisolated struct Ring: SwiftUI.Shape {
    struct Bead { let place: Double, far: Double, near: Double, radius: Double }
    private struct Ball { let at: Point, radius: Double }

    static let box = CGSize(width: 88, height: 92)
    static let beads = [
        Bead(place: 0.060791, far: 1, near: 1, radius: 0.25), Bead(place: 0.196914, far: 1, near: 1, radius: 0.24),
        Bead(place: 0.366885, far: 1, near: 1, radius: 0.225), Bead(place: 0.545288, far: 0.997709, near: 1.001557, radius: 0.24),
        Bead(place: 0.694792, far: 0.997644, near: 0.999758, radius: 0.23), Bead(place: 0.879854, far: 1, near: 1, radius: 0.245),
    ]
    /// 두 쌍은 이어진 채로 돈다.
    private static let groups = [[0, 1], [2], [3, 4], [5]]
    static let lean = 23.5 * Double.pi / 180, wide = 0.861855
    private static let tilt = Point(angle: lean), flat = 0.7
    private static let swell = 0.27, spread = 0.1                       // 앞에 온 방울이 커지고 바깥으로 나오는 만큼
    private static let corner = Point(-0.889775, 0.787754), scale = 37.8751, top = 2.71

    let turned: Double

    func path(in rect: CGRect) -> Path {
        var path = Path()
        for group in Self.groups {
            let balls = group.map(ball)
            if balls.count == 2 { join(balls[0], balls[1], &path) } else {
                path.addEllipse(in: CGRect(x: balls[0].at.x - balls[0].radius, y: balls[0].at.y - balls[0].radius, width: balls[0].radius * 2, height: balls[0].radius * 2))
            }
        }
        return path.applying(CGAffineTransform(scaleX: rect.height / Self.box.height, y: rect.height / Self.box.height))
    }

    private func ball(_ i: Int) -> Ball {
        let bead = Self.beads[i], angle = Self.angle(bead.place + turned), rise = sin(angle)
        let far = (1 + Self.spread * rise) * bead.far * Self.wide, x = cos(angle) * far, y = -Self.flat * rise * far
        let at = Point(x * Self.tilt.x - y * Self.tilt.y - Self.corner.x, Self.corner.y - (x * Self.tilt.y + y * Self.tilt.x))
        return Ball(at: at * Self.scale + Point(0, Self.top), radius: bead.radius * (1 + Self.swell * rise) * bead.near * Self.scale)
    }

    /// 고리를 간 만큼(0~1)의 각도. 방울이 작아 보이는 뒤쪽에서는 그만큼 천천히 가야 고르게 돈다.
    private static func angle(_ part: Double) -> Double {
        let goal = (part - part.rounded(.down)) * (table.last ?? 1)
        let k = (table.firstIndex { $0 > goal } ?? table.count - 1) - 1
        return 2 * .pi * (Double(k) + (goal - table[k]) / (table[k + 1] - table[k])) / Double(table.count - 1)
    }
    private static let table: [Double] = {
        var sum = [0.0], last = Point(1, 0), size = 1.0
        for k in 1...360 {
            let angle = 2 * .pi * Double(k) / 360, rise = sin(angle), far = 1 + spread * rise
            let here = Point(cos(angle) * far, -flat * rise * far), now = 1 + swell * rise
            sum.append(sum[k - 1] + (here - last).length / ((size + now) / 2))
            (last, size) = (here, now)
        }
        return sum
    }()

    /// 이어진 두 방울. 오목한 원 둘이 목을 만들고, 멀수록 목이 가늘다.
    private func join(_ a: Ball, _ b: Ball, _ path: inout Path) {
        let off = b.at - a.at, far = off.length, way = off / far, side = Point(-way.y, way.x), waist = Self.waist(far, a.radius, b.radius)
        let mid = a.at + way * waist.along, one = mid + side * waist.out, two = mid - side * waist.out, bend = waist.bend
        path.addPath(Path { path in
            path.addArc(center: one.cg, radius: bend, startAngle: Self.toward(one, a.at), endAngle: Self.toward(one, b.at), clockwise: false)
            path.addArc(center: b.at.cg, radius: b.radius, startAngle: Self.toward(b.at, one), endAngle: Self.toward(b.at, two), clockwise: true)
            path.addArc(center: two.cg, radius: bend, startAngle: Self.toward(two, b.at), endAngle: Self.toward(two, a.at), clockwise: false)
            path.addArc(center: a.at.cg, radius: a.radius, startAngle: Self.toward(a.at, two), endAngle: Self.toward(a.at, one), clockwise: true)
            path.closeSubpath()
        })
    }
    private static func toward(_ from: Point, _ to: Point) -> Angle { .radians((to - from).angle) }

    /// 목을 만드는 오목한 원: 반지름과, 두 방울을 잇는 줄에서 가운데까지 간 만큼과 벗어난 만큼.
    static func waist(_ far: Double, _ a: Double, _ b: Double) -> (bend: Double, along: Double, out: Double) {
        let least = min(a, b), neck = least * (0.34 - 0.26 * pow(((far / ((a + b) / 2) - 2.66) / 0.62).capped, 0.8))
        var low = max((far - a - b) / 2, 1e-3), high = 60 * least, bend = 0.0, along = 0.0, out = 0.0
        for _ in 0..<26 {
            bend = (low + high) / 2
            let near = a + bend, other = b + bend
            along = (far * far + near * near - other * other) / (2 * far)
            out = max(0, near * near - along * along).squareRoot()
            if out - bend < neck { low = bend } else { high = bend }
        }
        return (bend, along, out)
    }

    /// 방울의 자리와, 앞에 와서 커 보이는 만큼. y 는 위로 커진다. far 는 고리를 1 로 본 거리, high 는 고리에서 뜬 높이, eye 는 0 이면 거의 옆에서 1 이면 표식의 자리에서.
    static func spot(_ i: Int, turned: Double, far: Double = 1, high: Double = 0, eye: Double) -> (at: Point, size: Double) {
        let bead = beads[i], angle = angle(bead.place + turned), rise = sin(angle), level = eye.between(0.15, flat), way = Point(angle: lean * eye)
        let reach = (1 + spread * rise) * bead.far * wide * far, x = cos(angle) * reach
        let y = -level * rise * reach + high * (1 - level * level).squareRoot()
        return (Point(x * way.x - y * way.y, x * way.y + y * way.x), 1 + swell * rise)
    }
    /// 멈춘 표식을 감싸는 네모와 그 가운데(y 는 위로).
    static let ink: CGRect = beads.indices.reduce(CGRect.null) { box, i in
        let spot = spot(i, turned: 0, eye: 1), r = beads[i].radius * spot.size
        return box.union(CGRect(x: spot.at.x - r, y: spot.at.y - r, width: r * 2, height: r * 2))
    }
    static let middle = Point(ink.midX, ink.midY)
}

private nonisolated extension SIMD2<Double> { var cg: CGPoint { CGPoint(x: x, y: y) } }
