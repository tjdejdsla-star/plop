import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 첫 말을 쓰는 자리. 어디서 할지와 누가 할지는 고르지 않아도 된다.
public struct NewThreadView: View {
    private let project: String?
    @State private var isChoosing = false
    /// 방금 보낸 말. 어느 스레드가 됐는지 알게 되면 그리로 간다.
    @State private var sent: Line?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(project: String? = nil) { self.project = project }

    public var body: some View {
        Leaf(say("새 스레드"), .side) {
            Group {
                if let sent {
                    FirstWords(line: sent, plop: plop) { self.sent = nil }
                } else {
                    VStack(spacing: Space.large) {
                        Spacer(minLength: 0)
                        opening
                        Spacer(minLength: 0)
                        Spacer(minLength: 0)
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
            .onTapGesture { pen.isTyping = false }
            .takesDrops(pen, plop)
        }
        .onAppear {
            if pen.project == nil { pen.project = project }
            pen.isTyping = true
        }
        .onChange(of: landing) { _, thread in
            guard let thread else { return }
            sent = nil
            // 이어서 쓸 수 있게 손은 쓰는 칸에 둔다. 아이폰에서는 글자판이 답을 가린다
            if Taste.isMac { plop.pens[.thread(thread)].isTyping = true }
            go(.thread(thread))
        }
    }

    private var target: Target { .new(project: project) }
    private var pen: Pen { plop.pens[target] }
    private var landing: Int? { sent.flatMap { plop.landed[$0.id] } }

    private var opening: some View {
        VStack(spacing: Space.medium) {
            Text(say("무엇을 할까요")).type(.title).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            WriteBar(target, say("할 일을 적어 주세요")) { sent = $0 }
            GlassButton(pen.project ?? say("프로젝트는 알아서"), .project, size: .small) { isChoosing.toggle() }
                .popup($isChoosing) { ProjectMenu(now: pen.project) { pen.project = $0 } }
        }
    }
}

/// 보낸 말은 바로 보이고, 스레드가 정해지면 그 화면으로 넘어간다. 물음이면 스레드가 되지 않으니 답을 여기서 보인다.
private struct FirstWords: View {
    let line: Line
    let plop: Plop
    let again: () -> Void
    @State private var live = Live("")
    /// 답이 끝나고도 스레드가 되지 않았다. 일이 될 말은 답 바로 뒤에 스레드가 정해진다.
    @State private var isAnswer = false
    @Environment(\.go) private var go

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.medium) {
                Text(line.text)
                    .type(.body)
                    .foregroundStyle(Tone.strong)
                    .padding(.horizontal, TalkSize.side)
                    .padding(.vertical, TalkSize.words)
                    .background(Tone.fill, in: .bubble)
                    .padding(.leading, TalkSize.mine)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                answer
            }
            .padding(.vertical, Space.medium)
            .talkWidth()
        }
        .bottomBar {
            HStack(spacing: Space.small) {
                if isAnswer { GlassButton(say("홈에서 이어 하기"), .talk, size: .small) { go(.home) } }
                GlassButton(say("다른 일 쓰기"), .write, size: .small, action: again)
            }
            .padding(.vertical, Space.medium)
            .animation(Move.small, value: isAnswer)
        }
        .task(id: reply?.isDone) {
            guard reply?.isDone == true else { return }
            try? await Task.sleep(for: .seconds(2))
            isAnswer = !Task.isCancelled
        }
    }

    private var reply: Talk? { plop.reply(to: line.id) }

    @ViewBuilder private var answer: some View {
        if let why = plop.refused[line.id] {
            Button { plop.resend(line.id) } label: {
                VStack(alignment: .trailing, spacing: 2) {
                    TailNote(say("보내지 못했어요 · 다시"), .retry, tone: Tone.strong)
                    Text(why).type(.sub).foregroundStyle(Tone.faint).multilineTextAlignment(.trailing)
                }
            }
            .buttonStyle(.plain)
            .frame(maxWidth: .infinity, alignment: .trailing)
        } else if let mac = plop.handed[line.id] {
            SideNote(say("‘\(mac)’에 맡겼어요. 스레드와 결과는 그 컴퓨터의 plop 에 생겨요"), .mac)
        } else if plop.reach != .live {
            TailNote(say("이어지면 보내요"), .history).frame(maxWidth: .infinity, alignment: .trailing)
        } else {
            Group {
                if let reply, !reply.text.isEmpty { GrowingWords(live: live, text: reply.text, isDone: reply.isDone) } else { ThinkingDots().frame(minHeight: 20) }
            }
            .textLook(.talk)
            .padding(.horizontal, TalkSize.side)
            .padding(.vertical, TalkSize.words)
            .waterPlate()
            .padding(.trailing, TalkSize.plop)
        }
    }
}
