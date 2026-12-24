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
        let isEmpty = plop.threads.archived.value?.isEmpty
        SettingsFrame(.archive) {
            SettingPage(say("보관한 스레드"), lead: isEmpty == true ? say("보관한 스레드가 없어요.") : nil) {
                Loaded(plop.threads.archived, asLine: 0) { all in
                    VStack(spacing: 0) {
                        if !all.isEmpty {
                            if Taste.isMac { Field($word, Self.find, .search).padding(.bottom, Space.medium) }
                            SettingGroup { rows }
                        }
                    }
                    .onChange(of: all, initial: true) { sift(all) }
                    .onChange(of: word) { sift(all) }
                } wait: {
                    LinesWait()
                }
            }
        }
        .bottomBar { if !Taste.isMac, isEmpty == false { FindBar($word, Self.find) } }
    }

    @ViewBuilder private var rows: some View {
        ForEach(shown) { ArchiveRow(chat: $0) }
        if shown.isEmpty, !word.isEmpty { Blank(say("“\(word)”에 맞는 스레드가 없어요"), .search) }
    }

    private static let find = say("보관한 스레드 찾기")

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
        Row(chat.title, sub: sub, action: { go(.thread(chat.id)) }) {} tail: { back.hidden().accessibilityHidden(true) }
        // 줄도 단추라, 그 안에 넣은 단추는 화면 읽기에 나오지 않는다. 자리만 비우고 위에 얹는다
        .overlay(alignment: .trailing) { back.padding(.trailing, pick(Space.medium, 0)) }
        // 길게 누르면 줄이 판으로 떠오른다. 글이 판의 끝에 닿지 않게 옆을 넓혀 두고 자리는 도로 당긴다
        .padding(.horizontal, pick(0, 12))
        .liftedRow()
        .heldMenu { [[MenuItem(say("작업실로 꺼내기"), .undo) { takeOut() }, MenuItem(say("지우기"), .trash, isDanger: true) { delete() }]] }
        .padding(.horizontal, pick(0, -12))
        .slides(chat.title) {
            [SlideAct(say("꺼내기"), .unarchive) { takeOut() }, SlideAct(say("삭제"), .trash, isDanger: true) { delete() }]
        }
    }

    private var sub: String? {
        let words = [chat.project, chat.updated.map { say("\($0.formatted(.dateTime.month(.wide).day())) 보관") }].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    private var back: some View { GlassButton(say("꺼내기"), size: .small) { takeOut() } }

    private func takeOut() { plop.unarchive(threads: [chat.id]) }
    private func delete() { plop.delete(threads: [chat.id]) }
}
