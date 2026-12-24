#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 대화 칸이 쓰는 크기. 칸의 너비를 따라 옆이 좁아지고, 낮은 창에서는 사이가 촘촘해진다.
nonisolated struct DeskRoom: Equatable, Sendable {
    var width: CGFloat = 700
    var height: CGFloat = 700

    init() {}
    init(_ size: CGSize) { (width, height) = (size.width, size.height) }

    static let most: CGFloat = 850
    var pad: CGFloat { min(37, max(18, width * 0.05)) }
    var isLow: Bool { tall < 940 }
    /// 위 막대와 탭, 아래 상태 줄까지 더한 창의 높이.
    var tall: CGFloat { height + 120 }
    var gap: CGFloat { isLow ? 16 : 23 }
    var foot: CGFloat { isLow ? 15 : 19 }
}

extension EnvironmentValues {
    @Entry var deskRoom = DeskRoom()
    /// 내 차례의 목록이 곁에 있나. 그러면 대화 아래에 같은 카드를 또 두지 않는다.
    @Entry public var hasTurnsBeside = false
    /// 방에서 오른쪽 칸에 펴 둔 스레드. 내 차례가 여럿이면 그 스레드의 것부터 보인다.
    @Entry public var beside: Int?
}

/// Mac 의 대화 한 칸: 굴러가는 말, 그 아래에 내 차례 카드와 쓰는 칸. 스레드와 프로젝트의 방이 함께 쓴다.
struct DeskTalk<Content: View>: View {
    let target: Target
    /// 아래에 띄울 내 차례.
    let turn: Turn?
    /// 여기에 걸린 내 차례가 몇인지. 하나보다 많으면 모두 보러 갈 수 있다.
    let turns: Int
    let last: String?
    /// 보이는 만큼만 그린다. 방처럼 짧은 것까지 그러면 높이를 어림하다가 맨 아래가 빈 채로 열리는 때가 있다.
    let isLong: Bool
    @Binding var place: ScrollPosition
    let content: Content
    /// 찾아온 말이 따로 있으면 읽다 나간 자리로 가지 않는다.
    let isSought: Bool
    @State private var room = DeskRoom()
    @State private var spot = ReadingSpot()
    @State private var launch = Launch()
    @State private var isThere = false
    @Environment(Plop.self) private var plop
    @Environment(\.hasTurnsBeside) private var hasTurns
    @Environment(\.go) private var go

    init(_ target: Target, turn: Turn?, turns: Int, last: String?, isSought: Bool = false, isLong: Bool = true, place: Binding<ScrollPosition>, @ViewBuilder content: () -> Content) {
        self.isSought = isSought
        self.target = target
        self.turn = turn
        self.turns = turns
        self.last = last
        self.isLong = isLong
        _place = place
        self.content = content()
    }

    var body: some View {
        ScrollView {
            lines
                .scrollTargetLayout()
                .frame(maxWidth: DeskRoom.most, alignment: .leading)
                .padding(.horizontal, room.pad)
                .padding(.vertical, room.isLow ? 18 : 26)
                .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.never)
        .toBottom($place, away: 46)
        .safeAreaInset(edge: .bottom, spacing: 0) { foot }
        .onGeometryChange(for: DeskRoom.self) { DeskRoom($0.size) } action: { room = $0 }
        .environment(\.deskRoom, room)
        .environment(\.readingSpot, spot)
        .environment(\.launch, launch)
        .onChange(of: last == nil, initial: true) { returns() }
        .onDisappear { plop.spots[target] = spot.mark.map { ($0.id, $0.anchor.y) } }
    }

    /// 읽다 나간 자리로 한 번만 간다.
    private func returns() {
        guard !isThere, last != nil else { return }
        isThere = true
        guard !isSought, let left = plop.spots[target] else { return }
        // 줄이 놓인 다음에야 그 자리를 안다
        Task { place.scrollTo(id: left.id, anchor: UnitPoint(x: 0.5, y: left.depth)) }
    }

    @ViewBuilder private var lines: some View {
        if isLong { LazyVStack(alignment: .leading, spacing: room.gap) { content } } else { VStack(alignment: .leading, spacing: room.gap) { content } }
    }

    private var pen: Pen { plop.pens[target] }

    /// 스레드에 쓰던 말을 프로젝트의 방으로 보냈으면 그 방으로 따라간다.
    private func sent(_ line: PlopData.Line) {
        place.scrollTo(edge: .bottom)
        if case .thread = target, let project = line.project { go(.room(project)) }
    }

    private var foot: some View {
        VStack(spacing: room.isLow ? 12 : 16) {
            if let turn, !hasTurns { DeskTurn(turn: turn, count: turns, limit: room.tall * 0.42, isHere: target == turn.thread.map(Target.thread)).id(turn.id) }
            // 붙인 것이 놓이는 줄이 비어 있어도 쓰는 칸 위에 그 사이가 남는다
            WriteBar(target) { sent($0) }.padding(.horizontal, -Extent.barSide).padding(.top, -Space.small).environment(\.barMost, DeskRoom.most)
        }
        .frame(maxWidth: DeskRoom.most)
        .padding(.horizontal, room.pad)
        .frame(maxWidth: .infinity)
        .background(Tone.page)
    }
}

