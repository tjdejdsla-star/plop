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
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("press.rest"))) { _ in
                // 쓰던 글을 남기려던 부탁이 늦게 가서, 새로 갈아 끼운 본체에 남지 않게 먼저 잊는다
                computers.plop?.threads.forget()
                Task { await computers.vanish() }
            }
            .onReceive(NotificationCenter.default.publisher(for: Notification.Name("press.again"))) { _ in
                turn += 1
                computers.plop?.forgetLook()
                computers.appear()
            }
    }
}

private extension Plop {
    /// 거르고 묶고 접어 둔 것, 찾던 말. 화면이 아니라 가게가 들고 있어 화면을 새로 열어도 남는다.
    func forgetLook() {
        pens.forget()
        threads.forget()
        let board = threads.board
        board.showAll()
        board.group = Board.usual
        board.order = .urgent
        board.foldAll(false)
        search.text = ""
        search.place = nil
        search.forget()
    }
}
#endif
