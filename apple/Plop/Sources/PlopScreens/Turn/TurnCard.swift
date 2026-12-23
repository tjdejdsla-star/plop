import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 답할 것 하나. 그 자리에서 답한다. 어느 화면에서나 이 카드 하나만 쓴다.
///
///     TurnCard(turn)            온전한 카드
///     TurnCard(turn, .head)     스레드의 머리. 스레드 이름을 적지 않는다
///     TurnCard(turn, .small)    메뉴 막대와 노치
public struct TurnCard: View {
    public enum Look: Sendable { case whole, head, small }

    private let turn: Turn
    private let look: Look

    public init(_ turn: Turn, _ look: Look = .whole) {
        self.turn = turn
        self.look = look
    }

    public var body: some View {
        if let hold = turn.need.hold {
            HoldLine(hold: hold, turn: turn)
        } else {
            TurnFace(turn: turn, look: look)
        }
    }
}

extension EnvironmentValues {
    /// 여러 장이 놓인 곳에서 지금 답할 카드. 단추의 뜻을 한 번만 풀어 적고, 고르는 줄에 글쇠 번호를 보인다.
    @Entry var isFirstTurn = false
    /// 아이폰이 직접 하는 일(캘린더에 넣기, 문자 쓰기 …). 아이폰 앱이 깔아 준다. 없으면 어디서 누를지만 말한다.
    @Entry public var phoneHand: PhoneHand?
}

/// 카드의 `phone` 단추를 받아 이 폰에서 하고, 못 하면 까닭을 돌려준다. 결과를 본체에 알리는 것까지 맡는다.
public struct PhoneHand {
    let run: (Need.Act.Move, Turn) async -> String?

    public init(_ run: @escaping (Need.Act.Move, Turn) async -> String?) {
        self.run = run
    }
}

private struct TurnFace: View {
    let turn: Turn
    let look: TurnCard.Look
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.isFirstTurn) private var isFirst
    @Environment(\.phoneHand) private var hand
    /// 이 기기에서 할 수 없는 단추를 눌렀을 때 까닭 한 줄.
    @State private var cannot: String?

    private var need: Need { turn.need }

    var body: some View {
        Card(pad: look == .small ? Space.medium : Space.large) {
            VStack(alignment: .leading, spacing: look == .small ? Space.small : Space.medium) {
                VStack(alignment: .leading, spacing: Space.tight) {
                    TurnHead(turn: turn, look: look)
                    words
                }
                facts
                answers
                feet
            }
        }
        .transition(.opacity)
        // 같은 이름의 단추가 카드마다 있다. 화면 읽기가 어느 카드인지 말할 수 있게 묶는다
        .accessibilityElement(children: .contain)
        .accessibilityLabel(need.text)
    }

    // MARK: 글

    @ViewBuilder private var words: some View {
        let text = Text(need.text).type(.row, .semibold).foregroundStyle(Tone.strong).multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
        if let memo = need.memo, need.kind == .memo {
            Button { go(.memo(memo)) } label: { text }.buttonStyle(DimStyle())
        } else {
            text.lineLimit(look == .small ? 3 : nil)
        }
        if let line = need.line { FoldText(line, lines: look == .small ? 2 : 4) }
    }

    @ViewBuilder private var facts: some View {
        if let clash = need.clash { ClashLine(clash: clash) }
        if let card = need.card { NewsFace(card: card) }
        if !need.shows.isEmpty { ShowStrip(shows: need.shows, bleed: look == .small ? Space.medium : Space.large) }
        if need.place != nil && need.place != need.line || need.web != nil { PlaceLine(need: need) }
        if let exact = need.exact { ExactFold(exact: exact) }
    }

    // MARK: 답

    @ViewBuilder private var answers: some View {
        let shown = need.acts.filter { !$0.isTucked }
        if need.isChoice { ChoiceRows(acts: shown, counts: isFirst, press: press) }
        if let write = need.write, look != .small || shown.isEmpty {
            WriteRow(hint: write.hint) { if Press.take() { plop.write($0, to: turn) } }
        }
        if need.opensDrafts, let job = need.job {
            ActRow(items: [.init(id: "drafts", label: say("시안 보기"), role: .main) { go(.result(job)) }], size: size)
        } else if !need.isChoice, !shown.isEmpty {
            ActRow(items: rowItems(shown) + need.acts.filter(\.isTucked).map { act in .init(id: act.id, label: act.label, role: .tuck) { press(act) } }, size: size)
        } else if shown.isEmpty, need.write == nil, let thread = turn.thread, look != .head {
            // 물음 없이 내 차례인 스레드. 가서 보는 것이 답이다
            ActRow(items: [.init(id: "open", label: say("보기"), role: .main) { go(.thread(thread)) }], size: size)
        }
    }

    @ViewBuilder private var feet: some View {
        // 단추 줄이 있으면 거기에 함께 놓였다
        let tucked = need.isChoice || need.opensDrafts || need.acts.allSatisfy(\.isTucked) ? need.acts.filter(\.isTucked) : []
        if !tucked.isEmpty || cannot != nil || need.effect != nil || explains {
            VStack(alignment: .leading, spacing: Space.tight) {
                if !tucked.isEmpty {
                    FlowRow(gap: Space.large) { ForEach(tucked) { act in WordButton(act.label, step: .sub) { press(act) } } }
                }
                if let cannot { Hint(cannot, .info) }
                if let effect = need.effect { Hint(effect) }
                if explains { Hint(say("허용은 기억하고, 이번만은 다음에 또 물어요")) }
            }
        }
    }

    /// 셋이 다 있는 카드에서만 다른 점을 말한다. 여러 장이면 맨 앞에 한 번.
    private var explains: Bool {
        need.effect == nil && look != .small && (isFirst || look == .head) && need.acts.contains(where: \.isOnce)
            && ["allow", "deny"].allSatisfy { id in need.acts.contains { $0.id == id } }
    }

    private var size: GlassButton.Size { look == .small ? .small : .regular }

    private func rowItems(_ acts: [Need.Act]) -> [ActRow.Item] {
        acts.enumerated().map { i, act in
            ActRow.Item(
                id: act.id, label: act.label, role: act == need.main ? .main : act.isOnce ? .near : .side,
                key: isFirst && i < 3 ? act == need.main ? "⏎" : "\(i + 1)" : nil
            ) { press(act) }
        }
    }

    private func press(_ act: Need.Act) {
        guard Press.take() else { return }
        let left = plop.press(act, on: turn)
        switch left {
        case .write:
            if let thread = turn.thread {
                plop.pens[.thread(thread)].isTyping = true
                go(.thread(thread))
            } else if let job = need.job {
                plop.pens[.job(job)].isTyping = true
                go(.result(job))
            }
        case .phone:
            guard let hand, let left else { return withAnimation(Move.small) { cannot = say("아이폰 plop 에서 눌러 주세요") } }
            Task { cannot = await hand.run(left, turn) }
        default: break
        }
    }
}

