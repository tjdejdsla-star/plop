import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// plop 의 생각: 무슨 이야기인지, 어디에 쓸지, 해 본다면 무엇부터. 단추까지 이 카드에서 끝난다.
struct MemoThought: View {
    let memo: Memo
    @Environment(Plop.self) private var plop

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.medium) {
                if memo.state == .reading, memo.gist == nil {
                    ThinkingDots()
                    Text(say("읽고 있어요. 다 읽으면 생각을 적어 둘게요")).type(.sub).foregroundStyle(Tone.faint)
                } else {
                    words
                }
                if let line { Hint(line, memo.reminder != nil ? .bell : .check) }
                MemoActs(memo: memo)
            }
        }
    }

    @ViewBuilder private var words: some View {
        SectionHead(say("plop 의 생각"))
        if let gist = memo.gist ?? memo.summary { Text(gist).type(.body).foregroundStyle(Tone.strong).textSelection(.enabled) }
        if let summary = memo.summary, summary != memo.gist, summary != memo.said, memo.gist != nil { FoldText(summary, lines: 3) }
        VStack(alignment: .leading, spacing: 6) {
            fact(say("쓸 곳"), memo.place)
            fact(say("해 본다면"), memo.step)
            fact(say("드는 품"), memo.cost)
            fact(say("걸리는 것"), memo.block)
        }
        if let reason = memo.reason { Hint(reason, .info) }
    }

    @ViewBuilder private func fact(_ name: String, _ text: String?) -> some View {
        if let text {
            HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
                Text(name).type(.sub).foregroundStyle(Tone.faint).frame(width: pick(64, 72), alignment: .leading)
                Text(text).type(.sub).foregroundStyle(Tone.text).frame(maxWidth: .infinity, alignment: .leading)
            }
            .accessibilityElement(children: .combine)
        }
    }

    /// 지금 어떻게 되어 있는지 한 줄.
    private var line: String? {
        if let reminder = memo.reminder {
            // 메모에 적힌 날은 처음 건 날이다. 때를 고쳤을 수 있어 걸린 알림을 본다
            let when = reminder.booking.flatMap { id in plop.auto.bookings.first { $0.id == id }?.when }
            return when.map { say("\($0)에 알려 드릴게요") } ?? say("알려 드리기로 했어요")
        }
        guard memo.state == .applied else { return nil }
        if let summary = memo.applied?.summary { return summary }
        return switch memo.applied?.state {
        case .running: say("“\(memo.threadName ?? say("새 스레드"))”에서 하고 있어요")
        case .failed: say("하다가 멈췄어요")
        default: memo.threadName.map { say("“\($0)”에 맡겼어요") } ?? say("맡겼어요")
        }
    }
}

/// 같은 메모를 다른 데에 쓰는 생각들.
struct MemoIdeas: View {
    let memo: Memo
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(say("다른 곳에 쓴다면"))
            Rows {
                ForEach(memo.ideas) { idea in
                    LongRow(idea.text, [idea.place, idea.why].compactMap(\.self).joined(separator: " · ")) {
                        if memo.state != .reading {
                            GlassButton(say("이걸로"), size: .small) { plop.tell(memo: API.apply(memo: memo.id, idea: idea.id)) }
                                .accessibilityLabel(say("“\(idea.text)” 해 보기"))
                        }
                    }
                }
            }
        }
    }
}

/// 메모에 대해 주고받은 말. 아래에 한마디 더 적으면 plop 이 읽고 답한다.
struct MemoTalk: View {
    let memo: Memo
    @Environment(Plop.self) private var plop
    @State private var text = ""

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            SectionHead(say("덧붙인 말"))
            if let question = memo.question { bubble(question, isMine: false) }
            ForEach(memo.lines) { bubble($0.text, isMine: $0.isMine) }
            if memo.isStuck {
                Hint(say("답을 받지 못했어요. 다시 적어 주시면 읽어 볼게요"), .info)
            } else if memo.isAnswering {
                ThinkingDots()
            }
            HStack(spacing: Space.medium) {
                Field($text, memo.question == nil ? say("더 알려 줄 말이나 물어볼 말") : say("답하기"), done: send)
                if !said.isEmpty { GlassButton(say("덧붙이기"), action: send).transition(.opacity) }
            }
            .animation(Move.small, value: said.isEmpty)
        }
    }

    private func bubble(_ words: String, isMine: Bool) -> some View {
        Text(words)
            .type(.row)
            .foregroundStyle(isMine ? Tone.strong : Tone.text)
            .textSelection(.enabled)
            .padding(.horizontal, isMine ? Space.large : 0)
            .padding(.vertical, isMine ? Space.small + 2 : 0)
            .background { if isMine { Bubble().fill(Tone.fill) } }
            .frame(maxWidth: .infinity, alignment: isMine ? .trailing : .leading)
            .padding(isMine ? .leading : .trailing, Space.huge)
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func send() {
        guard !said.isEmpty else { return }
        plop.add(words: said, to: memo.id)
        text = ""
    }
}
