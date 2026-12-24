import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 대화의 한 줄. 본체가 준 차례 그대로 하나씩 그린다.
struct TalkLine: View {
    let item: Item
    let chat: OpenChat
    let plop: Plop
    let reading: Reading
    /// 찾아온 그 줄. 잠깐 밝아졌다 돌아온다.
    let isMarked: Bool

    var body: some View {
        content
            .padding(.vertical, gap)
            .background { if isMarked { Glow() } }
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var content: some View {
        switch item {
        case .day(let day): Text(day).type(.sub).foregroundStyle(Tone.faint).frame(maxWidth: .infinity).accessibilityAddTraits(.isHeader)
        case .said(let said) where said.isMine: MyBubble(said: said, id: item.id, chat: chat, plop: plop)
        case .said(let said) where said.isNote: SideNote(said.text)
        case .said(let said): PlopBubble(said: said, id: item.id, chat: chat, plop: plop, reading: reading)
        case .work(let work): GoingCard(work, plop: plop)
        case .step(let run): GoingCard(run, need: chat.chat?.need.flatMap { $0.job == run.job ? $0 : nil }, plop: plop)
        case .result(let finish): ResultCard(finish, in: chat.id)
        case .answered(let given): AnsweredLine(given: given)
        case .moved(let to, let title, _): MovedLine(to: to, title: title)
        case .race(let race): RaceCard(race: race, plop: plop)
        }
    }

    private var gap: CGFloat {
        switch item {
        case .day: Space.medium
        case .said, .answered, .moved: 5
        case .work, .step, .result, .race: Space.small
        }
    }
}

enum TalkSize {
    #if os(macOS)
    static let mine: CGFloat = 140
    static let plop: CGFloat = 56
    static let words: CGFloat = 10
    static let side: CGFloat = 14
    #else
    static let mine: CGFloat = 56
    static let plop: CGFloat = 16
    static let words: CGFloat = 11
    static let side: CGFloat = 15
    #endif
}

extension View {
    /// 대화에 놓이는 것의 폭. 내 차례, 카드, 쓰는 칸의 양 끝이 한 줄에 선다.
    func talkWidth() -> some View {
        frame(maxWidth: Extent.home).padding(.horizontal, Space.side).frame(maxWidth: .infinity)
    }
}

private struct Glow: View {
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

/// 말이 아닌 일을 알리는 흐린 한 줄.
struct SideNote: View {
    private let words: String
    private let icon: Icon?

    init(_ words: String, _ icon: Icon? = nil) {
        self.words = words
        self.icon = icon
    }

    var body: some View {
        HStack(spacing: 6) {
            if let icon { Glyph(icon, 12) }
            Text(words).type(.sub).multilineTextAlignment(.center)
        }
        .foregroundStyle(Tone.faint)
        .frame(maxWidth: .infinity)
    }
}

/// 다른 스레드로 이어진 자리. 누르면 그리로 간다.
struct MovedLine: View {
    let to: Int
    let title: String?
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.thread(to)) } label: {
            SideNote(title.map { say("‘\($0)’ 스레드에서 이어 해요") } ?? say("다른 스레드에서 이어 해요"), .move).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint(say("그 스레드를 열어요"))
    }
}

/// 내가 고르거나 허용한 것.
private struct AnsweredLine: View {
    let given: Item.Answered
    @State private var isWhole = false

    var body: some View {
        ViewThatFits(in: .horizontal) {
            words.fixedSize()
            // 다 보이지 않을 때만 눌러서 편다
            Button { withAnimation(Move.small) { isWhole.toggle() } } label: { words.contentShape(Rectangle()) }.buttonStyle(.plain)
        }
        .padding(.leading, TalkSize.mine)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .accessibilityElement(children: .combine)
    }

    private var words: some View {
        VStack(alignment: .trailing, spacing: 3) {
            Text(given.question).type(.sub).foregroundStyle(Tone.faint).lineLimit(isWhole ? nil : 1).multilineTextAlignment(.trailing)
            if let answer = given.answer {
                HStack(spacing: 5) {
                    Glyph(.check, 10, .semibold).foregroundStyle(Tone.muted)
                    Text(answer).type(.sub, .medium).foregroundStyle(Tone.strong).lineLimit(isWhole ? nil : 2)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 7)
                .background(Tone.fill, in: .bubble)
            }
        }
    }
}
