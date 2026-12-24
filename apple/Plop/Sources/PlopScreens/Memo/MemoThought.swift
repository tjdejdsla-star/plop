import PlopData
import PlopDesign
import PlopStore
import PlopText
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
            Text(gist).tracking(0).type(.body).foregroundStyle(Tone.strong).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
        }
        if Novel.kin.isIn, let summary = memo.summary, summary != memo.gist, summary != memo.said, memo.gist != nil {
            FoldText(summary, lines: 3).padding(.top, 10)
        }
        VStack(alignment: .leading, spacing: 10) {
            fact(say("쓸 곳"), memo.place)
            fact(say("드는 품"), memo.cost)
            fact(say("걸리는 것"), memo.block)
            fact(say("해 본다면"), memo.step)
        }
        .padding(.top, 16)
        if Novel.kin.isIn, let reason = memo.reason { Hint(reason, .info).padding(.top, 10) }
    }

    @ViewBuilder private func fact(_ name: String, _ text: String?) -> some View {
        if let text {
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                // 큰 글자나 영어에서 이름이 길어져도 값에 붙지 않게
                Text(name).type(.sub).foregroundStyle(Tone.faint).padding(.trailing, Space.small).frame(minWidth: 68, alignment: .leading)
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
                Text(memo.threadName.map { say("‘\($0)’ 스레드에 맡겼어요") } ?? say("AI에게 맡겼어요")).type(.value).foregroundStyle(Tone.faint).lineLimit(2)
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
                    if Novel.kin.isIn, let why = idea.why { Text(why).type(.sub).foregroundStyle(Tone.faint) }
                }
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                if memo.state != .reading {
                    GlassButton(say("이걸로"), size: .chip) { plop.tell(memo: API.apply(memo: memo.id, words: idea.text, place: idea.place)) }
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

    @Environment(\.accessibilityReduceMotion) private var isCalm

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !memo.lines.isEmpty || memo.isAnswering { MemoCap(say("덧붙인 말")) }
            VStack(alignment: .leading, spacing: Space.medium) {
                ForEach(memo.lines) { line in
                    if line.isMine {
                        MemoSaid(text: line.text).transition(isCalm ? .opacity : .asymmetric(insertion: MemoSaid.rising, removal: .opacity))
                    } else {
                        MemoReply(line.text).id(line.text).transition(.opacity.combined(with: .scale(scale: 0.9, anchor: .leading)))
                    }
                }
                if memo.isAnswering { Waits().transition(.opacity) }
                if memo.isStuck { Text(say("곧 다시 볼게요")).type(.sub).foregroundStyle(Tone.faint) }
            }
            .animation(.spring(duration: Launch.time, bounce: 0.22), value: memo.lines.count)
            .animation(.easeOut(duration: 0.25), value: memo.isAnswering)
        }
    }
}

/// 내가 덧붙인 말. 보내면 스레드의 말풍선처럼 아래에서 떠오른다.
private struct MemoSaid: View {
    let text: String

    static let rising = AnyTransition.modifier(active: Sunk(far: 1), identity: Sunk(far: 0))

    var body: some View {
        Text(text)
            .type(.value)
            .foregroundStyle(Tone.strong)
            .textSelection(.enabled)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 14).padding(.vertical, 10)
            .background(Tone.fill, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            .frame(maxWidth: .infinity, alignment: .trailing)
            .padding(.leading, Space.huge)
    }

    /// `Rising` 과 같은 만큼 내려앉은 모습.
    private struct Sunk: ViewModifier {
        let far: CGFloat

        func body(content: Content) -> some View {
            content.scaleEffect(1 - 0.07 * far, anchor: .bottomTrailing).offset(y: 46 * far).opacity(1 - 0.7 * far)
        }
    }
}

/// plop 의 답. 스레드의 답과 같은 물방울 말풍선이다.
private struct MemoReply: View {
    @State private var writing: Writing

    init(_ text: String) { _writing = State(initialValue: Writing(text)) }

    var body: some View {
        Snippet(writing)
            .textLook(.talk)
            .textSelection(.enabled)
            .frame(minWidth: 36, alignment: .leading)
            .padding(.horizontal, TalkSize.side)
            .padding(.vertical, TalkSize.answer)
            .waterPlate()
            // 물의 테두리는 글 상자보다 조금 넓다
            .padding(.leading, -4)
            .padding(.top, -3)
            .padding(.bottom, 8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.trailing, Space.far)
    }
}

/// 메모 아래의 칸. 적은 말과 붙인 것을 메모에 덧붙인다.
struct NoteBar: View {
    let memo: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        MemoPad(.memo(memo), say("생각 덧붙이기"), say("덧붙이기")) { await plop.add(words: $0, files: $1, to: memo) }.padding(.top, pick(0, 14))
    }
}
