import QuartzCore
#if os(iOS)
import UIKit
#endif

/// 둥근 톡 한 번. 일마다 다른 것은 세기뿐이다.
final class Haptics {
    #if os(iOS)
    private let motor = UIImpactFeedbackGenerator(style: .soft)
    #endif
    private var last = -1.0

    func play(_ item: Mind.Felt, _ force: Double) {
        guard let strength = Self.strength(of: item), CACurrentMediaTime() - last > 0.07 else { return }
        last = CACurrentMediaTime()
        #if os(iOS)
        motor.impactOccurred(intensity: min(1, strength * force))
        motor.prepare()
        #endif
    }

    /// 톡의 세기(0~1). 저절로 일어난 일에는 없다.
    static func strength(of item: Mind.Felt) -> Double? {
        switch item {
        case .scene: nil
        case .hand(let ask): faint(ask)
        case .sent: round(0.5)
        case .opened: faint(0.18)
        case .tapped(let gesture): round(gesture.rawValue.hasPrefix("burst") ? 0.6 : 0.5)
        case .cue(let cue, let strength, _, _, let scene, let isTalking):
            isTalking || ![.working, .idle, .asking, .hearing].contains(scene) ? Self.strength(of: cue, strength, scene, isTalking) : nil
        }
    }
    private static func strength(of cue: Cue, _ strength: Double, _ scene: Situation, _ isTalking: Bool) -> Double? {
        switch cue {
        case .join: isTalking || scene == .finishing ? round(0.45) : scene == .sending ? round(0.6) : faint(0.3)
        case .snap: faint(0.2 + 0.25 * strength)
        case .seat: round(0.5)
        case .land: round(0.4)
        case .touch: faint(0.2)
        case .tap: nil
        }
    }
    private static func round(_ ask: Double) -> Double { 0.3 + 0.4 * min(0.6, ask) }
    private static func faint(_ ask: Double) -> Double { round(ask) * 0.9 }
}
