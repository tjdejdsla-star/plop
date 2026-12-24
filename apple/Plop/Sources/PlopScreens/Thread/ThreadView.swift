import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 스레드 하나: 말, 과정, 결과가 차례대로. 어디서 열어도 이 화면 하나다.
public struct ThreadView: View {
    private let id: Int
    private let at: String?
    @Environment(Plop.self) private var plop

    public init(_ id: Int, at: String? = nil) {
        self.id = id
        self.at = at
    }

    public var body: some View {
        #if os(macOS)
        ThreadDesk(id, at: at, plop: plop).id(id)
        #else
        Talk(id, at: at, plop: plop).id(id)
        #endif
    }
}

private struct Talk: View {
    private let plop: Plop
    private let at: String?
    @State private var chat: OpenChat
    @State private var reading = Reading()
    @State private var place = ScrollPosition(idType: String.self)
    /// 찾아온 말까지 한 번 내려갔다.
    @State private var isThere = false
    @State private var spot = ReadingSpot()
    @State private var launch = Launch()
    @State private var asked: ThreadDeed.Kind?
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart
    @Environment(\.leave) private var leave

    init(_ id: Int, at: String?, plop: Plop) {
        self.plop = plop
        self.at = at
        _chat = State(initialValue: plop.threads.open(id))
    }

    var body: some View {
        Leaf(chat.chat?.title ?? "", .side, kicker: chat.chat.map { $0.project ?? say("그 밖의 일") }) {
            if chat.isGone {
                Blank(say("없는 스레드예요. 지웠을 수 있어요"), .talk) { GlassButton(say("작업실로"), .work) { go(.bench) } }
            } else {
                talk
                    .toBottom($place)
                    .bottomBar { WriteBar(.thread(chat.id)) { _ in place.scrollTo(edge: .bottom) } }
                    .takesDrops(pen, plop)
                    .environment(\.readingSpot, spot)
                    .environment(\.launch, launch)
                    .onDisappear { plop.spots[.thread(chat.id)] = spot.mark.map { ($0.id, $0.anchor.y) } }
            }
        } tail: {
            if !chat.isGone {
                if let mark = chat.chat?.mark, mark != .rest { mark.sign.padding(.leading, pick(4, 7)).padding(.trailing, pick(2, 5)) }
                BarMenu(.dots, say("더 보기")) { ThreadTools(chat: chat, plop: plop, go: go, apart: apart, leave: leave) { asked = $0 }.groups }.threadAsks($asked, chat, plop, leave: leave)
            }
        }
        .task { await chat.watch() }
        .onAppear { plop.presence.look(chat.id) }
        .onDisappear { plop.presence.leave(chat.id) }
        // 아직 못 가져왔을 때도 세면 한 번 열 때 두 번 알린다. 남겨 둔 옛 모습은 새 결과를 본 것이 아니다
        .onChange(of: chat.isRecalled ? nil : chat.items.last?.id, initial: true) { _, last in if last != nil { plop.seen(thread: chat.id) } }
        .onChange(of: chat.items.isEmpty, initial: true) { find() }
        .onChange(of: at) {
            isThere = false
            find()
        }
    }

    private var pen: Pen { plop.pens[.thread(chat.id)] }
    private var turn: Turn? { chat.chat.flatMap(Turn.init) }

