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
    /// plop 의 답에 이어진 걸음.
    var isBent = false

    var body: some View {
        content
            .background { if isMarked { Glow() } }
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var content: some View {
        switch item {
        // 날은 때와 함께 `TimeLine` 이 적는다
        case .day: EmptyView()
        case .said(let said) where said.isMine: MyBubble(said: said, id: item.id, chat: chat, plop: plop)
        case .said(let said) where said.isNote: NoteLine(words: said.text)
        case .said(let said) where said.movedTo != nil: MovedCard(said: said)
        case .said(let said): PlopBubble(said: said, id: item.id, chat: chat, plop: plop, reading: reading)
        case .work(let work): GoingCard(work, plop: plop)
        case .step(let run): GoingCard(run, need: chat.chat?.need.flatMap { $0.job == run.job ? $0 : nil }, isBent: isBent, plop: plop)
        case .result(let finish): ResultCard(finish, in: chat.id)
        case .answered(let given): AnsweredLine(given: given)
        case .moved(let to, let title, _): MovedLine(to: to, title: title)
        case .race(let race): RaceCard(race: race, plop: plop)
        }
    }
}

enum TalkSize {
    #if os(macOS)
    static let mine: CGFloat = 140
    static let plop: CGFloat = 56
    static let words: CGFloat = 10
    static let answer: CGFloat = 10
    /// 말풍선 없이 놓는 글은 줄마다 위아래로 줄 사이를 나눠 가져 그만큼 당긴다.
    static let bare: CGFloat = -2
    static let side: CGFloat = 14
    static let gap: CGFloat = 16
    static let out: CGFloat = 0
    #else
    /// 내 말의 왼쪽과 plop 의 말의 오른쪽에 비워 두는 만큼.
    static let mine: CGFloat = 56
    static let plop: CGFloat = 32
    /// 말풍선의 안 여백.
    static let words: CGFloat = 15
    /// 답의 글은 줄마다 위아래로 줄 사이를 나눠 가져 그만큼 덜 비운다.
    static let answer: CGFloat = 12
    static let side: CGFloat = 22
    static let gap: CGFloat = 18
    /// 말풍선은 카드보다 화면 끝에 이만큼 더 다가선다.
    static let out: CGFloat = 4
    #endif
}

extension View {
    /// 대화에 놓이는 것의 폭. 내 차례, 카드, 쓰는 칸의 양 끝이 한 줄에 선다.
    func talkWidth() -> some View {
        frame(maxWidth: Extent.home).padding(.horizontal, Space.side).frame(maxWidth: .infinity)
    }
}

// MARK: 때

/// 대화의 줄마다 그 위에 적을 때. 첫 줄, 날이 바뀐 줄, 앞의 것보다 한 시간 넘게 뒤인 줄에만 있다.
struct TimedItem: Identifiable {
    let item: Item
    let time: String?
    /// plop 의 답 바로 뒤에 이어진 걸음인지. 그 사이에 다른 것이 없을 때만이다.
    var isBent = false
    var id: String { item.id }

    /// 생각하는 물방울은 하나만 둔다. `isAwaiting` 이면 맨 아래에 이미 하나 있다.
    static func list(_ items: [Item], isAwaiting: Bool = false) -> [TimedItem] {
        var days = DayLine()
        var last: Date?, isAfter = false
        let shown = isAwaiting ? nil : items.last(where: \.isThinking)?.id
        return items.compactMap { item in
            if case .day = item { return nil }
            if item.isThinking, item.id != shown { return nil }
            let isBent = if case .step = item { isAfter } else { false }
            isAfter = switch item {
            case .said(let said): !said.isMine
            case .step: isAfter
            default: false
            }
            guard let at = item.at else { return TimedItem(item: item, time: nil, isBent: isBent) }
            let isNewDay = days.turn(to: at) != nil
            let isApart = last.map { at.timeIntervalSince($0) >= 3600 || (isNewDay && at > $0) } ?? true
            last = max(last ?? at, at)
            return TimedItem(item: item, time: isApart ? Moment.mark(at) : nil, isBent: isBent)
        }
    }
}

private extension Item {
    /// 아직 한 글자도 오지 않은 답.
    var isThinking: Bool {
        guard case .said(let said) = self else { return false }
        return said.isThinking
    }
}

