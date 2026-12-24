import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 내가 한 말. 회색 판에 담는다.
struct MyBubble: View {
    let said: Item.Said
    let id: String
    let chat: OpenChat
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .trailing, spacing: 7) {
            if !said.media.isEmpty { Pictures(shows: said.media, side: .trailing) }
            BubbleHold(said: said, id: id, chat: chat, plop: plop, side: .leading) { isPicking in
                VStack(alignment: .leading, spacing: 6) {
                    if let quote = said.quote { QuoteLine(words: quote) }
                    BubbleWords(text: said.text, isPicking: isPicking)
                }
                .minePlate()
            }
            if let memo = said.memo {
                Button { go(.memo(memo)) } label: { TailNote(say("메모에서 시작했어요"), .memo) }.buttonStyle(.plain)
            }
            MovedNote(said: said)
        }
        .padding(.leading, TalkSize.mine)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.trailing, -TalkSize.out)
    }
}

/// plop 의 말. 물방울 하나에 담긴 글.
struct PlopBubble: View {
    let said: Item.Said
    let id: String
    let chat: OpenChat
    let plop: Plop
    let reading: Reading

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            if !said.text.isEmpty || said.media.isEmpty {
                BubbleHold(said: said, id: id, chat: chat, plop: plop, side: .trailing) { isPicking in
                    words(isPicking)
                        .textLook(.talk)
                        .frame(minWidth: 36, alignment: .leading)
                        .padding(.horizontal, TalkSize.side)
                        // 답의 글은 줄마다 위아래로 줄 사이를 나눠 가진다
                        .padding(.vertical, TalkSize.words - pick(0, 2))
                        .waterPlate()
                }
                .padding(.top, pick(0, -4))
                .padding(.leading, -TalkSize.out)
                .padding(.trailing, TalkSize.plop - TalkSize.out)
                // 물의 그림자가 다음 줄에 닿지 않게
                .padding(.bottom, pick(0, 8))
            }
            if !said.media.isEmpty { Pictures(shows: said.media, side: .leading) }
            ReplyTail(said: said, isLast: chat.items.last?.id == id && chat.sending.isEmpty, again: again)
            MovedNote(said: said)
        }
        .frame(maxWidth: Extent.reading, alignment: .leading)
    }

    @Environment(\.go) private var go

    private var again: (() -> Void)? {
        guard said.hasFailed, let before = chat.asked(before: id) else { return nil }
        return { BubbleHand(plop: plop, chat: chat, go: go).again(before) }
    }

    @ViewBuilder private func words(_ isPicking: Bool) -> some View {
        if said.text.isEmpty, !said.isDone {
            ThinkingDots().frame(minHeight: 20)
        } else if isPicking {
            BubbleWords(text: said.text, isPicking: true)
        } else if let live = reading.live(said, id: id) {
            GrowingWords(live: live, text: said.text, isDone: said.isDone)
        } else {
            Snippet(reading.writing(said, id: id), lines: 40)
        }
    }
}

extension Look {
    /// 말풍선의 글. 내 말과 줄 사이가 같아 한 대화로 보인다.
    static let talk: Look = {
        var look = Look.plop
        look.text = Tone.strong
        #if os(iOS)
        look.leading = 1.5625
        #endif
        return look
    }()
}

/// 답 아래의 한 줄: 누가 답하는지는 색 점으로, 어디까지 왔는지는 한마디로.
private struct ReplyTail: View {
    let said: Item.Said
    let isLast: Bool
    let again: (() -> Void)?

    var body: some View {
        if said.worker != nil || word != nil {
            HStack(spacing: 5) {
                if let worker = said.worker {
                    EngineDot(worker.ai.dot, side: 6)
                } else if !said.isDone {
                    BreathDot()
                }
                if let word { Text(word).foregroundStyle(said.hasFailed ? Tone.muted : Tone.faint) }
                if let again {
                    Button(action: again) { Text(say("다시 답하기")).foregroundStyle(Tone.strong).padding(.horizontal, 6).padding(.vertical, 14).contentShape(Rectangle()).padding(.vertical, -14) }
                        .buttonStyle(DimStyle())
                }
            }
            .type(.tag, .regular)
            .padding(.leading, 6)
            .animation(Move.small, value: word)
        }
    }

    private var word: String? {
        if !said.isDone { return say("확인 중") }
        if said.hasFailed { return say("도중에 멈춤") }
        return isLast ? say("답변 끝") : nil
    }
}

/// 지금 쓰이는 글. 조각이 오면 늘어난 만큼만 읽는다.
struct GrowingWords: View {
    let live: Live
    let text: String
    let isDone: Bool

    var body: some View {
        Snippet(live.writing)
            .onChange(of: text, initial: true) { live.show(text) }
            .onChange(of: isDone, initial: true) { if isDone { live.finish() } }
    }
}

