import SwiftUI

/// 앱을 켤 때의 물. 때는 바깥에서 세어 준다. 색은 `foregroundStyle` 을 따른다.
public struct WaterOpening: View {
    /// 이 장면은 셈한 것보다 이만큼 천천히 흐른다. 첫 화면으로 넘어갈 때부터는 제 속도다.
    private nonisolated static let pace = 1.3
    /// 물에 닿는 때, 표식이 자리 잡는 때, 글자가 나오는 때, 첫 화면으로 넘어가는 때, 큰 물방울이 드러나는 때, 끝나는 때(초).
    public nonisolated static let hit = Plunge.hit * pace, settled = (Plunge.hit + 0.582) * pace, word = Plunge.word * pace
    public nonisolated static let turn = Plunge.turn * pace, clears = turn + Plunge.clears, end = turn + Plunge.leaving

    @Environment(\.displayScale) private var density
    private let time: Double, seat: CGRect?

    /// seat 는 첫 화면의 큰 물방울이 쉬는 자리. 이 뷰의 자리로 적는다.
    public init(time: Double, seat: CGRect?) { (self.time, self.seat) = (time, seat) }

    public var body: some View {
        GeometryReader { space in
            let stand = Stand(space.size), scene = scene(stand), box = stand.box(of: scene, in: space.size)
            Rectangle()
                .colorEffect(paint(scene, stand, from: box.origin))
                .frame(width: box.width, height: box.height)
                .position(x: box.midX, y: box.midY)
        }
        .allowsHitTesting(false)
    }

    /// 표식 아래에 놓이는 글자의 자리.
    public nonisolated static func word(in size: CGSize) -> CGRect { Stand(size).word }
    /// 글자가 나오기 시작한 뒤와 거두기 시작한 뒤로 흐른 초.
    public nonisolated static func letters(at time: Double) -> (rise: Double, set: Double) { ((time - word) / pace, time - turn) }

    /// 큰 물방울이 쉬고 있는 자리(창에서). 다른 화면이 덮었으면 없다.
    public static var home: CGRect? { shown.flatMap { $0.mind.isWanted ? $0.frame : nil } }
    /// 이 장면이 첫 화면을 덮고 있다. 그동안 나타나는 물방울은 소리 없이 제자리에 앉아 있다.
    public static var isCovering = false
    static weak var shown: WaterDirector?

    private func scene(_ stand: Stand) -> Plunge {
        guard time >= Self.turn, let seat else { return Plunge(at: min(time, Self.turn) / Self.pace, sky: stand.middle.y / stand.unit) }
        let goal = Point(seat.midX - stand.middle.x, stand.middle.y - seat.midY) / stand.unit
        return Plunge(leaving: time - Self.turn, to: goal, radius: seat.width / 2 / stand.unit)
    }

    private func paint(_ scene: Plunge, _ stand: Stand, from corner: CGPoint) -> Shader {
        let middle = CGPoint(x: stand.middle.x - corner.x, y: stand.middle.y - corner.y)
        var rest: [Double] = [middle.x, middle.y, stand.unit, 1 / density, scene.pool.x, scene.pool.y, scene.isGrounded ? 1 : 0, scene.soak, 0.075, scene.melt, scene.join]
        rest += [0, 3].map { i in
            guard scene.join > 0, scene.beads.count > i + 1 else { return 1 }
            let a = scene.beads[i], b = scene.beads[i + 1]
            return Ring.waist((b.at - a.at).length, a.radius, b.radius).bend
        }
        rest += [scene.clearing.part, scene.clearing.rim, scene.clearing.light] + pack(scene.drop)
        // 빈 목록은 셰이더가 받지 못한다
        let beads: [Double] = scene.beads.isEmpty ? pack(Plunge.Bead(at: Point(0, 1e4))) : scene.beads.flatMap(pack)
        let jets: [Double] = scene.jets.isEmpty ? [1e4, 1e4, 1e4, 1e4, 1e4, 1e4 + 1, 0, 0] : scene.jets.flatMap { [$0.foot.x, $0.foot.y, $0.knee.x, $0.knee.y, $0.tip.x, $0.tip.y, $0.wide, $0.thin] }
        func plain(_ all: [Double]) -> [Float] { all.map { Float($0) } }
        return ShaderLibrary.bundle(.module).opening(.floatArray(plain(rest)), .floatArray(plain(beads)), .floatArray(plain(jets)))
    }
    /// 아직 없는 방울은 멀리 치워 둔다. 크기가 0 이어도 점 하나가 남는다.
    private func pack(_ bead: Plunge.Bead) -> [Double] {
        let at = bead.radius > 0.002 ? bead.at : Point(0, 1e4)
        return [at.x, at.y, bead.radius, bead.long, cos(bead.way), sin(bead.way)]
    }
}

/// 화면의 크기에 맞춘 자리. 표식과 글자를 한 덩어리로 보아 조금 위에 앉힌다.
private nonisolated struct Stand {
    /// 표식의 가운데. 방울도 여기에 떨어진다.
    let middle: CGPoint
    /// 한 단위의 포인트 수.
    let unit: Double
    let word: CGRect

    init(_ size: CGSize) {
        let part = (size.width / 390).held(0.7, 1.25), wide = 54 * part, tall = wide * Ring.ink.height / Ring.ink.width
        let letters = CGSize(width: wide * 1.04, height: wide * 1.04 * 92 / 186.3)
        let top = size.height * 0.47 - (tall + wide * 0.2 + letters.height) / 2
        middle = CGPoint(x: size.width / 2, y: top + tall / 2)
        unit = wide / Ring.ink.width
        word = CGRect(origin: CGPoint(x: (size.width - letters.width) / 2, y: top + tall + wide * 0.2), size: letters)
    }

    /// 물이 닿는 데만 그린다. 장마다 크기가 달라지지 않게 성긴 칸에 맞춘다.
    func box(of scene: Plunge, in size: CGSize) -> CGRect {
        var box = CGRect.null
        func add(_ at: Point, _ radius: Double) {
            guard radius > 0 else { return }
            let r = radius + 0.2
            box = box.union(CGRect(x: at.x - r, y: -at.y - r, width: r * 2, height: r * 2))
        }
        for bead in scene.beads { add(bead.at, bead.radius * (1 + abs(bead.long))) }
        for jet in scene.jets { add(jet.foot, jet.wide); add(jet.tip, jet.wide); add(jet.knee, jet.wide) }
        add(scene.drop.at, scene.drop.radius * (1 + abs(scene.drop.long)))
        add(.zero, scene.pool.x)
        guard !box.isNull else { return CGRect(x: 0, y: 0, width: 1, height: 1) }
        let step = 40.0, room = CGRect(origin: .zero, size: size)
        let left = ((middle.x + box.minX * unit) / step).rounded(.down), top = ((middle.y + box.minY * unit) / step).rounded(.down)
        let right = ((middle.x + box.maxX * unit) / step).rounded(.up), low = ((middle.y + box.maxY * unit) / step).rounded(.up)
        let seen = CGRect(x: left * step, y: top * step, width: (right - left) * step, height: (low - top) * step).intersection(room)
        return seen.isEmpty ? CGRect(x: 0, y: 0, width: 1, height: 1) : seen
    }
}
