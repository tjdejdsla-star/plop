#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 아이폰의 프로젝트 목록. 이름을 누르면 방으로 가고, 꺾쇠를 누르면 그 자리에서 스레드들이 펼쳐진다.
struct ProjectList: View {
    let all: [Project]
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.isElsewhere) private var isElsewhere
    @Environment(\.entered) private var entered
    @Environment(\.accessibilityReduceMotion) private var isCalm
    @Environment(\.sure) private var sure
    @State private var fold = ProjectFold()
    @State private var hand = Hand()
    @State private var word = ""
    /// 만들고 있는 프로젝트의 이름. 아직 짓지 않았으면 빈 글.
    @State private var making: String?
    /// 아래 칸이 찾는 칸에서 맡기는 칸으로 바뀌었나.
    @State private var isAsking = false
    /// 이미 그 자리로 굴려 둔 것.
    @State private var reached: Paths.Entered?

    var body: some View {
        ScrollViewReader { roll in
            list.task(id: entered) { await reach(roll) }
        }
    }

    @ViewBuilder private var list: some View {
        let shelves = shelves
        Lines {
            Color.clear.frame(height: 18)
            if let making {
                NewProject(isFirst: all.isEmpty, name: making, done: made).padding(.horizontal, Space.medium).padding(.bottom, Space.large)
            }
            ForEach(shelves) { shelf in
                ProjectSection(shelf: shelf, fold: fold, hand: hand, isFound: !word.isEmpty, acts: acts(shelf)) { ask() }
                    .overlay(alignment: .top) { if shelf.id != shelves.first?.id { Hairline(from: ProjectSize.text) } }
                    // 줄이 화면 끝까지 닿는다. 안에서는 화면의 왼쪽 끝부터 잰다
                    .padding(.horizontal, -Space.small)
            }
            if shelves.isEmpty, making == nil { none }
            if Novel.maker.isIn, isNew { Row(say("“\(name)” 프로젝트 만들기"), .plus, action: { make(name) }) }
        }
        .bottomBar { bar }
        .refreshable {
            await plop.projects.cards.reload()
            await plop.threads.bench.reload()
        }
        .task { await plop.threads.bench.watch() }
        // 다른 탭으로 가면 찾던 말과 쓰는 칸을 거둔다. 쓰던 글은 남는다
        .onChange(of: isElsewhere) { if isElsewhere { (word, isAsking) = ("", false) } }
        .task { plop.settings.permission.know() }
    }

    private var shelves: [ProjectShelf] {
        let shelves = ProjectShelf.all(all, plop)
        return Sift(word).map { sift in shelves.compactMap { $0.found(sift) } } ?? shelves
    }

    /// 이름을 눌러 들어온 프로젝트를 펼치고 그 자리로 굴린다. 뒤로 오면 거기에 있다.
    private func reach(_ roll: ScrollViewProxy) async {
        guard let entered, entered != reached else { return }
        fold.enter(entered.room)
        // 펼친 높이가 잡힌 뒤에
        try? await Task.sleep(for: .milliseconds(320))
        guard !Task.isCancelled else { return }
        reached = entered
        withAnimation(isCalm ? nil : ProjectSize.move) { roll.scrollTo(entered.room, anchor: UnitPoint(x: 0.5, y: 0.1)) }
    }

    // MARK: 아래 칸

    @ViewBuilder private var bar: some View {
        if isAsking {
            VStack(spacing: 0) {
                BarAside(say("맡기기")) {
                    plop.pens[.new()].isTyping = false
                    withAnimation(Move.small) { isAsking = false }
                }
                WriteBar(.new(), say("\(say("그 밖의 일"))에 요청")) { _ in isAsking = false }
            }
        } else {
            FindBar($word, say("프로젝트와 일 찾기"))
        }
    }

    private func ask() {
        withAnimation(Move.small) { isAsking = true }
        plop.pens[.new()].isTyping = true
    }

    // MARK: 만들기

    private var name: String { word.trimmingCharacters(in: .whitespacesAndNewlines) }
    /// 찾는 이름의 프로젝트가 아직 없다.
    private var isNew: Bool { !name.isEmpty && !all.contains { $0.name.localizedCaseInsensitiveCompare(name) == .orderedSame } }

    private func make(_ name: String) {
        word = ""
        withAnimation(Move.small) { making = name }
    }

    private func made(_ name: String?) {
        withAnimation(Move.small) { making = nil }
        if let name { go(.room(name)) }
    }

    @ViewBuilder private var none: some View {
        if name.isEmpty {
            Blank(say("프로젝트 없음"), .project) { if Novel.maker.isIn { GlassButton(say("새 프로젝트"), .plus) { make("") } } }
        } else {
            Blank(say("‘\(name)’ 검색 결과 없음"), .search)
        }
    }

    private func acts(_ shelf: ProjectShelf) -> ProjectActs {
        ProjectActs(name: shelf.name, isPinned: shelf.isPinned, plop: plop, go: go, sure: sure, renamed: { fold.rename(shelf.name, to: $0) }, maker: { make("") })
    }
}

