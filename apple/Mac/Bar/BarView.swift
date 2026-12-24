import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 메뉴 막대의 판: 지금 형편, 내 차례, 하는 중, 한 줄 보내기.
struct BarView: View {
    static let width: CGFloat = 340
    /// 판이 자랄 수 있는 만큼.
    static let room = CGSize(width: width + Slip<EmptyView>.margin * 2, height: 700)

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
            BarHead(plop: plop, glance: glance, show: show, quit: quit)
            Hairline()
            CoreLine().padding([.horizontal, .top], Space.medium)
            BarLists(plop: plop, glance: glance)
            VStack(spacing: Space.small) {
                if let said { BarSaid(line: said, plop: plop).id(said.id) }
                HomeNotes(plop: plop)
                WriteBar(.home) { said = $0 }
            }
            .padding(.top, Space.small)
        }
        .animation(Move.small, value: said?.id)
        .denseRows()
        // 새 결과의 수는 스레드 목록이 센다
        .task(id: plop.id) { plop.threads.bench.know() }
    }
}

/// 맨 윗줄: 지금 무엇을 하고 있나, 큰 창 열기, 그 밖.
private struct BarHead: View {
    let plop: Plop
    let glance: Glance
    let show: (Place?) -> Void
    let quit: () -> Void

    var body: some View {
        HStack(spacing: 6) {
            Text(words).type(.sub, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
            Spacer(minLength: Space.small)
            GlassButton(say("plop 열기"), size: .small) { show(nil) }
            BarMenu(.dots, say("더 보기")) {
                [
                    [MenuItem(glance.isPaused ? say("다시 시작") : say("잠시 멈추기"), sub: glance.isPaused ? nil : say("새 일을 시작하지 않아요")) { plop.hold(!glance.isPaused) }]
                        + (plop.work.going.isEmpty ? [] : [MenuItem(say("모두 멈추기"), sub: say("하던 일까지 그만둬요")) { plop.stopAll() }]),
                    [MenuItem(say("설정")) { show(.settings(nil)) }],
                    [MenuItem(say("plop 끄기"), sub: say("맡긴 일은 이어서 해요"), action: quit)],
                ]
            }
        }
        .padding(.leading, Space.large)
        .padding(.trailing, Space.medium)
        .frame(minHeight: 46)
    }

    private var words: String {
        if plop.reach != .live { return plop.reach == .joining ? say("연결하는 중") : say("연결이 끊겼어요") }
        if glance.turns > 0 { return say("내 차례 \(glance.turns)개") }
        if glance.isPaused { return say("잠깐 멈춤") }
        return glance.going.isEmpty ? say("쉬는 중") : say("하는 중 \(glance.going.count)개")
    }
}

private struct BarLists: View {
    let plop: Plop
    let glance: Glance
    @Environment(\.go) private var go
    @State private var tall: CGFloat = most
    private static let most: CGFloat = 540
    /// 다 보이지 않으면 나머지는 큰 창에서.
    private static let cards = 3, rows = 4

    var body: some View {
        let turns = plop.work.turns
        // 누르면 나오는 목록과 같은 수를 센다
        let fresh = plop.threads.board.counts[.fresh] ?? 0
        if !turns.isEmpty || !glance.going.isEmpty || fresh > 0 {
            ScrollView {
                VStack(spacing: Space.small) {
                    ForEach(turns.prefix(Self.cards)) { TurnCard($0, .small) }
                    if turns.count > Self.cards { more(say("내 차례 \(turns.count - Self.cards)개 더")) { go(.turns) } }
                    if !glance.going.isEmpty { going }
                    if fresh > 0 {
                        Row(say("새 결과 \(fresh)개"), opens: true) { open(.fresh) } lead: { PlopDesign.Mark.fresh.frame(width: PlopDesign.Mark.slot) } tail: { EmptyView() }
                    }
                }
                .padding(Space.medium)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollIndicators(.never)
            // 답이나 본체의 형편이 함께 나오면 목록이 그만큼 물러난다
            .frame(maxHeight: min(tall, Self.most))
            .animation(Move.small, value: turns.map(\.id))
        }
    }

    private var going: some View {
        VStack(spacing: 0) {
            ForEach(glance.going.prefix(Self.rows)) { one in
                Row(one.title, sub: one.now, note: one.count) { go(.thread(one.id)) } lead: { PlopDesign.Mark.running.frame(width: PlopDesign.Mark.slot) } tail: { EmptyView() }
            }
            if glance.going.count > Self.rows { more(say("외 \(glance.going.count - Self.rows)개")) { open(.working) } }
        }
    }

    private func more(_ words: String, _ act: @escaping () -> Void) -> some View {
        WordButton(words, .next, step: .sub, action: act).frame(maxWidth: .infinity)
    }

    /// 작업실을 그것만 걸러 연다.
    private func open(_ filter: Bench.Filter) {
        plop.threads.board.showAll()
        plop.threads.board.filter = filter
        go(.bench)
    }
}

/// 방금 보낸 말이 어떻게 되었나. 보내지 못한 까닭은 `HomeNotes` 가 말한다.
private struct BarSaid: View {
    let line: Line
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        if let thread = plop.landed[line.id] {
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
