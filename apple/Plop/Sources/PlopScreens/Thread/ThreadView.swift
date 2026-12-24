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
    @State private var page: ThreadPage?
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart
    @Environment(\.leave) private var leave

    init(_ id: Int, at: String?, plop: Plop) {
        self.plop = plop
        self.at = at
        _chat = State(initialValue: plop.threads.open(id))
    }

    var body: some View {
        Leaf(chat.chat?.title ?? "", .side, kicker: chat.chat?.project) {
            if chat.isGone {
                Blank(say("없는 스레드예요. 지웠을 수 있어요"), .talk) { GlassButton(say("작업실로"), .work) { go(.bench) } }
            } else {
                talk
                    .toBottom($place, last: chat.sending.last?.id ?? chat.items.last?.id)
                    .bottomBar { WriteBar(.thread(chat.id)) { _ in place.scrollTo(edge: .bottom) } }
                    .topBar { TurnHead(chat: chat, pen: pen) }
                    .takesDrops(pen, plop)
            }
        } tail: {
            if !chat.isGone {
                BarMenu(.dots, say("더 보기")) { ThreadTools(chat: chat, plop: plop, go: go, apart: apart, leave: leave) { page = $0 }.groups }
            }
        }
        .overlay(alignment: .topTrailing) { ThreadPages(page: $page, chat: chat, plop: plop) }
        .task { await chat.watch() }
        // 아직 못 가져왔을 때도 세면 한 번 열 때 두 번 알린다. 남겨 둔 옛 모습은 새 결과를 본 것이 아니다
        .onChange(of: chat.isRecalled ? nil : chat.items.last?.id, initial: true) { _, last in if last != nil { plop.seen(thread: chat.id) } }
        .onChange(of: chat.items.isEmpty, initial: true) { find() }
        .onChange(of: at) {
            isThere = false
            find()
        }
    }

    private var pen: Pen { plop.pens[.thread(chat.id)] }

    @ViewBuilder private var talk: some View {
        if chat.items.isEmpty, chat.sending.isEmpty {
            Group {
                if let fault = chat.fault {
                    Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { Task { await chat.watch() } } }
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
        LazyVStack(alignment: .leading, spacing: 0) {
            ForEach(chat.items) { item in
                TalkLine(item: item, chat: chat, plop: plop, reading: reading, isMarked: item.id == at)
            }
            ForEach(chat.sending) { line in SendingBubble(sending: line, plop: plop) }
        }
        .scrollTargetLayout()
        .padding(.vertical, Space.medium)
        .talkWidth()
    }

    /// 찾기나 알림에서 온 자리로 한 번만 내려간다. 그 뒤로는 읽는 사람이 굴린다.
    private func find() {
        guard let at, !isThere, chat.items.contains(where: { $0.id == at }) else { return }
        isThere = true
        // 줄이 놓인 다음에야 그 자리를 안다
        Task { place.scrollTo(id: at, anchor: .center) }
    }
}

/// 머리의 내 차례. 읽는 동안에도 위에 남고, 아이폰에서 쓰는 동안에는 물음 한 줄로 줄어 글자판에 자리를 내준다.
private struct TurnHead: View {
    let chat: OpenChat
    let pen: Pen

    var body: some View {
        ZStack {
            if let turn = chat.chat.flatMap(Turn.init) {
                Group {
                    if isShort { line(turn) } else { TurnCard(turn, .head) }
                }
                .padding(.vertical, Space.small)
                .talkWidth()
                .transition(.opacity)
                .id(turn.id)
            }
        }
        .animation(Move.small, value: chat.chat?.need?.ref)
        .animation(Move.small, value: isShort)
    }

    private var isShort: Bool {
        #if os(iOS)
        pen.isTyping
        #else
        false
        #endif
    }

    private func line(_ turn: Turn) -> some View {
        Button { pen.isTyping = false } label: {
            HStack(spacing: Space.small) {
                PlopDesign.Mark.turn
                Text(turn.need.text).type(.sub, .medium).foregroundStyle(Tone.strong).lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, Space.medium)
            .frame(minHeight: Extent.touch)
            .plate()
            .contentShape(.bubble)
        }
        .buttonStyle(.plain)
    }
}

/// 처음 여는 동안의 뼈대. 말풍선이 놓일 자리만 비춰 준다.
private struct TalkSkeleton: View {
    var body: some View {
        VStack(alignment: .leading, spacing: Space.large) {
            bone(180, .trailing)
            bone(300, .leading, tall: 96)
            bone(140, .trailing)
            bone(260, .leading, tall: 64)
        }
        .padding(.top, Space.wide)
        .accessibilityElement()
        .accessibilityLabel(say("불러오는 중"))
    }

    private func bone(_ width: CGFloat, _ side: Alignment, tall: CGFloat = 42) -> some View {
        Skeleton(width: width, height: tall, radius: Round.large).frame(maxWidth: .infinity, alignment: side)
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
