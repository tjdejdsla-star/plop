import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 지난 대화의 한 줄.
struct RecordLine: View {
    let line: RecordBook.Line
    let book: RecordBook
    let plop: Plop
    /// 찾아온 그 말. 잠깐 밝아졌다 돌아온다.
    let isMarked: Bool
    let find: (_ talk: Int, _ pile: Int) -> Void

    var body: some View {
        switch line {
        case .day(let name):
            Text(name).type(.sub).foregroundStyle(Tone.faint).frame(maxWidth: .infinity).padding(.vertical, Space.medium).accessibilityAddTraits(.isHeader)
        case .closed(let pile): RecordClosed(pile: pile) { withAnimation(Move.small) { book.toggle(pile.id) } }
        case .open(let pile, let isLast): head(pile, isLast)
        case .talk(let talk): RecordTalk(talk: talk, book: book, plop: plop).padding(.vertical, 5).background { if isMarked { RecordGlow() } }
        case .hit(let talk, let pile):
            Row(talk.text.flat, sub: talk.kind == .me ? say("내가 한 말") : talk.place?.title, note: talk.at.map(Moment.time)) { find(talk.id, pile) }
        }
    }

    @ViewBuilder private func head(_ pile: RecordPile, _ isLast: Bool) -> some View {
        if isLast {
            if let at = pile.at { Text(Moment.time(at)).type(.sub).foregroundStyle(Tone.faint).frame(maxWidth: .infinity).padding(.vertical, Space.small) }
        } else {
            Button { withAnimation(Move.small) { book.toggle(pile.id) } } label: {
                HStack(spacing: 5) {
                    if let at = pile.at { Text(Moment.time(at)).type(.sub) }
                    Glyph(.down, 10, .semibold).rotationEffect(.degrees(180))
                }
                .foregroundStyle(Tone.faint)
                .frame(maxWidth: .infinity, minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("이 대화 접기"))
        }
    }
}

/// 접어 둔 묶음: 내가 꺼낸 말과 마지막에 들은 말.
private struct RecordClosed: View {
    let pile: RecordPile
    let open: () -> Void

    var body: some View {
        Row(pile.title.flat, sub: pile.last?.flat, note: pile.at.map(Moment.time), action: open) { EmptyView() } tail: {
            Glyph(.down, 10, .semibold).foregroundStyle(Tone.trace)
        }
        .accessibilityHint(say("펼쳐서 읽어요"))
    }
}

/// 말 하나. 내 말은 회색 판, 답은 물방울, 일로 간 말과 소식은 한 줄.
struct RecordTalk: View {
    let talk: Talk
    let book: RecordBook
    let plop: Plop

    var body: some View {
        switch talk.kind {
        case .me: mine
        case .plop where talk.isAnswer: answer
        case .plop, .route, .join, .news, .check: RecordMove(talk: talk, chat: talk.place.flatMap { plop.threads.chat($0.id) })
        }
    }

    private var mine: some View {
        VStack(alignment: .trailing, spacing: 5) {
            if !talk.media.isEmpty { Pictures(shows: talk.media, side: .trailing) }
            RecordHold(talk: talk, plop: plop, side: .trailing) { isPicking in
                BubbleWords(text: talk.text, isPicking: isPicking)
                    .padding(.horizontal, TalkSize.side)
                    .padding(.vertical, TalkSize.words)
                    .background(Tone.fill, in: .bubble)
            }
            if talk.isHeld { TailNote(say("앞의 답이 끝나면 보내요"), .history) }
        }
        .padding(.leading, TalkSize.mine)
        .frame(maxWidth: .infinity, alignment: .trailing)
    }

    private var answer: some View {
        VStack(alignment: .leading, spacing: 6) {
            RecordHold(talk: talk, plop: plop, side: .leading) { isPicking in
                words(isPicking)
                    .textLook(.talk)
                    .padding(.horizontal, TalkSize.side)
                    .padding(.vertical, TalkSize.words)
                    .waterPlate()
            }
            if !talk.media.isEmpty { Pictures(shows: talk.media, side: .leading) }
            HomeTail(talk: talk)
        }
        .frame(maxWidth: Extent.reading, alignment: .leading)
        .padding(.trailing, TalkSize.plop)
    }

