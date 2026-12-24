import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// plop 의 생각: 무슨 이야기인지, 어디에 쓸지, 해 본다면 무엇부터. 아래에 할 만한 것의 단추.
struct MemoThought: View {
    let memo: Memo

    var body: some View {
        MemoCap(say("plop 의 생각"), top: 28)
        if memo.state == .reading, memo.gist == nil {
            Text(say("읽고 있어요. 다 읽으면 여기에 생각을 적어 둘게요.")).type(.value).foregroundStyle(Tone.faint)
        } else {
            words
        }
        MemoDeed(memo: memo).padding(.top, 14)
    }

    @ViewBuilder private var words: some View {
        if let gist = memo.gist ?? memo.summary {
            Text(gist).type(.body).foregroundStyle(Tone.strong).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
        }
        if let summary = memo.summary, summary != memo.gist, summary != memo.said, memo.gist != nil { FoldText(summary, lines: 3).padding(.top, 10) }
        VStack(alignment: .leading, spacing: 10) {
            fact(say("쓸 곳"), memo.place)
            fact(say("드는 품"), memo.cost)
            fact(say("걸리는 것"), memo.block)
            fact(say("해 본다면"), memo.step)
        }
        .padding(.top, 16)
        if let reason = memo.reason { Hint(reason, .info).padding(.top, 10) }
    }

    @ViewBuilder private func fact(_ name: String, _ text: String?) -> some View {
        if let text {
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                Text(name).type(.sub).foregroundStyle(Tone.faint).frame(minWidth: 68, alignment: .leading)
                Text(text).type(.value).foregroundStyle(Tone.muted).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// 지금 어떻게 되어 있는지 한 줄과, 할 만한 것의 단추.
private struct MemoDeed: View {
    let memo: Memo
    @Environment(Plop.self) private var plop

    var body: some View {
        switch memo.state {
        case .applied:
            VStack(alignment: .leading, spacing: 10) {
                Text(done).type(.value).foregroundStyle(Tone.faint).lineLimit(2)
                MemoActs(memo: memo)
            }
        case .kept where memo.reminder != nil:
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text([memo.reminder?.day(in: plop), memo.reminder?.text].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · "))
                    .type(.value).foregroundStyle(Tone.faint).lineLimit(2)
                MemoActs(memo: memo).fixedSize(horizontal: true, vertical: false)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        default: MemoActs(memo: memo)
        }
    }

    private var done: String {
        if let summary = memo.applied?.summary { return summary }
        if memo.applied?.state == .failed { return say("하다가 멈췄어요") }
        return memo.threadName.map { say("‘\($0)’ 스레드에 맡겼어요") } ?? say("AI에게 맡겼어요")
    }
}

/// 같은 메모를 다른 데에 쓰는 생각들.
struct MemoIdeas: View {
    let memo: Memo
    @Environment(Plop.self) private var plop

    var body: some View {
        MemoCap(say("다른 곳에 쓴다면"))
        ForEach(memo.ideas) { idea in
            if idea.id != memo.ideas.first?.id { Hairline() }
            HStack(spacing: Space.medium) {
                VStack(alignment: .leading, spacing: 4) {
                    if let place = idea.place { Text(place).type(.value, .semibold).foregroundStyle(Tone.strong) }
                    Text(idea.text).type(.value).foregroundStyle(Tone.muted)
                    if let why = idea.why { Text(why).type(.sub).foregroundStyle(Tone.faint) }
                }
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                if memo.state != .reading {
                    GlassButton(say("이걸로"), size: .small) { plop.tell(memo: API.apply(memo: memo.id, words: idea.text, place: idea.place)) }
                        .accessibilityLabel(say("“\(idea.text)” 해 보기"))
                }
            }
            .padding(.vertical, 6)
            .frame(minHeight: pick(0, 56))
        }
    }
}

/// 메모에 대해 주고받은 말. 아래 칸에 한마디 적으면 plop 이 읽고 답한다.
struct MemoTalk: View {
    let memo: Memo

    var body: some View {
        if !memo.lines.isEmpty || memo.isAnswering {
            MemoCap(say("덧붙인 말"))
            VStack(alignment: .leading, spacing: Space.medium) {
                ForEach(memo.lines) { MemoBubble(text: $0.text, isMine: $0.isMine) }
                if memo.isStuck {
                    Text(say("곧 다시 볼게요")).type(.sub).foregroundStyle(Tone.faint)
                } else if memo.isAnswering {
                    ThinkingDots()
                }
            }
        }
    }
}

private struct MemoBubble: View {
    let text: String
    let isMine: Bool

    var body: some View {
        Text(text)
            .type(isMine ? .value : .body)
            .foregroundStyle(Tone.strong)
            .textSelection(.enabled)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 14).padding(.vertical, 10)
            .background(isMine ? Tone.fill : Tone.card, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            .frame(maxWidth: .infinity, alignment: isMine ? .trailing : .leading)
            .padding(isMine ? .leading : .trailing, isMine ? Space.huge : Space.far)
    }
}

/// 메모 아래의 칸. 적은 말을 메모에 덧붙인다.
struct NoteBar: View {
    let memo: Memo
    @Environment(Plop.self) private var plop
    @State private var text = ""
    @State private var isTyping = false

    var body: some View {
        Composer {
            Color.clear.frame(width: pick(4, 10), height: 1)
        } field: {
            Editor($text, say("생각 덧붙이기"), focus: $isTyping, send: send)
        } tail: {
            GlassButton(.send, say("덧붙이기"), .main, action: send).disabled(said.isEmpty)
        }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func send() {
        guard !said.isEmpty else { return }
        plop.add(words: said, to: memo.id)
        text = ""
    }
}
