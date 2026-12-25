#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 왼쪽 목록 칸에 놓이는 내 차례: 답할 것, 새 결과, 그 아래에 접어 둔 소식과 나중에.
public struct TurnsDesk: View {
    @Environment(Plop.self) private var plop
    @Environment(\.here) private var here
    @AppStorage("turns.news") private var hasNews = false
    @AppStorage("turns.later") private var hasLater = false

    public init() {}

    public var body: some View {
        let turns = plop.work.turns, inbox = plop.work.inbox.value
        let results = inbox?.results ?? [], news = inbox?.news ?? [], later = inbox?.later ?? []
        VStack(spacing: 0) {
            DeskListHead(turns.isEmpty ? say("내 차례") : say("내 차례 \(plop.work.count)")) { DeskAllOnce(turns: turns) }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if turns.isEmpty, results.isEmpty {
                        Text(plop.isOut ? say("연결되면 보여 드려요") : say("다 확인했어요")).type(14).foregroundStyle(Tone.muted).padding(.horizontal, 12).padding(.top, 14)
                    }
                    DeskTurns(turns: turns, chosen: here?.thread).padding(.trailing, 4)
                    if !results.isEmpty {
                        DeskCap(say("새 결과 \(results.count)"))
                        ForEach(results) { DeskFresh(result: $0, isTight: true) }
                    }
                    if !news.isEmpty {
                        DeskCap(say("소식 \(news.count)"), isOpen: $hasNews)
                        if hasNews { ForEach(news) { NewsRow(news: $0) } }
                    }
                    if !later.isEmpty {
                        DeskCap(say("나중에 \(later.count)"), isOpen: $hasLater)
                        if hasLater { ForEach(later) { LaterRow(chat: $0) } }
                    }
                }
                .padding(.bottom, 20)
            }
            .scrollIndicators(.never)
        }
        .padding(.leading, 4)
        .task { await plop.work.inbox.watch() }
    }
}

/// 내 차례 카드들. 첫 화면의 오른쪽과 내 차례 목록이 함께 쓴다. 맨 앞 카드는 숫자와 Enter 로도 답한다.
struct DeskTurns: View {
    let turns: [Turn]
    /// 보고 있는 스레드. 그 카드에 테두리를 두른다.
    var chosen: Int?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    /// 맨 앞 카드가 뜬 때. 막 올라온 것은 읽을 틈을 둔다.
    @State private var since = ContinuousClock.now

    var body: some View {
        // 몇 초를 기다리는 카드는 이미 답한 것이라 건너뛴다
        let front = turns.first { $0.need.hold == nil && !$0.need.keyed.isEmpty }
        LazyVStack(spacing: 8) {
            ForEach(turns) { turn in
                TurnCard(turn)
                    .environment(\.isFirstTurn, turn.id == front?.id)
                    .environment(\.explainsTurn, turn.id == turns.first(where: \.need.hasThree)?.id)
                    .overlay {
                        if turn.thread != nil, turn.thread == chosen {
                            RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Tone.faint).allowsHitTesting(false)
                        }
                    }
                    .transition(.opacity)
            }
        }
        .turnKeys { press($0, front) }
        .onChange(of: front?.id) { since = .now }
        .animation(Move.small, value: turns.map(\.id))
    }

    private func press(_ key: TurnKey, _ turn: Turn?) -> Bool {
        guard let turn else { return false }
        let act: Need.Act? =
            switch key {
            case .enter: turn.need.isChoice ? turn.need.acts.first(where: \.isBest) : turn.need.main
            case .number(let number): turn.need.keyed.indices.contains(number - 1) ? turn.need.keyed[number - 1] : nil
            case .up, .down: nil
            }
        guard let act else { return false }
        guard ContinuousClock.now - since > .milliseconds(800), Press.take() else { return true }
        if case .write = plop.press(act, on: turn), let thread = turn.thread {
            plop.pens[.thread(thread)].isTyping = true
            go(.thread(thread))
        }
        return true
    }
}

/// "모두 이번만". 기억하지 않는 허용이라 둘 이상일 때만 권한다.
struct DeskAllOnce: View {
    let turns: [Turn]
    @Environment(Plop.self) private var plop

    var body: some View {
        let batch = turns.filter { $0.need.isBatch && $0.need.ask != nil && $0.need.hold == nil }
        if batch.count > 1 {
            Button { if Press.take() { plop.onceAll(batch) } } label: {
                Text(say("모두 이번만")).type(12.5, .medium).padding(.horizontal, 9).frame(height: 28)
            }
            .buttonStyle(DeskStyle(radius: 9))
        }
    }
}

/// 새 결과 한 줄.
struct DeskFresh: View {
    let result: Inbox.Result
    /// 목록 칸. 시각을 짧게 적고 표시를 단다.
    let isTight: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @State private var isPicking = false

    var body: some View {
        DeskThreadRow(
            title: result.title, sub: result.chat?.end?.head ?? result.chat?.line, ai: result.chat?.worker ?? result.chat?.ais.last,
            time: result.at.map { isTight ? Moment.brief($0) : Moment.ago($0) }, mark: isTight ? .fresh : nil,
            chosen: isTight && result.chat != nil && here?.thread == result.chat?.id, press: show
        )
        .heldMenu { menu }
        .modifier(DayWindow(isOpen: $isPicking, choose: later))
        .accessibilityHint(say("새 결과"))
    }

    private var menu: [[MenuItem]] {
        var items = [MenuItem(say("본 것으로"), .check) { plop.seen(result) }]
        if let job = result.job { items.append(MenuItem(say("결과 크게 보기"), .widen) { go(.result(job)) }) }
        if result.chat != nil { items.append(MenuItem(say("나중에 보기"), .history, under: ThreadLines.times(later) { isPicking = true })) }
        let older = result.older.map { old in MenuItem(old.title, .file, sub: old.at.map { Moment.ago($0) }) { go(.result(old.id)) } }
        let all = MenuItem(say("모두 읽음"), .check) { plop.work.inbox.value?.results.forEach(plop.seen) }
        return older.isEmpty ? [items, [all]] : [items, older, [all]]
    }

    private func later(_ date: Date) { if let id = result.chat?.id { plop.later(thread: id, until: date) } }

    private func show() {
        if let thread = result.chat?.id { go(.thread(thread)) } else if let job = result.job { go(.result(job)) }
        plop.seen(result)
    }
}

/// 나중에 보기로 내려 둔 스레드.
private struct LaterRow: View {
    let chat: Chat
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        DeskThreadRow(
            title: chat.title, sub: chat.later.map { Moment.next($0) }, ai: chat.worker ?? chat.ais.last, time: nil, mark: .waiting,
            chosen: here?.thread == chat.id
        ) { go(.thread(chat.id)) }
        .heldMenu { [[MenuItem(say("지금"), .undo) { plop.later(thread: chat.id, until: nil) }]] }
    }
}
#endif
