import AppKit
import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 메뉴 막대의 판: 한 줄 보내기, 내 차례, 새 결과와 하는 중, 큰 창 열기.
struct BarView: View {
    static let width: CGFloat = 340
    /// 판이 자랄 수 있는 만큼.
    static let room = CGSize(width: width + Slip<EmptyView>.margin * 2, height: 820)

    let computers: Computers
    /// 큰 창에서 연다. 자리를 주지 않으면 보던 그대로.
    let show: (Place?) -> Void
    let quit: () -> Void

    var body: some View {
        if let plop = computers.plop {
            Slip(width: Self.width) { BarFace(plop: plop, show: show, quit: quit) }
                .frame(maxHeight: .infinity, alignment: .top)
                .takesDrops(at: .home)
                .furnished(by: plop)
                .environment(\.go, Go { show($0) })
        }
    }
}

private struct BarFace: View {
    let plop: Plop
    let show: (Place?) -> Void
    let quit: () -> Void
    /// 여기서 방금 보낸 말.
    @State private var said: Line?

    var body: some View {
        let glance = plop.glance
        VStack(spacing: 0) {
            BarPen { said = $0 }
            Snug {
                VStack(spacing: Space.small) {
                    if let said { BarSaid(line: said, plop: plop).id(said.id) }
                    HomeNotes(plop: plop, tellsState: false)
                    CoreLine().padding(.horizontal, Space.medium)
                }
            }
            BarRule()
            BarTurns(turns: plop.work.turns)
            BarRows(plop: plop, glance: glance)
            BarRule()
            BarFoot(plop: plop, isPaused: glance.isPaused, show: show, quit: quit)
        }
        .animation(Move.small, value: said?.id)
        .denseRows()
        // 새 결과의 수는 스레드 목록이 센다
        .task(id: plop.id) { plop.threads.bench.know() }
    }
}

private struct BarRule: View {
    var body: some View { Rectangle().fill(Tone.line).frame(height: 1).accessibilityHidden(true) }
}

/// 속이 있을 때만 아래를 띄운다.
private struct Snug: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        var size = subviews.first?.sizeThatFits(proposal) ?? .zero
        if size.height > 0 { size.height += Space.medium }
        return size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(width: bounds.width, height: nil))
    }
}

/// 내 차례의 카드. 셋까지 여기서 바로 답하고 나머지는 큰 창에서.
private struct BarTurns: View {
    let turns: [Turn]
    @Environment(\.go) private var go
    @State private var tall: CGFloat = 80
    private static let cards = 3

    var body: some View {
        if !turns.isEmpty {
            ScrollView {
                VStack(spacing: Space.small) { ForEach(turns.prefix(Self.cards)) { TurnCard($0, .small) } }
                    .padding(10)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollIndicators(.never)
            // 답이나 본체의 형편이 함께 나오면 카드가 그만큼 물러난다
            .frame(maxHeight: min(460, max(80, tall)))
            .animation(Move.small, value: turns.map(\.id))
            if turns.count > Self.cards {
                BarRow(say("내 차례 \(turns.count)")) { go(.turns) }.padding([.horizontal, .bottom], 6)
            }
            BarRule()
        }
    }
}

/// 새 결과와 하는 중인 스레드. 아무것도 없으면 지금 형편을 한 줄로.
private struct BarRows: View {
    let plop: Plop
    let glance: Glance
    @Environment(\.go) private var go
    private static let most = 4

    var body: some View {
        // 누르면 나오는 목록과 같은 수를 센다
        let fresh = plop.threads.board.counts[.fresh] ?? 0, going = glance.going, isLong = going.count > Self.most
        VStack(spacing: 0) {
            if let state = state(isEmpty: glance.turns == 0 && going.isEmpty && fresh == 0) { BarRow(state, mark: plop.reach == .live ? .waiting : nil) }
            if fresh > 0 { BarRow(say("새 결과 \(fresh)"), mark: .fresh) { go(.turns) } }
            ForEach(going.prefix(isLong ? Self.most - 1 : Self.most)) { one in
                BarRow(one.title, mark: .running) { go(.thread(one.id)) }
            }
            if isLong { BarRow(say("외 \(going.count - Self.most + 1)개"), isFaint: true, action: openGoing) }
        }
        .padding(6)
    }

