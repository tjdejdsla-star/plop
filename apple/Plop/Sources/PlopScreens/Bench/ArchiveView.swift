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
            } wait: {
                LinesWait()
            }
        }
    }

    private var list: some View {
        Lines {
            if Taste.isMac { Field($word, say("보관한 스레드 찾기"), .search).padding(.horizontal, Space.tight).padding(.bottom, Space.small) }
            ForEach(shown) { chat in
                ArchiveRow(chat: chat)
                if !Taste.isMac, chat.id != shown.last?.id { Hairline(from: Space.medium).padding(.trailing, -Space.small) }
            }
            if shown.isEmpty { Blank(say("“\(word)”에 맞는 스레드가 없어요"), .search) }
        }
        .bottomBar { if !Taste.isMac { FindBar($word, say("보관한 스레드 찾기")) } }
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
        Row(chat.title, sub: sub, action: { go(.thread(chat.id)) }) {
            if Taste.isMac { RowIcon(.archive) }
        } tail: {
            back.hidden().accessibilityHidden(true)
        }
        // 줄도 단추라, 그 안에 넣은 단추는 화면 읽기에 나오지 않는다. 자리만 비우고 위에 얹는다
        .overlay(alignment: .trailing) { back.padding(.trailing, Space.medium) }
        .heldMenu {
            [[
                MenuItem(say("작업실로 꺼내기"), .undo) { plop.unarchive(threads: [chat.id]) },
                MenuItem(say("지우기"), .trash, isDanger: true) { plop.delete(threads: [chat.id]) },
            ]]
        }
        .slides(chat.title) {
            [
                SlideAct(say("꺼내기"), .unarchive) { plop.unarchive(threads: [chat.id]) },
                SlideAct(say("삭제"), .trash, isDanger: true) { plop.delete(threads: [chat.id]) },
            ]
        }
    }

    private var sub: String? {
        guard !Taste.isMac else { return chat.project }
        let words = [chat.project, chat.updated.map { say("\(Moment.date($0)) 보관") }].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    private var back: some View {
        GlassButton(say("꺼내기"), size: .small) { plop.unarchive(threads: [chat.id]) }
    }
}