    @ViewBuilder private var talk: some View {
        if chat.items.isEmpty, chat.sending.isEmpty {
            Group {
                if chat.fault != nil {
                    ScrollView {
                        MissedLine { await chat.know() }.frame(maxWidth: .infinity, alignment: .leading).padding(.top, 24).talkWidth()
                    }
                } else if chat.isLoading {
                    ScrollView { TalkSkeleton().talkWidth() }.scrollDisabled(true)
                } else {
                    Blank(say("아직 나눈 말이 없어요"), .talk)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            ScrollView { lines }
        }
    }

    private var lines: some View {
        LazyVStack(alignment: .leading, spacing: TalkSize.gap) {
            if let head = chat.chat, head.steps.isEmpty, let origin = head.origin { OriginMark(origin: origin) }
            ForEach(TimedItem.list(chat.items, isAwaiting: isAwaiting)) { row in
                VStack(alignment: .leading, spacing: TalkSize.gap) {
                    if let time = row.time { TimeLine(words: time) }
                    TalkLine(item: row.item, chat: chat, plop: plop, reading: reading, isMarked: row.id == at, isBent: row.isBent)
                }
                .marksSpot(row.id)
            }
            ForEach(chat.sending) { line in SendingBubble(sending: line, plop: plop) }
            if isAwaiting { WaitBubble() }
            if let turn { TurnCard(turn, .head).padding(.top, 6).transition(.opacity).id(turn.id) }
        }
        // scrollTargetLayout 을 붙이지 않는다. 붙이면 글자판이 내려갈 때 짧은 대화가 왼쪽 아래로 밀린 채 멎는다. 줄을 찾아가는 데는 없어도 된다
        .padding(.top, 6)
        .padding(.bottom, pick(20, 12))
        .talkWidth()
        .animation(Move.small, value: turn?.id)
        .animation(Move.small, value: isAwaiting)
    }

    /// 보낸 말에 답이 아직 시작되지 않았다. 본체에 적히고 답 칸이 생기기까지의 짧은 사이에도 물방울이 그대로 있어야 화면이 튀지 않는다.
    private var isAwaiting: Bool {
        if chat.sending.contains(where: { if case .failed = $0.state { false } else { true } }) { return plop.reach == .live }
        guard case .said(let last)? = chat.items.last, last.isMine, let at = last.at else { return false }
        return Date.now.timeIntervalSince(at) < 180
    }

    /// 찾기나 알림에서 온 자리, 아니면 읽다 나간 자리로 한 번만 간다. 그 뒤로는 읽는 사람이 굴린다.
    private func find() {
        guard !isThere, !chat.items.isEmpty else { return }
        let left = at == nil ? plop.spots[.thread(chat.id)] : nil
        guard let id = at ?? left?.id, chat.items.contains(where: { $0.id == id }) else { return }
        isThere = true
        // 줄이 놓인 다음에야 그 자리를 안다
        Task { place.scrollTo(id: id, anchor: left.map { UnitPoint(x: 0.5, y: $0.depth) } ?? .center) }
    }
}

/// 무엇으로 시작한 스레드인지. 단계가 있는 스레드에는 두지 않는다.
private struct OriginMark: View {
    let origin: Chat.Origin

    var body: some View {
        Text(origin == .job ? say("일로 시작") : say("일반 대화"))
            .type(.tag, .semibold)
            .foregroundStyle(Tone.strong)
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(Tone.fill, in: Capsule())
            .frame(minHeight: 36)
            .padding(.top, -4)
            .padding(.bottom, pick(8, 14) - TalkSize.gap)
    }
}

/// 처음 여는 동안의 뼈대: 내 말 하나와 답 하나가 두 번.
private struct TalkSkeleton: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            mine(150)
            reply([50, 100, 188])
            mine(110)
            reply([72, 160])
        }
        .padding(.top, 24)
        .accessibilityElement()
        .accessibilityLabel(say("불러오는 중"))
    }

    private func mine(_ width: CGFloat) -> some View {
        Skeleton(width: width, height: 40, radius: 18).frame(maxWidth: .infinity, alignment: .trailing)
    }

    /// 줄마다 오른쪽에 비워 둘 만큼.
    private func reply(_ rooms: [CGFloat]) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(rooms, id: \.self) { Skeleton(height: 13).padding(.trailing, $0) }
        }
    }
}

/// 말풍선의 글을 읽어 둔 것. 줄이 화면을 드나들 때마다 다시 읽지 않고, 쓰는 중인 답은 늘어난 만큼만 읽는다.
final class Reading {
    private var done: [String: (text: String, writing: Writing)] = [:]
    private var growing: [String: Live] = [:]

    func writing(_ said: Item.Said, id: String) -> Writing {
        if let kept = done[id], kept.text == said.text { return kept.writing }
        let new = Writing(said.text)
        done[id] = (said.text, new)
        return new
    }

    /// 여기서 쓰이는 것을 지켜본 답이면 그 글. 다 온 뒤에도 같은 것을 써서 눈앞에서 다시 그려지지 않는다.
    func live(_ said: Item.Said, id: String) -> Live? {
        if said.isDone { return growing[id] }
        if let live = growing[id] { return live }
        let new = Live(said.text)
        growing[id] = new
        return new
    }
}
