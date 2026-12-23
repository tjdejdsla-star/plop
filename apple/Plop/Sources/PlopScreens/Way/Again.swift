#if DEBUG
import PlopStore
import SwiftUI

/// 눌러 보는 도구(tools/press.sh)가 앱을 끄지 않고 처음 모습으로 되돌리는 손잡이.
/// 앱과 가게는 그대로 살아 있고 화면만 새로 연다. 그래서 두 번째부터 안 되는 단추가 드러난다.
public struct Again<Content: View>: View {
    private let computers: Computers
    private let content: () -> Content
    @State private var turn = 0

    public init(_ computers: Computers, @ViewBuilder _ content: @escaping () -> Content) {
        self.computers = computers
        self.content = content
    }

    public var body: some View {
        content()
            .id(turn)
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("press.rest"))) { _ in Task { await computers.vanish() } }
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("press.again"))) { _ in
                turn += 1
                computers.appear()
            }
    }
}
#endif