/// 목록의 세로줄들. 화면의 왼쪽 끝과 오른쪽 끝에서 잰다.
enum ProjectSize {
    /// 이름과 줄의 글이 시작하는 자리.
    static let text: CGFloat = 50
    /// 상태 표시의 오른쪽 끝. 그 뒤는 꺾쇠의 자리다.
    static let sign: CGFloat = 50
    /// 제목 왼쪽에 걸린 AI 점의 가운데까지.
    static let dot: CGFloat = 16
    /// 펼치고 접는 움직임.
    static let move = Animation.spring(response: 0.4, dampingFraction: 0.68)
}

/// 프로젝트 하나: 이름 줄과 펼친 곳.
private struct ProjectSection: View {
    let shelf: ProjectShelf
    let fold: ProjectFold
    let hand: Hand
    /// 찾는 중이라 접어 둔 것도 펴서 보인다.
    let isFound: Bool
    let acts: ProjectActs
    let ask: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let isOpen = isFound || fold.open.contains(shelf.id)
        VStack(alignment: .leading, spacing: 0) {
            head(isOpen)
            Unfold(isOpen: isOpen) {
                ProjectBody(shelf: shelf, hand: hand, acts: acts.short, isWhole: isFound || fold.whole.contains(shelf.id)) { fold.whole.insert(shelf.id) } ask: { ask() }
            }
        }
    }

    private func head(_ isOpen: Bool) -> some View {
        HStack(spacing: 0) {
            Button { shelf.isLoose ? fold.flip(shelf.id) : go(.room(shelf.name)) } label: { name(isOpen) }
                .accessibilityElement(children: .combine)
                .accessibilityHint(shelf.isLoose ? "" : say("대화방 열기"))
            Button { fold.flip(shelf.id) } label: {
                Glyph(.down, 13, .semibold).foregroundStyle(Tone.trace)
                    .rotationEffect(.degrees(isOpen ? 180 : 0))
                    .animation(ProjectSize.move, value: isOpen)
                    .frame(width: 44, height: Extent.row)
                    .padding(.trailing, 6)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel(isOpen ? say("\(shelf.name) 접기") : say("\(shelf.name) 펼치기"))
        }
        .buttonStyle(PressStyle())
        .feel(isOpen)
        .background(Tone.page)
        .heldMenu { shelf.isLoose ? [] : acts.short }
        .slides(shelf.name, inset: 0) { shelf.isLoose ? [] : acts.slides }
    }

    private func name(_ isOpen: Bool) -> some View {
        HStack(spacing: 10) {
            ProjectMark(shelf.name, 11.2, .light).foregroundStyle(Tone.strong).frame(width: 20, height: 20)
            Text(shelf.name).type(.head).foregroundStyle(Tone.strong).lineLimit(1)
            Spacer(minLength: Space.small)
            if shelf.mine > 1 { Text("\(shelf.mine)").type(.sub).foregroundStyle(Tone.faint) }
            // 펼치면 같은 상태가 바로 아래 줄에 보인다
            PhaseSign(phase: shelf.phase).opacity(isOpen ? 0 : 1).animation(ProjectSize.move, value: isOpen)
                .frame(width: 20)
        }
        .padding(.leading, Space.side)
        .frame(minHeight: Extent.row)
        .contentShape(Rectangle())
    }

}

/// 그 자리에서 펼쳐지고 접히는 것. 내용은 제 높이로 서 있고 아래쪽부터 가려진다.
struct Unfold<Content: View>: View {
    let isOpen: Bool
    let content: Content
    /// 접히는 동안에도 보여야 해서, 다 접힌 뒤에 치운다.
    @State private var isLive: Bool
    @State private var part: CGFloat

    init(isOpen: Bool, @ViewBuilder content: () -> Content) {
        self.isOpen = isOpen
        self.content = content()
        _isLive = State(initialValue: isOpen)
        _part = State(initialValue: isOpen ? 1 : 0)
    }

    var body: some View {
        Reveal(part: part) { VStack(alignment: .leading, spacing: 0) { if isLive { content } } }
            .clipped()
            .allowsHitTesting(isOpen)
            .accessibilityHidden(!isOpen)
            .onChange(of: isOpen) { _, open in
                if open { isLive = true }
                withAnimation(ProjectSize.move) { part = open ? 1 : 0 } completion: { if part == 0 { isLive = false } }
            }
    }
}

private nonisolated struct Reveal: Layout {
    var part: CGFloat
    var animatableData: CGFloat {
        get { part }
        set { part = newValue }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let size = subviews.first?.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil)) ?? .zero
        return CGSize(width: proposal.width ?? size.width, height: size.height * max(0, part))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: nil))
    }
}

/// 화면 끝에서 끝까지 가는 줄을 누르는 동안의 바탕.
struct PressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.background(configuration.isPressed ? Tone.hover : .clear)
    }
}
#endif
