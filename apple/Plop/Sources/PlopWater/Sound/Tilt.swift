import Foundation
#if os(iOS)
import CoreMotion
#endif

/// 기기를 기울인 만큼. 들고 있는 자세를 천천히 따라가므로 기울이는 동안에만 빛이 물 위를 미끄러진다.
final class Tilt {
    /// 오른쪽과 아래로 기운 정도(-1~1).
    private(set) var value = SIMD2<Float>.zero
    var isOn = false { didSet { if isOn != oldValue { turn() } } }
    private var held: Point?, smooth = Point.zero

    #if os(iOS)
    private let motion = CMMotionManager()

    private func turn() {
        held = nil
        guard motion.isDeviceMotionAvailable else { return }
        motion.deviceMotionUpdateInterval = 1 / 120
        if isOn { motion.startDeviceMotionUpdates() } else { motion.stopDeviceMotionUpdates() }
    }
    private var gravity: Point? { motion.deviceMotion.map { Point($0.gravity.x, $0.gravity.y) } }
    #else
    private func turn() { held = nil }
    private var gravity: Point? { nil }
    #endif

    func step(_ dt: Double) {
        guard isOn, let gravity else { return }
        let base = held ?? gravity, now = base + (gravity - base) * min(1, dt / 3)
        held = now
        let off = ((gravity - now) * 2.6).clamped(lowerBound: Point(-1, -1), upperBound: Point(1, 1))
        smooth += (Point(off.x, -off.y) - smooth) * min(1, dt * 9)
        value = SIMD2(Float(smooth.x), Float(smooth.y))
    }
}