    @ViewBuilder private func words(_ isPicking: Bool) -> some View {
        if talk.isThinking {
            ThinkingDots().frame(minHeight: 20)
        } else if isPicking {
            BubbleWords(text: talk.text, isPicking: true)
        } else if let live = book.live(talk) {
            GrowingWords(live: live, text: talk.text, isDone: talk.isDone)
        } else {
            Snippet(book.writing(talk), lines: 40)
        }
    }
}

/// 말풍선을 길게 누르거나 오른쪽 단추를 누르면 나오는 것.
private struct RecordHold<Content: View>: View {
    let talk: Talk
    let plop: Plop
    let side: HorizontalAlignment
    @ViewBuilder let content: (Bool) -> Content
    @State private var isPicking = false

    var body: some View {
        if isPicking {
            VStack(alignment: side, spacing: 4) {
                content(true)
                Button { isPicking = false } label: { TailNote(say("고르기 끝내기"), .close) }.buttonStyle(.plain)
            }
        } else {
            content(false).heldShape().heldMenu(note: note) { groups }
        }
    }

    private var note: String? {
        let words = [talk.at.map { "\(Moment.day($0)) \(Moment.time($0))" }, talk.worker?.line].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    private var groups: [[MenuItem]] {
        let pen = plop.pens[.home]
        return [[
            MenuItem(say("복사"), .copy) { BubbleHand.copy(talk.text, plop) },
            MenuItem(say("골라서 복사"), .text) { isPicking = true },
            MenuItem(say("인용해 답하기"), .reply) {
                pen.cite(talk.text)
                pen.isTyping = true
            },
            MenuItem(say("메모로 담기"), .memo) {
                Task { if await plop.add(memo: talk.text) != nil { plop.remark(say("메모에 담았어요")) } }
            },
        ]]
    }
}

/// 말이 간 스레드와 그 스레드의 지금. 소식도 이 한 줄이다. 누르면 그리로 간다.
private struct RecordMove: View {
    let talk: Talk
    /// 도는 중이거나 내 차례면 지금 모습.
    let chat: Chat?
    @Environment(\.go) private var go

    var body: some View {
        if let place = talk.place {
            Button { go(.thread(place.id)) } label: {
                HStack(spacing: Space.small) {
                    (chat?.mark ?? place.mark).sign.frame(width: PlopDesign.Mark.slot)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(place.title).type(.sub, .medium).foregroundStyle(Tone.strong)
                        if let now { Text(now).type(.sub).foregroundStyle(Tone.faint) }
                    }
                    .lineLimit(1)
                    Glyph(.next, 10, .semibold).foregroundStyle(Tone.trace)
                }
                .padding(.vertical, 6)
                .padding(.trailing, Space.small)
                .frame(minHeight: Extent.touch)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .accessibilityElement(children: .combine)
            .accessibilityHint(say("스레드를 열어요"))
        } else {
            SideNote(talk.text)
        }
    }

    private var now: String? {
        chat.flatMap { $0.need?.text ?? $0.now } ?? talk.place.flatMap { $0.result ?? $0.now } ?? (talk.kind == .plop ? nil : talk.text)
    }
}

/// 찾아온 말의 뒤가 잠깐 밝아진다.
private struct RecordGlow: View {
    @State private var isOn = true

    var body: some View {
        RoundedRectangle(cornerRadius: Round.medium, style: .continuous)
            .fill(Tone.chosen)
            .padding(.horizontal, -Space.small)
            .opacity(isOn ? 1 : 0)
            .task {
                try? await Task.sleep(for: .seconds(1))
                withAnimation(.easeOut(duration: 0.6)) { isOn = false }
            }
    }
}

private extension String {
    /// 한 줄 목록에 놓을 모습. 굵게와 제목 표시는 글자로 보이지 않게 뺀다.
    var flat: String {
        String(prefix(300)).split(whereSeparator: \.isNewline).joined(separator: " ").replacing(/[*#`>]+ ?/, with: "")
    }
}