/// 쓰는 칸 바로 위의 내 차례 카드. 길면 이 자리 안에서 굴려 본다.
private struct DeskTurn: View {
    let turn: Turn
    let count: Int
    let limit: CGFloat
    /// 그 스레드를 보고 있나. 그러면 카드에 이름을 또 적지 않는다.
    let isHere: Bool
    @State private var tall: CGFloat = 0
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .trailing, spacing: 4) {
            ScrollView {
                TurnCard(turn, isHere ? .head : .whole).onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }
            }
            .frame(height: min(limit, max(tall, 60)))
            .scrollIndicators(.never)
            .scrollBounceBehavior(.basedOnSize)
            if count > 1 {
                Button(say("모두 \(count)")) { go(.turns) }.buttonStyle(DimStyle()).type(12).foregroundStyle(Tone.muted)
            }
        }
        .environment(\.isFirstTurn, true)
        .environment(\.hasTurnKeys, false)
    }
}

/// 대화 맨 위의 이름 줄.
struct DeskName<Under: View, Tail: View>: View {
    private let title: String
    private let ai: AI?
    private let hasDot: Bool
    private let under: Under
    private let tail: Tail
    @Environment(\.deskRoom) private var room

    init(_ title: String, ai: AI? = nil, hasDot: Bool = false, @ViewBuilder under: () -> Under = { EmptyView() }, @ViewBuilder tail: () -> Tail) {
        self.title = title
        self.ai = ai
        self.hasDot = hasDot
        self.under = under()
        self.tail = tail()
    }

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            VStack(alignment: .leading, spacing: room.isLow ? 6 : 9) {
                HStack(spacing: 9) {
                    if hasDot { ThreadDot(ai: ai) }
                    Text(title).type(room.isLow ? 20 : 22, .bold).foregroundStyle(Tone.strong).lineLimit(2).textSelection(.enabled).accessibilityAddTraits(.isHeader)
                }
                under
            }
            Spacer(minLength: 0)
            tail
        }
    }
}

/// 이름 줄 오른쪽의 작은 단추. 좁으면 그림만 남는다.
struct DeskWord: View {
    let icon: Icon
    let words: String
    let action: () -> Void
    @Environment(\.deskRoom) private var room

    init(_ icon: Icon, _ words: String, action: @escaping () -> Void) {
        self.icon = icon
        self.words = words
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Glyph(icon, 12)
                if room.width > 515 { Text(words) }
            }
            .type(12)
            .padding(.horizontal, 6)
            .frame(height: 27)
        }
        .buttonStyle(DeskStyle())
        .accessibilityLabel(words)
        .help(words)
    }
}

/// 스레드 하나.
struct ThreadDesk: View {
    private let plop: Plop
    private let at: String?
    @State private var chat: OpenChat
    @State private var reading = Reading()
    @State private var place = ScrollPosition(idType: String.self)
    /// 찾아온 말까지 한 번 내려갔다.
    @State private var isThere = false
    @Environment(\.go) private var go

    init(_ id: Int, at: String?, plop: Plop) {
        self.plop = plop
        self.at = at
        _chat = State(initialValue: plop.threads.open(id))
    }

    var body: some View {
        Group {
            if chat.isGone {
                Blank(say("없는 스레드예요. 지웠을 수 있어요"), .talk) { GlassButton(say("작업실로"), .work) { go(.bench) } }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                talk.takesDrops(plop.pens[.thread(chat.id)], plop)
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

    /// 나중에 하기로 미룬 동안에는 카드를 꺼내지 않는다.
    private var turn: Turn? { chat.chat.flatMap { $0.later.map { $0 > .now } == true ? nil : Turn($0) } }

    private var talk: some View {
        DeskTalk(.thread(chat.id), turn: turn, turns: 1, last: chat.sending.last?.id ?? chat.items.last?.id, isSought: at != nil, place: $place) {
            name
            if chat.items.isEmpty, chat.sending.isEmpty { empty }
            // 날짜 줄은 그리지 않는데 두면 사이가 한 번 더 벌어진다
            ForEach(chat.items.filter { if case .day = $0 { false } else { true } }) { item in
                DeskLine(item: item, chat: chat, plop: plop, reading: reading, isMarked: item.id == at).marksSpot(item.id)
            }
            ForEach(chat.sending) { line in SendingBubble(sending: line, plop: plop) }
        }
    }

    private var name: some View {
        let project = chat.chat?.project
        let ai = chat.chat?.worker ?? plop.threads.bench.value?.first { $0.id == chat.id }?.worker?.ai
        return DeskName(chat.chat?.title ?? "", ai: ai, hasDot: true) {
            // 결과는 옆 칸에 이미 보인다. 단계와 기록까지 있는 일의 화면을 연다
            DeskWord(.detail, say("자세히 보기")) { go((chat.going ?? chat.lastJob).map(Place.job) ?? .folder("", in: "thread:\(chat.id)")) }
            if let project {
                DeskWord(.memo, say("프로젝트 메모")) { go(.room(project, .note)) }
            }
        }
    }

    @ViewBuilder private var empty: some View {
        if chat.fault != nil {
            MissedLine { await chat.know() }
        } else if chat.isLoading {
            PlopDesign.Mark.running
        } else {
            Text(say("아직 나눈 말이 없어요")).type(.sub).foregroundStyle(Tone.faint)
        }
    }

    /// 찾기나 알림에서 온 자리로 한 번만 내려간다. 그 뒤로는 읽는 사람이 굴린다.
    private func find() {
        guard let at, !isThere, chat.items.contains(where: { $0.id == at }) else { return }
        isThere = true
        // 줄이 놓인 다음에야 그 자리를 안다
        Task { place.scrollTo(id: at, anchor: .center) }
    }
}
#endif
