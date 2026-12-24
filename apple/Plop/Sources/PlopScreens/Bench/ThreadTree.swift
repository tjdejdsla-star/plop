#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// Mac 작업실의 왼쪽: 물방울, 프로젝트와 그 안의 스레드, 새 스레드. 이름을 누르면 그 방이, 꺾쇠를 누르면 접히고 펴진다.
public struct ThreadTree: View {
    /// 새 스레드가 들어갈 프로젝트. 지금 보고 있는 것이다.
    private let project: String?
    /// 모든 스레드를 한 목록으로.
    private let showAll: () -> Void
    private let newProject: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @State private var hand = Hand()

    public init(project: String?, showAll: @escaping () -> Void, newProject: @escaping () -> Void) {
        self.project = project
        self.showAll = showAll
        self.newProject = newProject
    }

    public var body: some View {
        VStack(spacing: 0) {
            Button { go(.home) } label: {
                WaterDrop(size: 80).frame(maxWidth: .infinity).frame(height: 104).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(say("홈"))
            .accessibilityLabel(say("홈"))
            TreeHead(board: plop.threads.board, names: names, showAll: showAll, newProject: newProject)
            rows
            fresh
        }
        .padding(.leading, 12)
        .padding(.trailing, 6)
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    private var names: [String] { plop.threads.board.names(plop.projects.cards.value ?? []) }

    private var rows: some View {
        ScrollViewReader { place in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 10) {
                    ForEach(names, id: \.self) { TreeRoom(name: $0, hand: hand) }
                    if plop.threads.board.rooms[""] != nil { TreeRoom(name: "", hand: hand) }
                    if plop.projects.cards.value?.isEmpty == true { DeskPill(say("프로젝트 만들기"), action: newProject).padding(12) }
                }
                .padding(.trailing, 2)
            }
            .scrollIndicators(.never)
            .onChange(of: here?.thread) { if let id = here?.thread { withAnimation(Move.small) { place.scrollTo(id) } } }
        }
        .frame(maxHeight: .infinity)
    }

    private var fresh: some View {
        Button { if let project { go(.room(project, .fresh)) } else { newProject() } } label: {
            HStack(spacing: 9) {
                Glyph(.write, 13)
                Text(say("새 스레드")).type(13, .medium)
                Spacer(minLength: 0)
                Text(verbatim: "⌘ N").type(11).foregroundStyle(Tone.faint)
            }
            .foregroundStyle(Tone.text)
            .padding(.horizontal, 13)
            .frame(height: 38)
            .background(Tone.chosen, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(say("새 스레드"))
        .padding(.horizontal, 3)
        .padding(.vertical, 10)
    }
}

/// "프로젝트" 줄: 상태로 거르기, 목록에서 찾기, 새 프로젝트.
private struct TreeHead: View {
    @Bindable var board: Board
    let names: [String]
    let showAll: () -> Void
    let newProject: () -> Void
    @Environment(\.go) private var go
    @State private var finds = false
    @State private var typing = false

    var body: some View {
        VStack(spacing: 6) {
            HStack(spacing: 2) {
                Text(say("프로젝트")).type(12, .medium).foregroundStyle(Tone.faint).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 4)
                DeskMenu(say("상태로 보기"), radius: 7) { looks } face: { look }.fixedSize().padding(.trailing, 3)
                DeskButton(.search, say("목록에서 찾기"), size: 12, side: 24) {
                    finds.toggle()
                    typing = finds
                    if !finds { board.sought = "" }
                }
                DeskButton(.plus, say("새 프로젝트"), size: 13, side: 24, action: newProject)
            }
            .padding(.leading, 10)
            .padding(.trailing, 3)
            if finds {
                TextField(say("목록에서 찾기"), text: $board.sought)
                    .textFieldStyle(.plain)
                    .type(13)
                    .padding(9)
                    .background(Tone.chosen, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                    .modifier(TypesAtOnce(isOn: typing))
                    .onKeyPress(.escape) {
                        (finds, board.sought) = (false, "")
                        return .handled
                    }
            }
        }
        .padding(.vertical, 6)
    }

    /// 거르지 않으면 "모두", 거르면 그 상태의 표시.
    @ViewBuilder private var look: some View {
        if let only = board.only, only.treeMark != .none {
            only.treeMark.frame(width: 24, height: 24)
        } else {
            Text(board.only?.name ?? say("모두")).type(12).padding(.horizontal, 5).frame(height: 24)
        }
    }

    private var looks: [[MenuItem]] {
        let kinds: [Bench.Phase?] = [nil, .mine, .working, .fresh, .waiting, .later, .done]
        let isAllShut = names.allSatisfy(board.isShut)
        return [
            kinds.map { kind in MenuItem(kind?.name ?? say("모두"), chosen: board.only == kind) { board.only = kind } },
            [MenuItem(isAllShut ? say("프로젝트 모두 펼치기") : say("프로젝트 모두 접기")) { names.forEach { board.shut($0, !isAllShut) } }],
            [
                MenuItem(say("모든 스레드 보기"), action: showAll),
                MenuItem(say("프로젝트 모두 보기")) { go(.projects) },
                MenuItem(say("보관한 스레드")) { go(.archive) },
            ],
        ]
    }
}

/// 찾는 칸이 나타나자마자 쓸 수 있게.
private struct TypesAtOnce: ViewModifier {
    let isOn: Bool
    @FocusState private var typing: Bool

    func body(content: Content) -> some View {
        content.focused($typing).task { typing = isOn }
    }
}

/// 프로젝트 하나와 그 안의 스레드.
private struct TreeRoom: View {
    let name: String
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.sure) private var sure
    @State private var takes = false

    var body: some View {
        let board = plop.threads.board
        let rows = board.tree[name] ?? []
        let isShut = board.isShut(name)
        // 거르는 동안에는 맞는 줄이 있는 프로젝트와, 이름이 맞는 프로젝트만 남는다
        if !rows.isEmpty || board.only == nil && (board.sought.isEmpty || name.localizedCaseInsensitiveContains(board.sought)) {
            VStack(spacing: 1) {
                head(rows, isShut)
                if !isShut { ForEach(rows) { TreeLine(row: $0, hand: hand).id($0.id) } }
            }
        }
    }

    private var isHere: Bool { here == .room(name) }
    private var title: String { name.isEmpty ? say("그 밖의 일") : name }

    private func head(_ rows: [Bench], _ isShut: Bool) -> some View {
        Button { go(.room(name)) } label: {
            HStack(spacing: 9) {
                Glyph(.project, 13).foregroundStyle(Tone.muted).frame(width: 16)
                Text(title).type(14, isHere ? .semibold : .medium).lineLimit(1)
                Spacer(minLength: 0)
                if isShut, let first = rows.map(\.phase).min(), first.treeMark != .none { first.treeMark.frame(width: 16) }
            }
            .padding(.leading, 28)
            .padding(.trailing, 7)
            .frame(height: 34)
        }
        .buttonStyle(DeskStyle(chosen: isHere || takes, radius: 9, ink: Tone.text))
        .help(say("\(title) 대화"))
        .overlay(alignment: .leading) { fold(isShut) }
        .modifier(RoomMenu(name: name, plop: plop, go: go, sure: sure))
        .dropDestination(for: URL.self) { urls, _ in take(urls) } isTargeted: { takes = $0 && !name.isEmpty }
    }

    private func fold(_ isShut: Bool) -> some View {
        Button { withAnimation(Move.small) { plop.threads.board.shut(name, !isShut) } } label: {
            Glyph(.next, 10, .medium).foregroundStyle(Tone.muted).rotationEffect(.degrees(isShut ? 0 : 90)).frame(width: 24, height: 26)
        }
        .buttonStyle(DeskStyle(radius: 7))
        .padding(.leading, 2)
        .accessibilityLabel(isShut ? say("\(title) 펼치기") : say("\(title) 접기"))
    }

    /// 스레드를 끌어다 놓으면 이 프로젝트로 옮긴다.
    private func take(_ urls: [URL]) -> Bool {
        let threads = urls.compactMap { Place($0)?.thread }
        guard !threads.isEmpty, !name.isEmpty else { return false }
        threads.forEach { plop.move(thread: $0, to: name) }
        return true
    }
}

private struct RoomMenu: ViewModifier {
    let name: String
    let plop: Plop
    let go: Go
    let sure: Sure