    /// 이어지지 않았거나 쉬게 해 두었으면 다른 줄이 있어도 말한다.
    private func state(isEmpty: Bool) -> String? {
        if plop.reach != .live { return plop.reach == .joining ? say("연결하는 중") : say("연결이 끊겼어요") }
        if glance.isPaused { return say("잠깐 멈춤") }
        return isEmpty ? say("쉬는 중") : nil
    }

    /// 작업실을 하는 중인 것만 걸러 연다.
    private func openGoing() {
        plop.threads.board.showAll()
        plop.threads.board.filter = .working
        go(.bench)
    }
}

/// 맨 아랫줄: 큰 창 열기와 그 밖의 것.
private struct BarFoot: View {
    let plop: Plop
    let isPaused: Bool
    let show: (Place?) -> Void
    let quit: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            BarRow(say("plop 열기")) { show(nil) }
            Menu {
                Button(say("설정")) { show(.settings(nil)) }
                Button(say("모두 멈추기…")) { StopAll.ask(plop) }
                Button(isPaused ? say("다시 시작") : say("새 일 잠시 멈추기")) { plop.hold(!isPaused) }
                Divider()
                Button(say("끝내기"), action: quit)
            } label: {
                Glyph(.dots, 13, .medium).foregroundStyle(Tone.faint).frame(width: 38, height: 34).contentShape(Rectangle())
            }
            .menuStyle(.button)
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .fixedSize()
            .help(say("더 보기"))
            .accessibilityLabel(say("더 보기"))
        }
        .padding(6)
    }
}

/// 판의 한 줄. 이름은 왼쪽, 상태는 오른쪽. 누를 일이 없으면 글만.
private struct BarRow: View {
    let words: String
    let mark: PlopDesign.Mark?
    let isFaint: Bool
    let action: (() -> Void)?
    @State private var isOver = false

    init(_ words: String, mark: PlopDesign.Mark? = nil, isFaint: Bool = false, action: (() -> Void)? = nil) {
        self.words = words
        self.mark = mark
        self.isFaint = isFaint
        self.action = action
    }

    var body: some View {
        if let action {
            Button(action: action) { row }.buttonStyle(.plain).onHover { isOver = $0 }
        } else {
            row
        }
    }

    private var row: some View {
        HStack(spacing: 10) {
            Text(words).type(.sub).foregroundStyle(action == nil || isFaint ? Tone.faint : Tone.text).lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let mark { mark }
        }
        .padding(.leading, 12)
        .padding(.trailing, 9)
        .frame(height: 34)
        .background(isOver ? Tone.fill : .clear, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
        .contentShape(Rectangle())
    }
}

/// 방금 보낸 말이 어떻게 되었나. 보내지 못한 까닭은 `HomeNotes` 가 말한다.
private struct BarSaid: View {
    let line: Line
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        if !Novel.bar.isIn {
            if plop.refused[line.id] == nil { Text(say("맡겼어요")).type(.sub).foregroundStyle(Tone.muted).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, Space.large) }
        } else if let thread = plop.landed[line.id] {
            HStack(spacing: Space.small) {
                Text(say("새 스레드에서 하고 있어요")).type(.sub).foregroundStyle(Tone.muted)
                Spacer(minLength: Space.small)
                GlassButton(say("보기"), size: .small) { go(.thread(thread)) }
            }
            .padding(.horizontal, Space.large)
        } else if let talk = plop.reply(to: line.id), !talk.text.isEmpty {
            HomeSay(talk, most: 180).id(talk.id)
        } else if plop.refused[line.id] == nil {
            ThinkingDots().padding(.vertical, Space.small).accessibilityLabel(say("답을 기다리는 중"))
        }
    }
}
