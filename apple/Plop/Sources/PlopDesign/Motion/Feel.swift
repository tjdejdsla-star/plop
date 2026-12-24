import SwiftUI

public extension View {
    /// 값이 바뀔 때 둥근 톡 한 번. 앱의 진동은 이것뿐이고 유리 단추에는 이미 들어 있다.
    func feel<T: Equatable>(_ trigger: T) -> some View { modifier(Feel(trigger: trigger)) }
}

private struct Feel<T: Equatable>: ViewModifier {
    let trigger: T
    @Environment(\.touches) private var touches

    func body(content: Content) -> some View {
        content.sensoryFeedback(trigger: trigger) { _, _ in touches > 0 ? .impact(flexibility: .soft, intensity: min(1, 0.45 * touches)) : nil }
    }
}

public extension EnvironmentValues {
    /// 톡의 세기. 설정에서 진동을 껐으면 0.
    @Entry var touches = 1.0
}
