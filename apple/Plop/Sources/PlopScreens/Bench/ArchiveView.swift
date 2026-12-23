import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 보관한 스레드. 꺼내면 작업실로 돌아가고, 지우면 최근 삭제된 항목으로 간다.
public struct ArchiveView: View {
    @Environment(Plop.self) private var plop
    @State private var word = ""
    @State private var shown: [Chat] = []

    public init() {}

    public var body: some View {
        Leaf(say("보관한 스레드")) {
            Loaded(plop.threads.archived) { all in
                if all.isEmpty {
                    Blank(say("보관한 스레드가 없어요"), .archive, sub: say("끝난 스레드를 보관하면 작업실이 가벼워져요"))
                } else {
                    list.onChange(of: all, initial: true) { sift(all) }.onChange(of: word) { sift(all) }
                }
            }
        }
    }

    private var list: some View {
        Lines {
            Field($word, say("보관한 스레드 찾기"), .search).padding(.horizontal, Space.tight).padding(.bottom, Space.small)
            ForEach(shown) { ArchiveRow(chat: $0) }
            if shown.isEmpty { Blank(say("“\(word)” 이 들어간 스레드가 없어요"), .search) }
        }
    }

    private func sift(_ all: [Chat]) {
        let sift = Sift(word)
        shown = sift.map { sift in all.filter { sift.finds(Sift.Hay($0.title, $0.project, $0.line)) } } ?? all
    }
}

private struct ArchiveRow: View {
    let chat: Chat
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Row(chat.title, sub: chat.project, action: { go(.thread(chat.id)) }) {
            RowIcon(.archive)
        } tail: {
            GlassButton(say("꺼내기"), size: .small) { plop.unarchive(threads: [chat.id]) }
        }
        .heldMenu {
            [[
                MenuItem(say("작업실로 꺼내기"), .undo) { plop.unarchive(threads: [chat.id]) },
                MenuItem(say("지우기"), .trash) { plop.delete(threads: [chat.id]) },
            ]]
        }
        .swipeActions(edge: .trailing) {
            Button { plop.delete(threads: [chat.id]) } label: { Label(say("지우기"), systemImage: "trash") }.tint(Color(white: 0.24))
        }
    }
}
