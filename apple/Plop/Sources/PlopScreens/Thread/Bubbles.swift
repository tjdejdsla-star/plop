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
    @Environment(\.launch) private var launch

    var body: some View {
        VStack(alignment: .trailing, spacing: 7) {
            if !said.media.isEmpty { Pictures(shows: said.media, side: .trailing) }
            if said.media.isEmpty || !said.text.isEmpty {
                BubbleHold(said: said, id: id, chat: chat, plop: plop, side: .leading) { MyWords(quote: said.quote, text: said.text).minePlate() }
            }
            if let memo = said.memo {
                Button { go(.memo(memo)) } label: { TailNote(say("메모에서 시작했어요"), .memo) }.buttonStyle(.plain)
            }
        }
        .padding(.leading, TalkSize.mine)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.trailing, -TalkSize.out)
        .modifier(Rising(since: launch?.since(said.text)))
    }
}

/// 내 말풍선의 속: 답하려고 가리킨 말과 내가 쓴 글.
struct MyWords: View {
    let quote: String?
    let text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let quote { QuoteLine(words: quote) }
            BubbleWords(text: text.isEmpty ? say("첨부 전송됨") : text)
        }
    }
}

extension EnvironmentValues {
    /// 답 끝의 기억 줄을 글에서 떼어 단추와 함께 보이는 자리인가.
    @Entry var tellsMemory = false
}

/// plop 의 말. 물방울 하나에 담긴 글.
struct PlopBubble: View {
    let said: Item.Said
    let id: String
    let chat: OpenChat
    let plop: Plop
    let reading: Reading

    var body: some View {
        if said.isThinking { Waits().padding(.top, 4).frame(maxWidth: Extent.reading, alignment: .leading) } else { bubble }
    }

    private var bubble: some View {
        VStack(alignment: .leading, spacing: 7) {
            if !said.text.isEmpty || said.media.isEmpty {
                BubbleHold(said: said, id: id, chat: chat, plop: plop, side: .trailing) {
                    WithMemory(said: said, plop: plop) { words($0) }
                        .textLook(.talk)
                        .frame(minWidth: 36, alignment: .leading)
                        .padding(.horizontal, TalkSize.side)
                        .padding(.vertical, TalkSize.answer)
                        .padding(.bottom, pick(0, 1))
                        .waterPlate()
                }
                .padding(.top, pick(0, -4))
                .padding(.leading, -TalkSize.out)
                .padding(.trailing, TalkSize.plop - TalkSize.out)
                // 물의 그림자가 다음 줄에 닿지 않게
                .padding(.bottom, pick(0, 8))
            }
            if !said.media.isEmpty { ShowStrip(shows: said.media).padding(.top, 5) }
            ReplyTail(said: said, isLast: chat.items.last?.id == id && chat.sending.isEmpty, again: again)
        }
        .frame(maxWidth: Extent.reading, alignment: .leading)
    }

    @Environment(\.go) private var go

    private var again: (() -> Void)? {
        guard said.hasFailed, let before = chat.asked(before: id) else { return nil }
        return { BubbleHand(plop: plop, chat: chat, go: go).again(before) }
    }

    @ViewBuilder private func words(_ said: Item.Said) -> some View {
        if let live = reading.live(said, id: id) {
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
                if let again, Novel.again.isIn {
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

// MARK: 말풍선에 딸린 것

/// 답하려고 가리킨 말 한 줄.
struct QuoteLine: View {
    let words: String

    var body: some View {
        HStack(spacing: 7) {
            Rectangle().fill(Tone.line).frame(width: 1.5, height: 14)
            Text(words).type(.sub).foregroundStyle(Tone.muted).lineLimit(1)
        }
        .accessibilityElement()
        .accessibilityLabel(say("답장한 말, \(words)"))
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