    func body(content: Content) -> some View {
        if name.isEmpty {
            content.heldMenu { [[MenuItem(say("프로젝트 대화 열기"), .talk) { go(.room(name)) }]] }
        } else {
            content.heldMenu {
                [ProjectActs.desk(name, go)]
                    + ProjectActs(
                        name: name, isPinned: plop.projects.cards.value?.first { $0.name == name }?.isPinned ?? false,
                        plop: plop, go: go, sure: sure, hasStart: true
                    ).groups
            }
        }
    }
}

private struct TreeLine: View {
    let row: Bench
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.apart) private var apart

    var body: some View {
        if hand.deed(on: row.id) == .rename {
            RenameField(row.title, done: hand.drop) { plop.rename(thread: row.id, $0) }
        } else {
            line
                .heldMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart, picks: false).groups }
                .popup(hand.isOpen(on: row.id)) { ThreadPanel(row: row, deed: hand.deed(on: row.id)) }
                .draggable(Place.thread(row.id).url ?? URL(filePath: "/"))
        }
    }

    /// 같은 프로젝트에 같은 이름이 또 있으면 번호로 가린다.
    private var title: String { plop.threads.board.twins.contains(row.id) ? "\(row.title) · #\(row.id)" : row.title }

    private var line: some View {
        let isHere = here?.thread == row.id
        return Button { go(.thread(row.id)) } label: {
            HStack(spacing: 9) {
                ThreadDot(ai: row.worker?.ai).frame(width: 8)
                Text(title).type(13, isHere ? .semibold : .regular).lineLimit(1).truncationMode(.tail)
                    .frame(maxWidth: .infinity, alignment: .leading)
                row.phase.treeMark.frame(width: 16)
            }
            .padding(.leading, 33)
            .padding(.trailing, 7)
            .frame(height: 32)
        }
        .buttonStyle(DeskStyle(chosen: isHere, radius: 9))
        .help([row.title, row.phase == .done ? nil : row.phase.name].compactMap(\.self).joined(separator: " · "))
        .accessibilityLabel(row.title)
        .accessibilityValue(row.phase.name)
        .accessibilityAddTraits(isHere ? .isSelected : [])
    }
}

/// 맡은 AI 의 점. 아직 정해지지 않았으면 작은 회색 점.
public struct ThreadDot: View {
    private let ai: AI?

    public init(ai: AI?) { self.ai = ai }

    public var body: some View {
        if let ai { EngineDot(ai.dot, side: 7) } else { Circle().fill(Tone.faint).frame(width: 6, height: 6).accessibilityHidden(true) }
    }
}
#endif
