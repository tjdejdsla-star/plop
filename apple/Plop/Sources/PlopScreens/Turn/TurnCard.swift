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
    /// 여러 장이 놓인 곳에서 지금 답할 카드. 단추에 글쇠 번호를 보인다.
    @Entry var isFirstTurn = false
    /// 셋이 다 있는 첫 카드. "허용"과 "이번만"이 어떻게 다른지 여기서 한 번 말한다.
    @Entry var explainsTurn = false
    /// 숫자 글쇠가 듣는 자리인가. 대화 아래의 카드는 글을 쓰는 칸 곁이라 듣지 않으니 번호도 보이지 않는다.
    @Entry var hasTurnKeys = true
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

extension Need {
    /// 숫자 글쇠의 차례. 화면에 보이는 왼쪽부터(고르기는 위부터) 1, 2, 3.
    var keyed: [Act] {
        let shown = acts.filter { !$0.isTucked }
        guard !isChoice, let main else { return shown }
        return shown.filter { $0 != main && !$0.isOnce } + shown.filter { $0 != main && $0.isOnce } + [main]
    }

    /// 거절, 이번만, 허용이 다 있는가. "늘"이 따로 있으면 허용이 기억하는 것이 아니다.
    var hasThree: Bool {
        hold == nil && effect == nil && acts.contains(where: \.isOnce) && main?.id == "allow"
            && acts.contains { $0.id == "deny" } && !acts.contains { $0.id == "always" }
    }
}

private struct TurnFace: View {
    let turn: Turn
    let look: TurnCard.Look
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud
    @Environment(\.isFirstTurn) private var isFirst
    @Environment(\.explainsTurn) private var explains
    @Environment(\.hasTurnKeys) private var hasKeys
    @Environment(\.phoneHand) private var hand
    /// 이 기기에서 할 수 없는 단추를 눌렀을 때 까닭 한 줄.
    @State private var cannot: String?
    /// 소식을 다 펼쳤나.
    @State private var whole = false

