import Metal
import SwiftUI

/// 답을 기다리는 방울 셋. 둘씩 서로 자리를 바꾸고, 스쳐 지나갈 때만 살짝 붙는다.
public struct WaterTrio: View {
    @Environment(\.accessibilityReduceMotion) private var isCalm
    @State private var trio = Trio()
    private let paper: Color?

    /// paper 는 뒤의 바탕 색. 흰색이나 검정이면 적지 않아도 된다.
    public init(paper: Color? = nil) { self.paper = paper }

    public var body: some View {
        Color.clear
            .frame(width: Trio.size.width, height: Trio.size.height)
            .overlay { WaterCanvas(water: trio, paper: paper).padding(-Trio.edge).allowsHitTesting(false) }
            .onChange(of: isCalm, initial: true) { trio.isStill = isCalm }
            .accessibilityHidden(true)
    }
}

/// 세 방울의 자리. 한 번 바꾸는 데 0.62초, 그 뒤 잠깐 늘어서 쉰다.
final class Trio: Pool {
    /// 글 사이에 놓이는 자리와, 물의 그림자가 넘치는 만큼.
    static let size = CGSize(width: 54, height: 28), edge = 12.0
    private static let radius = 5.5, apart = 17.0, turn = 0.62, beat = 0.9

    var onChange: () -> Void = {}
    var isStill = false { didSet { if isStill != oldValue { onChange() } } }
    let isBreathing = false
    let ripples: Ripples? = nil
    private var time = 0.0

    func advance(_ seconds: Double) { if !isStill { time += min(seconds, 0.05) } }
    func watched(_ isWatched: Bool) {}
    func glimpses(on device: any MTLDevice) -> [Glimpse] { [] }

    func scene(size: CGSize, scale: Double, isDark: Bool, paper: SIMD3<Float>?) -> WaterScene {
        var scene = WaterScene(size: Point(size.width, size.height), pixels: scale, isDark: isDark, paper: paper)
        scene.add(.zero, radius: 0, join: 1)   // 첫 자리는 큰 물방울의 것이라 비워 둔다.
        for spot in Self.spots(at: time) {
            scene.add(Point(Self.edge + 9 + spot.x, Self.edge + Self.size.height / 2 + spot.y), depth: spot.z, radius: Self.radius, join: 7)
        }
        return scene
    }

    /// 첫 방울에서 잰 자리. z 가 작을수록 앞이다.
    static func spots(at time: Double) -> [SIMD3<Double>] {
        let round = Int(time / beat), part = ((time - Double(round) * beat) / turn).capped.eased
        let (one, two) = [(0, 1), (1, 2), (0, 2)][round % 3]
        var spots = (0..<3).map { SIMD3(Double($0) * apart, 0, 0) }
        let middle = (spots[one].x + spots[two].x) / 2, half = (spots[two].x - spots[one].x) / 2
        let along = half * cos(.pi * part), across = sin(.pi * part)
        spots[one] = SIMD3(middle - along, -1.6 * across, -0.75 * half * across)
        spots[two] = SIMD3(middle + along, 1.6 * across, 0.75 * half * across)
        return spots
    }
}
