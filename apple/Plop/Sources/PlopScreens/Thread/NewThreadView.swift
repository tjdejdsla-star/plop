import PlopData
import PlopDesign
import PlopStore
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
        Leaf(say("새 스레드")) {
            VStack(spacing: Space.large) {
                Spacer(minLength: 0)
                if let sent { waiting(sent) } else { opening }
                Spacer(minLength: 0)
                Spacer(minLength: 0)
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

    /// 보낸 말은 바로 보이고, 스레드가 정해지면 그 화면으로 넘어간다.
    private func waiting(_ line: Line) -> some View {
        VStack(spacing: Space.medium) {
            Text(line.text)
                .type(.body)
                .foregroundStyle(Tone.strong)
                .lineLimit(6)
                .padding(.horizontal, TalkSize.side)
                .padding(.vertical, TalkSize.words)
                .background(Tone.fill, in: .bubble)
                .padding(.horizontal, Space.wide)
            if plop.reach == .live { ThinkingDots() } else { TailNote(say("이어지면 보내요"), .history) }
            GlassButton(say("다른 일 쓰기"), .write, size: .small) { sent = nil }
        }
        .frame(maxWidth: Extent.reading)
    }
}
