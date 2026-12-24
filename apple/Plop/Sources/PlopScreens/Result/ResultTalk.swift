import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 결과 화면에서 답장한 뒤로 그 일의 스레드에 이어진 말. 화면을 옮기지 않고 여기서 답까지 읽는다.
struct ResultTalk: View {
    let target: Target
    /// 이 화면에서 답장한 수. 처음 하나를 보내면 나타난다.
    let said: Int
    let plop: Plop
    /// 맨 아래로 내려가는 손.
    let follow: () -> Void
    @State private var chat: OpenChat
    @State private var reading = Reading()
    /// 답장하기 전부터 있던 것들.
    @State private var old: Set<String>?

    static let end = "talk.end"

    init(thread: Int, target: Target, said: Int, plop: Plop, follow: @escaping () -> Void) {
        (self.target, self.said, self.plop, self.follow) = (target, said, plop, follow)
        _chat = State(initialValue: plop.threads.open(thread))
    }

    var body: some View {
        let items = said == 0 ? [] : fresh
        let sending = said == 0 ? [] : chat.sending
        VStack(alignment: .leading, spacing: 14) {
            if !items.isEmpty || !sending.isEmpty {
                head
                ForEach(items) { TalkLine(item: $0, chat: chat, plop: plop, reading: reading, isMarked: false) }
                ForEach(sending) { SendingBubble(sending: $0, plop: plop, target: target) }
            }
            Color.clear.frame(height: 1).id(Self.end)
        }
        .environment(\.tellsMemory, true)
        .task { await chat.watch() }
        .onChange(of: chat.items, initial: true) { learn() }
        .onChange(of: [items.map(\.id), sending.map(\.id)]) { withAnimation(Move.small) { follow() } }
        .onChange(of: items.last) { if items.last?.isGrowing == true { follow() } }
    }

    private var head: some View {
        HStack(spacing: 8) {
            Rectangle().fill(Tone.line).frame(height: 1)
            Text(say("여기서 나눈 대화")).type(.tag, .medium).foregroundStyle(Tone.faint).fixedSize()
            Rectangle().fill(Tone.line).frame(height: 1)
        }
        .padding(.bottom, 2)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }

    private var fresh: [Item] {
        guard let old else { return [] }
        return chat.items.filter { item in if case .day = item { false } else { !old.contains(item.id) } }
    }

    /// 보내기 전까지는 있는 것을 모두 옛것으로 안다. 스레드가 오기도 전에 보냈으면 마지막 내 말부터가 새것이다.
    private func learn() {
        guard !chat.items.isEmpty, said == 0 || old == nil else { return }
        let past = said == 0 ? chat.items[...] : chat.items.prefix(chat.items.lastIndex(where: \.isMyWords) ?? chat.items.count)
        old = Set(past.map(\.id))
    }
}

private extension Item {
    var isMyWords: Bool { if case .said(let said) = self { said.isMine } else { false } }
    /// 쓰는 중인 답. 자라는 동안 끝을 따라간다.
    var isGrowing: Bool { if case .said(let said) = self { !said.isMine && !said.isDone } else { false } }
}

/// 쓰는 칸 위의 한 줄: 무엇에 답하고 있는지.
struct ReplyStrip: View {
    let title: String
    let close: () -> Void
    private var canClose = true
    @Environment(\.thud) private var thud

    init(title: String, close: @escaping () -> Void) { (self.title, self.close) = (title, close) }

    /// 이미 주고받은 말이 있으면 닫을 것이 없다. 줄의 높이는 그대로 둔다.
    func closable(_ on: Bool) -> ReplyStrip {
        var strip = self
        strip.canClose = on
        return strip
    }

    var body: some View {
        HStack(spacing: 8) {
            Rectangle().fill(Tone.strong).frame(width: 2, height: 16)
            Text(say("결과에 답장")).type(.tag, .semibold).foregroundStyle(Tone.faint)
            Text(title).type(.sub).foregroundStyle(Tone.faint).lineLimit(1)
            Spacer(minLength: 4)
            if canClose {
                Button { thud(); close() } label: { Glyph(.close, 11, .bold).foregroundStyle(Tone.faint).frame(width: 32, height: 32).contentShape(Rectangle()) }
                    .buttonStyle(.plain)
                    .accessibilityLabel(say("입력칸 닫기"))
            }
        }
        .frame(minHeight: 32)
        .padding(.top, 12)
        .talkWidth()
    }
}