/// 이름과 남은 시간, X.
private struct TurnHead: View {
    let turn: Turn
    let look: TurnCard.Look
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        HStack(spacing: 6) {
            if look == .head {
                PlopDesign.Mark.turn.frame(width: 12).accessibilityHidden(true)
                Text(say("내 차례")).type(.sub, .semibold).foregroundStyle(Tone.strong)
            } else {
                name
            }
            Spacer(minLength: Space.small)
            if let until = turn.need.until {
                TimelineView(.everyMinute) { now in
                    if let left = Moment.left(until: until, now: now.date) { Text(left).type(.sub).foregroundStyle(Tone.faint) }
                }
                .fixedSize()
            }
            if turn.need.close != nil { close }
        }
        .frame(minHeight: 20)
    }

    @ViewBuilder private var name: some View {
        let face = HStack(spacing: 6) {
            if let ai = turn.ai { EngineDot(ai.dot, side: 7) }
            Text(turn.title).type(.sub).foregroundStyle(Tone.muted).lineLimit(1)
        }
        if let thread = turn.thread {
            // 모양만 넓히면 Mac 에서는 보이는 크기만 눌린다
            Button { go(.thread(thread)) } label: { face.padding(8).contentShape(Rectangle()) }
                .buttonStyle(DimStyle())
                .accessibilityHint(say("스레드를 열어요"))
                .padding(-8)
        } else {
            face
        }
    }

    private var close: some View {
        CloseButton(say("내 차례에서 빼기")) { if Press.take() { plop.close(turn) } }
    }
}

/// 답하자마자 다음 카드가 그 자리로 올라온다. 두 번 누른 손이 다음 것까지 답하지 않게 잠깐 받지 않는다.
enum Press {
    private static var last = ContinuousClock.now - .seconds(1)

    static func take() -> Bool {
        let now = ContinuousClock.now
        guard now - last > .milliseconds(400) else { return false }
        last = now
        return true
    }
}

/// 몇 초 기다렸다 하는 동안 카드 자리에 놓이는 한 줄. 그 안에 거둘 수 있다.
private struct HoldLine: View {
    let hold: Need.Hold
    let turn: Turn
    @Environment(Plop.self) private var plop

    var body: some View {
        Card(pad: Space.medium) {
            HStack(spacing: Space.small) {
                TimelineView(.periodic(from: hold.ends.addingTimeInterval(-60), by: 1)) { now in
                    let left = Int(hold.ends.timeIntervalSince(now.date).rounded(.up))
                    Text(hold.line(left: left)).type(.row, .medium).foregroundStyle(Tone.strong).monospacedDigit()
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.leading, Space.tight)
                if hold.undo != nil { GlassButton(say("취소"), size: .small) { plop.takeBack(turn) } }
            }
        }
        .transition(.opacity)
    }
}