    private var need: Need { turn.need }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            TurnHead(turn: turn, look: look)
            words
            facts
            answers
            feet
        }
        .turnPlate()
        .transition(.opacity)
        // 같은 이름의 단추가 카드마다 있다. 화면 읽기가 어느 카드인지 말할 수 있게 묶는다
        .accessibilityElement(children: .contain)
        .accessibilityLabel(need.text)
    }

    // MARK: 글

    @ViewBuilder private var words: some View {
        let text = Text(need.text).type(.ask).foregroundStyle(Tone.strong).multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, 2)
        if let memo = need.memo, need.kind == .memo {
            Button { go(.memo(memo)) } label: { text.contentShape(.rect) }.buttonStyle(DimStyle())
        } else {
            text.textSelection(.enabled)
        }
        if let line = need.line {
            let about = Text(line).type(.plain).foregroundStyle(CardInk.soft).multilineTextAlignment(.leading)
                .lineLimit(need.card == nil || whole ? nil : 3)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.top, 5)
            if need.card != nil, !whole {
                Button { thud(); unfold() } label: { about.contentShape(.rect) }.buttonStyle(DimStyle()).accessibilityHint(say("다 펼쳐요"))
            } else {
                about.textSelection(.enabled)
            }
        }
        // 소식에 든 카드는 접어 두고, 누르면 그 자리에서 다 보인다
        if let card = need.card {
            if whole { NewsFace(card: card).padding(.top, 10) } else { Quiet(say("자세히"), .down, action: unfold) }
        }
    }

    private func unfold() { withAnimation(Move.small) { whole = true } }

    @ViewBuilder private var facts: some View {
        if let exact = need.exact { ExactFold(exact: exact) }
        if !need.shows.isEmpty { ShowStrip(shows: need.shows).padding(.top, 10) }
        if need.place != nil && need.place != need.line || need.web != nil { PlaceLine(need: need) }
        if let clash = need.clash { ClashLine(clash: clash).padding(.top, 10) }
    }

    // MARK: 답

    @ViewBuilder private var answers: some View {
        let shown = need.acts.filter { !$0.isTucked }
        let tucked = need.acts.filter(\.isTucked).map { act in ActRow.Item(id: act.id, label: act.label, role: .tuck) { press(act) } }
        // 시작 전 카드에서는 읽고 바로 고치도록 글 칸이 단추 위에 온다
        let writesFirst = need.write?.fixes == true && !need.isChoice
        if writesFirst { write.padding(.top, 12) }
        if need.isChoice { ChoiceRows(acts: shown, counts: isFirst && hasKeys, press: press) }
        if need.opensDrafts, let job = need.job {
            ActRow(items: [.init(id: "drafts", label: say("시안 보기"), role: .main) { go(.result(job)) }] + tucked).padding(.top, 14)
        } else if !need.isChoice, !shown.isEmpty {
            ActRow(items: rowItems(shown)).padding(.top, 14)
        } else if shown.isEmpty, need.write == nil, let thread = turn.thread, look != .head {
            // 물음 없이 내 차례인 스레드. 가서 보는 것이 답이다
            ActRow(items: [.init(id: "open", label: say("보기"), role: .main) { go(.thread(thread)) }]).padding(.top, 14)
        }
        if !writesFirst { write.padding(.top, need.isChoice ? 8 : 12) }
        if !tucked.isEmpty, !need.opensDrafts { ActRow(items: tucked) }
    }

    @ViewBuilder private var write: some View {
        if let write = need.write, look != .small || need.acts.allSatisfy(\.isTucked) {
            WriteRow(hint: write.hint) { if Press.take() { plop.write($0, to: turn) } }
        }
    }

    @ViewBuilder private var feet: some View {
        if need.hasThree, explains || look == .head { foot(say("허용은 기억하고, 이번만은 다음에 또 물어요")) }
        // 무엇이 달라지는지는 다른 일과 겹칠 때만 단추 아래에 한 줄로 알린다
        if need.clash != nil, let effect = need.effect { foot(effect) }
        if let cannot { foot(cannot) }
    }

    private func foot(_ words: String) -> some View {
        Text(words).type(.sub).foregroundStyle(CardInk.mute).fixedSize(horizontal: false, vertical: true).padding(.top, 10)
    }

    private func rowItems(_ acts: [Need.Act]) -> [ActRow.Item] {
        let keys = isMac && isFirst && hasKeys ? need.keyed : []
        return acts.map { act in
            ActRow.Item(
                id: act.id, label: act.label, role: act == need.main ? .main : act.isOnce ? .near : .side,
                key: keys.firstIndex(of: act).map { "\($0 + 1)" }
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
        HStack(spacing: 7) {
            if look == .head {
                PlopDesign.Mark.turn.frame(width: 10).accessibilityHidden(true)
                Text(say("내 차례")).type(.sub, .medium).foregroundStyle(CardInk.mute)
            } else {
                name
            }
            Spacer(minLength: Space.small)
            if let until = turn.need.until {
                TimelineView(.everyMinute) { now in
                    if let left = Moment.left(until: until, now: now.date) { Text(left).type(.sub).monospacedDigit().foregroundStyle(CardInk.mute) }
                }
                .fixedSize()
            }
            if turn.need.close != nil { close }
        }
        .frame(minHeight: 30)
    }

    private var ai: AI? { turn.ai ?? turn.thread.flatMap { plop.threads.board.known[$0]?.worker?.ai } }

    @ViewBuilder private var name: some View {
        let face = HStack(spacing: 7) {
            // 누가 맡았는지 모르는 스레드도 점은 있다
            if ai != nil || turn.thread != nil { EngineDot(ai?.dot ?? .local, side: 7).accessibilityHidden(ai == nil) }
            Text(turn.title).type(.sub, .medium).foregroundStyle(CardInk.mute).lineLimit(1)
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
        CloseButton(say("내 차례 카드 닫기")) { if Press.take() { plop.close(turn) } }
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
        HStack(spacing: 10) {
            Glyph(.check, 12, .semibold).foregroundStyle(CardInk.mute)
            TimelineView(.periodic(from: hold.ends.addingTimeInterval(-60), by: 1)) { now in
                let left = Int(hold.ends.timeIntervalSince(now.date).rounded(.up))
                Text(hold.line(left: left)).type(.plain, .medium).foregroundStyle(Tone.strong).monospacedDigit()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if hold.undo != nil { GlassButton(say("취소")) { plop.takeBack(turn) } }
        }
        .frame(minHeight: 34)
        .turnPlate()
        .transition(.opacity)
    }
}

private extension View {
    /// 내 차례 카드의 안쪽 여백과 판.
    func turnPlate() -> some View {
        padding(pick(EdgeInsets(top: 9, leading: 14, bottom: 14, trailing: 14), EdgeInsets(top: 12, leading: 18, bottom: 16, trailing: 18)))
            .frame(maxWidth: .infinity, alignment: .leading)
            .askPlate(round: pick(14, 22))
    }
}
