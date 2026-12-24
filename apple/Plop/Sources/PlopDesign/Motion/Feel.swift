import SwiftUI
#if os(iOS)
import UIKit
#endif

public extension View {
    /// 값이 바뀔 때 둥근 톡 한 번. 앱의 진동은 이것과 `thud` 뿐이고 유리 단추에는 이미 들어 있다.
    func feel<T: Equatable>(_ trigger: T) -> some View { modifier(Feel(trigger: trigger)) }
}

private struct Feel<T: Equatable>: ViewModifier {
    let trigger: T
    @Environment(\.touches) private var touches

    func body(content: Content) -> some View {
        content.sensoryFeedback(trigger: trigger) { _, _ in touches > 0 ? .impact(flexibility: .soft, intensity: min(1, 0.45 * touches)) : nil }
    }
}

/// 누를 때 바로 내는 같은 톡. 답하면 사라지는 카드의 단추에는 바뀐 값을 지켜볼 화면이 남지 않는다.
///
///     @Environment(\.thud) private var thud
///     Button { thud(); close() } label: { … }
public struct Thud {
    fileprivate let force: Double

    public func callAsFunction() {
        #if os(iOS)
        if force > 0 { UIImpactFeedbackGenerator(style: .soft).impactOccurred(intensity: min(1, 0.45 * force)) }
        #endif
    }
}

public extension EnvironmentValues {
    var thud: Thud { Thud(force: touches) }
    /// 톡의 세기. 설정에서 진동을 껐으면 0.
    @Entry var touches = 1.0
}
