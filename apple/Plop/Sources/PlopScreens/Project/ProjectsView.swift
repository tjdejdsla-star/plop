import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 프로젝트 목록. Mac 은 카드마다 이름과 최근 스레드 셋까지, 아이폰은 그 자리에서 펼쳐지는 줄. 날짜는 적지 않는다.
public struct ProjectsView: View {
    @Environment(Plop.self) private var plop

    public init() {}

    public var body: some View {
        #if os(macOS)
        ProjectCards()
        #else
        Leaf(say("프로젝트"), .plain) { Loaded(plop.projects.cards) { ProjectList(all: $0) } wait: { LinesWait() } }
        #endif
    }
}

#if os(macOS)
private struct ProjectCards: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var word = ""
    @State private var shown: [Project] = []
    @State private var making = false

    var body: some View {
        Leaf(say("프로젝트"), .plain) {
            Loaded(plop.projects.cards) { all in
                Column(gap: Space.medium) {
                    if making || all.isEmpty { NewProject(isFirst: all.isEmpty) { made($0) } }
                    if all.count > 6 { Field($word, say("프로젝트 찾기"), .search) }
                    grid
                    if shown.isEmpty, !word.isEmpty { Blank(say("“\(word)”에 맞는 프로젝트가 없어요"), .search) }
                }
                .refreshable { await plop.projects.cards.reload() }
                .onChange(of: all, initial: true) { sift(all) }
                .onChange(of: word) { sift(all) }
            } wait: {
                LinesWait()
            }
        } tail: {
            BarButton(making ? .close : .plus, making ? say("그만두기") : say("새 프로젝트")) { withAnimation(Move.small) { making.toggle() } }
        }
    }

    private var grid: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 260), spacing: Space.medium, alignment: .top)], alignment: .leading, spacing: Space.medium) {
            ForEach(shown) { ProjectCard(project: $0) }
        }
    }

    private func made(_ name: String?) {
        withAnimation(Move.small) { making = false }
        if let name { go(.room(name)) }
    }

    private func sift(_ all: [Project]) {
        let found = Sift(word).map { sift in
            all.filter { project in
                sift.finds(Sift.Hay(project.name, project.about, project.threads.map(\.title).joined(separator: "\n")))
            }
        } ?? all
        shown = found.filter(\.isPinned) + found.filter { !$0.isPinned }
    }
}

/// 프로젝트 하나. 카드를 누르면 방, 안의 줄을 누르면 그 스레드.
private struct ProjectCard: View {
    let project: Project
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var renaming = false
    @State private var hand = Hand()

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if renaming {
                RenameField(project.name) { renaming = false } save: { plop.rename(project: project.name, to: $0) }.padding(Space.small)
            } else {
                // 카드 전체에 걸면 안의 스레드 줄에서도 프로젝트의 메뉴가 떠서, 스레드를 지우려다 프로젝트를 지운다
                head.heldMenu {
                    ProjectActs(name: project.name, isPinned: project.isPinned, plop: plop, go: go, rename: { renaming = true }).groups
                }
            }
            if !project.threads.isEmpty {
                Hairline(from: Space.large).padding(.trailing, Space.large)
                VStack(spacing: 0) {
                    ForEach(project.threads.prefix(3)) { ProjectLine(chat: $0, project: project.name, hand: hand) }
                }
                .padding(Space.tight)
                .denseRows()
            }
        }
        // 같은 줄의 카드는 가장 높은 것에 맞춘다
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .clipShape(.bubble)
        .plate()
    }

    private var head: some View {
        Button { go(.room(project.name)) } label: {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: Space.small) {
                    Text(project.name).type(.body, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                    Spacer(minLength: 0)
                    if project.isPinned { Glyph(.pin, 11).foregroundStyle(Tone.trace) }
                }
                if let about = project.about { Text(about).type(.sub).foregroundStyle(Tone.faint).lineLimit(2).multilineTextAlignment(.leading) }
            }
            .padding(.horizontal, Space.large)
            .padding(.vertical, Space.medium)
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint(say("프로젝트 방을 열어요"))
    }
}

/// 카드 안의 스레드 한 줄. 메뉴는 작업실의 줄과 같다.
private struct ProjectLine: View {
    let chat: Chat
    let project: String
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart

    var body: some View {
        if hand.deed(on: chat.id) == .rename {
            RenameField(chat.title, done: hand.drop) { plop.rename(thread: chat.id, $0) }
        } else {
            Row(chat.title, action: { go(.thread(chat.id)) }) { chat.mark.sign } tail: { EmptyView() }
                .heldMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart, picks: false).groups }
                .popup(hand.isOpen(on: chat.id)) { ThreadPanel(row: row, deed: hand.deed(on: chat.id)) }
        }
    }

    private var row: Bench { plop.threads.bench.value?.first { $0.id == chat.id } ?? Bench(chat, in: project) }
}
#endif

/// 프로젝트에 하는 것. 목록의 메뉴와 방의 메뉴가 같다.
struct ProjectActs {
    let name: String
    let isPinned: Bool
    let plop: Plop
    let go: Go
    let rename: () -> Void
    /// 지운 뒤에 갈 데(방에서 지웠을 때).
    var gone: () -> Void = {}

    var groups: [[MenuItem]] {
        [more + [MenuItem(say("이름 바꾸기"), .rename, action: rename)], [MenuItem(say("지우기"), .trash, isDanger: true, action: delete)]]
    }

    /// 아이폰의 "…"에 먼저 나오는 셋.
    var short: [[MenuItem]] {
        [[
            MenuItem(say("기억"), .plain) { go(.room(name, .know)) },
            MenuItem(say("이름 바꾸기"), .rename, action: rename),
            MenuItem(say("프로젝트 삭제"), .trash, action: delete),
        ]]
    }

    var more: [MenuItem] {
        let isMuted = plop.settings.notice?.mutedProjects.contains(name) ?? false
        return [
            MenuItem(say("새 스레드"), .write) { go(.newThread(project: name)) },
            MenuItem(isPinned ? say("고정 풀기") : say("고정"), isPinned ? .unpin : .pin) { plop.pin(project: name, !isPinned) },
            MenuItem(isMuted ? say("알림 다시 받기") : say("알림 조용히"), isMuted ? .bell : .mute) { plop.mute(project: name, !isMuted) },
        ]
    }

    private func delete() {
        plop.delete(project: name)
        gone()
    }
}