/// 보내는 중이거나 아직 못 보낸 내 말. 바로 보이고, 안 되면 그 아래에 까닭과 다시 하기.
struct SendingBubble: View {
    let sending: Sending
    let plop: Plop

    var body: some View {
        VStack(alignment: .trailing, spacing: 4) {
            Text(sending.line.text)
                #if os(macOS)
                .modifier(MinePlate())
                #else
                .type(.body)
                .foregroundStyle(Tone.strong)
                .minePlate()
                #endif
                .opacity(isSettled ? 1 : 0.6)
                .animation(Move.small, value: isSettled)
                .heldShape()
                .heldMenu { groups }
            if !sending.line.files.isEmpty { TailNote(say("붙인 것 \(sending.line.files.count)개"), .clip) }
            under
        }
        .padding(.leading, pick(0, TalkSize.mine))
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.trailing, -TalkSize.out)
    }

    /// 하던 일을 바꾸려던 말. 막 끝나는 참이면 본체가 받지 않는다.
    private var isChange: Bool { sending.line.change != nil }
    private var isSettled: Bool { if case .sent = sending.state { true } else { false } }

    @ViewBuilder private var under: some View {
        switch sending.state {
        case .failed(let why):
            Button { plop.resend(sending.id, later: isChange) } label: {
                VStack(alignment: .trailing, spacing: 2) {
                    TailNote(isChange ? say("지금은 못 바꿔요 · 끝나면 이어서") : say("보내지 못했어요 · 다시"), .retry, tone: Tone.strong)
                    Text(why).type(.sub).foregroundStyle(Tone.faint).multilineTextAlignment(.trailing)
                }
            }
            .buttonStyle(.plain)
        case .waiting where plop.reach != .live: TailNote(say("이어지면 보내요"), .history)
        default: EmptyView()
        }
    }

    private var groups: [[MenuItem]] {
        var first = [MenuItem(say("복사"), .copy) { BubbleHand.copy(sending.line.text, plop) }]
        guard case .failed = sending.state else { return [first] }
        first.insert(MenuItem(say("다시 보내기"), .retry) { plop.resend(sending.id) }, at: 0)
        let put = MenuItem(say("쓰는 칸으로 되돌리기"), .rename) {
            sending.line.thread.map { plop.pens[.thread($0)].put(sending.line.text) }
            plop.discard(sending.id)
        }
        return [first + [put], [MenuItem(say("지우기"), .trash) { plop.discard(sending.id) }]]
    }
}

// MARK: 말풍선에 딸린 것

/// 답하려고 가리킨 말 한두 줄.
struct QuoteLine: View {
    let words: String

    var body: some View {
        Text(words)
            .type(.sub)
            .foregroundStyle(Tone.muted)
            .lineLimit(2)
            .padding(.leading, 9)
            .overlay(alignment: .leading) { Capsule().fill(Tone.trace).frame(width: 2) }
    }
}

/// 말풍선 아래의 작은 한 줄.
struct TailNote: View {
    private let words: String
    private let icon: Icon
    private let tone: Color

    init(_ words: String, _ icon: Icon, tone: Color = Tone.faint) {
        self.words = words
        self.icon = icon
        self.tone = tone
    }

    var body: some View {
        HStack(spacing: 5) {
            Glyph(icon, 11, .medium)
            Text(words).type(.sub, .medium)
        }
        .foregroundStyle(tone)
        .frame(minHeight: Extent.touch * 0.7)
        .contentShape(Rectangle())
    }
}

struct MovedNote: View {
    let said: Item.Said

    var body: some View { if let to = said.movedTo { MovedLine(to: to, title: said.movedTitle).fixedSize(horizontal: false, vertical: true) } }
}

/// 말에 붙은 그림과 파일. 누르면 크게 본다.
struct Pictures: View {
    let shows: [Show]
    let side: HorizontalAlignment
    @Environment(\.go) private var go

    var body: some View {
        HStack(spacing: 6) {
            ForEach(shows.prefix(4)) { show in
                Button { go(.show(show)) } label: { face(show) }.buttonStyle(.plain)
            }
            if shows.count > 4 { Text("+\(shows.count - 4)").type(.sub, .semibold).foregroundStyle(Tone.muted) }
        }
        .frame(maxWidth: .infinity, alignment: Alignment(horizontal: side, vertical: .center))
    }

    @ViewBuilder private func face(_ show: Show) -> some View {
        if let picture = show.thumb ?? (show.kind == .image ? show.media : show.after) {
            Photo(picture.path, width: shows.count == 1 ? 200 : 104, height: shows.count == 1 ? 150 : 104, words: show.caption ?? show.name ?? "")
        } else {
            HStack(spacing: 7) {
                Glyph(.file, 14).foregroundStyle(Tone.muted)
                Text(show.name ?? say("파일")).type(.sub, .medium).foregroundStyle(Tone.strong).lineLimit(1)
            }
            .padding(.horizontal, 12)
            .frame(minHeight: Extent.touch)
            .plate()
        }
    }
}
