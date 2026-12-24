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
    let find: (_ talk: Int) -> Void

    var body: some View {
        switch line {
        case .turn(let turn, let gap):
            VStack(alignment: .leading, spacing: 0) {
                if let time = turn.time { RecordTime(words: time).padding(.top, gap == 0 ? 4 : 22).padding(.bottom, 14) }
                RecordTalk(talk: turn.talk, book: book, plop: plop).background { if isMarked { RecordGlow() } }
            }
            .padding(.top, gap)
        case .hit(let talk):
            Row(talk.text.flat, sub: talk.kind == .me ? say("내가 한 말") : talk.place?.title, note: talk.at.map { Moment.ago($0) }) { find(talk.id) }
        }
    }
}

/// 이야기 사이의 때. 가는 선 가운데에 적는다.
private struct RecordTime: View {
    let words: String

    var body: some View {
        HStack(spacing: 10) {
            line
            Text(words).type(.tag, .regular).foregroundStyle(Tone.trace).lineLimit(1).fixedSize()
            line
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }

    private var line: some View { Rectangle().fill(Tone.line).frame(height: 0.5) }
}

/// 말 하나. 내 말은 회색 판, 답은 물방울, 일로 간 말과 소식은 한 줄.
struct RecordTalk: View {
    let talk: Talk
    let book: RecordBook
    let plop: Plop

    var body: some View {
        switch talk.kind {
        case .me: mine
        case .news where talk.place != nil: RecordNews(talk: talk, chat: chat)
        case .join where talk.place != nil: RecordJoined(talk: talk)
        case _ where talk.isHanded: RecordHanded(talk: talk, plop: plop)
        case .route where talk.place != nil, .check where talk.place != nil: RecordCard(talk: talk, chat: chat)
        default: answer
        }
    }

    /// 도는 중이거나 내 차례면 지금 모습.
    private var chat: Chat? { talk.place.flatMap { plop.threads.chat($0.id) } }

    private var mine: some View {
        VStack(alignment: .trailing, spacing: 7) {
            if let quote = talk.quote { QuoteLine(words: quote).padding(.trailing, 6) }
            if !talk.media.isEmpty { Pictures(shows: talk.media, side: .trailing) }
            TalkHold(talk: talk, plop: plop, side: .trailing) { isPicking in
                BubbleWords(text: talk.text, isPicking: isPicking, isClose: true)
                    .padding(.horizontal, TalkSize.side)
                    .padding(.vertical, TalkSize.words)
                    .background(Tone.fill, in: .bubble)
            }
            if let topic = talk.topic {
                HStack(spacing: 5) {
                    ProjectMark(topic, 10.5, .medium)
                    Text(topic).type(.tag, .regular)
                }
                .foregroundStyle(Tone.faint)
                .padding(.trailing, 6)
            }
        }
        .padding(.leading, TalkSize.mine)
        .frame(maxWidth: .infinity, alignment: .trailing)
    }

    private var answer: some View {
        VStack(alignment: .leading, spacing: 7) {
            TalkHold(talk: talk, plop: plop, side: .leading) { isPicking in
                words(isPicking)
                    .textLook(.talk)
                    .frame(minWidth: 36, alignment: .leading)
                    .padding(.horizontal, TalkSize.side)
                    .padding(.vertical, TalkSize.answer)
                    .waterPlate()
            }
            // 물의 테두리는 글 상자보다 조금 넓고, 그림자는 다음 줄 앞에서 끝난다
            .padding(.leading, pick(0, -4))
            .padding(.bottom, pick(0, 8))
            if !talk.media.isEmpty { Pictures(shows: talk.media, side: .leading) }
            RecordTail(talk: talk, isLast: talk.id == book.last)
        }
        .frame(maxWidth: Extent.reading, alignment: .leading)
        .padding(.trailing, pick(56, 28))
    }

    @ViewBuilder private func words(_ isPicking: Bool) -> some View {
        if talk.isThinking {
            ThinkingDots().frame(minHeight: 20)
        } else if isPicking {
            BubbleWords(text: talk.text, isPicking: true, isClose: true)
        } else if let live = book.live(talk) {
            GrowingWords(live: live, text: talk.text, isDone: talk.isDone)
        } else {
            Snippet(book.writing(talk), lines: 40)
        }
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
