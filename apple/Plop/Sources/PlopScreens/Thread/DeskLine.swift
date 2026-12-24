#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// Mac 대화의 한 줄. 내 말만 판에 담기고 답은 바닥에 바로 놓인다.
struct DeskLine: View {
    let item: Item
    let chat: OpenChat
    let plop: Plop
    let reading: Reading
    /// 찾아온 그 줄. 잠깐 밝아졌다 돌아온다.
    let isMarked: Bool

    var body: some View {
        content
            .background { if isMarked { Glow() } }
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var content: some View {
        switch item {
        // 언제 한 말인지는 말의 메뉴에 적혀 있다
        case .day: EmptyView()
        case .said(let said) where said.isMine: DeskMine(said: said, id: item.id, chat: chat, plop: plop)
        case .said(let said) where said.isNote: Text(said.text).type(13).foregroundStyle(Tone.muted).textSelection(.enabled)
        case .said(let said): DeskReply(said: said, id: item.id, chat: chat, plop: plop, reading: reading)
        case .work(let work): GoingCard(work, plop: plop)
        case .step(let run): GoingCard(run, need: chat.chat?.need.flatMap { $0.job == run.job ? $0 : nil }, plop: plop)
        case .result(let finish): ResultCard(finish, in: chat.id).frame(maxWidth: 760, alignment: .leading)
        case .answered(let given):
            Text([given.question, given.answer].compactMap(\.self).joined(separator: " · ")).type(13).foregroundStyle(Tone.muted).textSelection(.enabled)
        case .moved(let to, let title, _): MovedLine(to: to, title: title)
        case .race(let race): RaceCard(race: race, plop: plop)
        }
    }
}

/// 내 말의 판. 오른쪽 아래 모서리만 뾰족하다.
struct MinePlate: ViewModifier {
    @Environment(\.deskRoom) private var room

    func body(content: Content) -> some View {
        content
            .type(15)
            .lineSpacing(5)
            .foregroundStyle(Tone.text)
            .padding(.horizontal, 17)
            .padding(.vertical, 12)
            .background(Tone.fill, in: UnevenRoundedRectangle(topLeadingRadius: 18, bottomLeadingRadius: 18, bottomTrailingRadius: 5, topTrailingRadius: 18, style: .continuous))
            .frame(maxWidth: min(room.width * 0.81, 685), alignment: .trailing)
            .fixedSize(horizontal: false, vertical: true)
    }
}

private struct DeskMine: View {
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
                .modifier(MinePlate())
            }
            if let memo = said.memo {
                Button { go(.memo(memo)) } label: { TailNote(say("메모에서 시작했어요"), .memo) }.buttonStyle(.plain)
            }
            MovedNote(said: said)
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }
}

private struct DeskReply: View {
    let said: Item.Said
    let id: String
    let chat: OpenChat
    let plop: Plop
    let reading: Reading
    @Environment(\.go) private var go
    @Environment(\.deskRoom) private var room

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            BubbleHold(said: said, id: id, chat: chat, plop: plop, side: .trailing) { isPicking in
                words(isPicking).frame(maxWidth: .infinity, alignment: .leading)
            }
            // 손을 올리면 나오는 단추는 글의 너비를 줄이지 않고 옆 여백에 놓인다
            .padding(.trailing, -min(32, room.pad))
            if !said.media.isEmpty { Pictures(shows: said.media, side: .leading) }
            if said.hasFailed, Novel.again.isIn, let before = chat.asked(before: id) {
                Button { BubbleHand(plop: plop, chat: chat, go: go).again(before) } label: { TailNote(say("다시 답하기"), .retry) }.buttonStyle(.plain)
            }
            MovedNote(said: said)
        }
    }

    @ViewBuilder private func words(_ isPicking: Bool) -> some View {
        if said.text.isEmpty, !said.isDone {
            PlopDesign.Mark.running
        } else if isPicking {
            BubbleWords(text: said.text, isPicking: true)
        } else if let live = reading.live(said, id: id) {
            GrowingWords(live: live, text: said.text, isDone: said.isDone)
        } else {
            Snippet(reading.writing(said, id: id))
        }
    }
}
#endif