extension Item.Said {
    var isThinking: Bool { !isMine && !isDone && text.isEmpty && media.isEmpty && movedTo == nil }
}

struct TimeLine: View {
    let words: String

    var body: some View {
        HStack(spacing: 10) {
            line
            Text(words).type(.tag, .regular).monospacedDigit().foregroundStyle(Tone.trace).lineLimit(1).fixedSize()
            line
        }
        .padding(.vertical, 8)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }

    private var line: some View { Rectangle().fill(Tone.line).frame(height: 0.5) }
}

struct Glow: View {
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

// MARK: 말이 아닌 한 줄

/// 화면 가운데의 흐린 한 줄.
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

/// plop 이 한 일을 알리는 말. 말풍선이 아니라 조용한 한 줄이다.
private struct NoteLine: View {
    let words: String

    var body: some View {
        Text(words).type(.sub).foregroundStyle(Tone.faint).lineLimit(2).padding(.leading, 6).padding(.vertical, -2)
    }
}

/// 부탁을 다른 스레드에 이어 두었다는 답. 누르면 그 스레드로 간다.
struct MovedCard: View {
    let said: Item.Said
    @Environment(\.go) private var go

    var body: some View {
        Button { said.movedTo.map { go(.thread($0)) } } label: {
            HStack(spacing: 12) {
                Glyph(.move, 13, .semibold).foregroundStyle(Tone.faint)
                VStack(alignment: .leading, spacing: 3) {
                    Text(words).type(.value).foregroundStyle(Tone.muted).lineLimit(2)
                    if !place.isEmpty { Text(place).type(.sub).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 4)
                Glyph(.next, 12, .semibold).foregroundStyle(Tone.trace)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 11)
            .background(Tone.card, in: .bubble)
            .overlay { Bubble().strokeBorder(Tone.line, lineWidth: 1) }
            .contentShape(.bubble)
        }
        .buttonStyle(DimStyle())
        .accessibilityElement(children: .combine)
        .accessibilityHint(say("그 스레드를 열어요"))
    }

    private var words: String { said.text.isEmpty ? say("이 부탁은 ‘\(said.movedProject ?? say("그 밖의 일"))’ 쪽으로 옮겨 처리해요.") : said.text }
    private var place: String { [said.movedProject, said.movedTitle].compactMap(\.self).joined(separator: " · ") }
}

/// 다른 스레드로 옮긴 자리. 누르면 그리로 간다.
struct MovedLine: View {
    let to: Int
    let title: String?
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.thread(to)) } label: {
            HStack(spacing: 8) {
                Glyph(.move, 11, .semibold).foregroundStyle(Tone.trace).frame(width: 12)
                Text(title.map { say("이 말은 ‘\($0)’ 스레드로 옮겼어요") } ?? say("이 말은 다른 스레드로 옮겼어요"))
                    .type(.sub).foregroundStyle(Tone.faint).lineLimit(2).multilineTextAlignment(.leading)
            }
            .frame(minHeight: 28)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityHint(say("그 스레드를 열어요"))
    }
}

/// 내가 고르거나 허용한 것. 고른 단추는 내가 한 말이라 내 말풍선에 담고, 위에 물음을 작게 적는다.
private struct AnsweredLine: View {
    let given: Item.Answered
    /// 물음이 길면 두 줄까지만 보이고, 누르면 다 보인다.
    @State private var isWhole = false
    @Environment(\.unfold) private var unfold

    var body: some View {
        if let answer = given.answer {
            VStack(alignment: .trailing, spacing: 4) {
                question(lines: 2).multilineTextAlignment(.trailing)
                Text(answer).type(.body).foregroundStyle(Tone.strong).textSelection(.enabled).minePlate().padding(.trailing, -TalkSize.out)
            }
            .padding(.leading, TalkSize.mine)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .accessibilityElement(children: .combine)
        } else {
            HStack(alignment: .top, spacing: 8) {
                Glyph(.check, 10, .semibold).foregroundStyle(Tone.trace).frame(width: 12, height: 18)
                question(lines: 1)
            }
            .frame(minHeight: 26)
        }
    }

    private func question(lines: Int) -> some View {
        Button { unfold { isWhole.toggle() } } label: {
            Text(given.question).type(.sub).foregroundStyle(Tone.faint).lineLimit(isWhole ? nil : lines).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .feel(isWhole)
    }
}
