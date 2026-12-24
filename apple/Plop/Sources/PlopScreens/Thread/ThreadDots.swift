#if os(macOS)
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 창에서 스레드의 "…". 화면 안이 아니라 탭 줄이나 제목 막대에 놓인다.
public struct ThreadDots: View {
    private let id: Int
    private let more: [[MenuItem]]
    @State private var page: ThreadPage?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart

    /// more 는 스레드의 것 뒤에 이어 놓을 것.
    public init(_ id: Int, more: [[MenuItem]] = []) {
        self.id = id
        self.more = more
    }

    public var body: some View {
        let chat = plop.threads.open(id)
        DeskMenu(.dots, say("대화 메뉴")) {
            // 지우고 나면 어디로 갈지는 창이 정한다
            ThreadTools(chat: chat, plop: plop, go: go, apart: apart, leave: nil) { page = $0 }.groups + more
        }
        .fixedSize()
        .overlay(alignment: .bottomTrailing) { ThreadPages(page: $page, chat: chat, plop: plop).padding(.trailing, -Space.medium) }
    }
}
#endif
