import SwiftUI

/// 누르는 동안 살짝 줄어들었다가 튕기며 돌아온다. 칸이나 알약처럼 떠 있는 것에 쓴다.
public struct PressStyle: ButtonStyle {
    @Environment(\.accessibilityReduceMotion) private var isCalm

    public init() {}

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed && !isCalm ? 0.94 : 1)
            .opacity(configuration.isPressed && isCalm ? 0.6 : 1)
            .animation(configuration.isPressed ? .easeOut(duration: 0.09) : .spring(response: 0.34, dampingFraction: 0.52), value: configuration.isPressed)
    }
}
