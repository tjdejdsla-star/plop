import SwiftUI

/// 그 자리에서 한 번 더 묻는 줄. 되돌릴 수 없는 일에만 쓴다. 으뜸 단추는 오른쪽.
public struct Confirm: View {
    private let question: String
    private let yes: String
    private let accept: () -> Void
    private let cancel: () -> Void

    public init(_ question: String, yes: String, accept: @escaping () -> Void, no cancel: @escaping () -> Void) {
        self.question = question
        self.yes = yes
        self.accept = accept
        self.cancel = cancel
    }

    public var body: some View {
        HStack(spacing: Space.small) {
            Text(question)
                .type(.sub, .medium)
                .foregroundStyle(Tone.text)
                .lineLimit(3)
                .frame(maxWidth: .infinity, alignment: .leading)
            GlassRow {
                GlassButton(String(localized: "취소", bundle: .module), size: .small, action: cancel)
                GlassButton(yes, nil, .main, size: .small, action: accept)
            }
            .fixedSize()
        }
        .padding(.vertical, 6)
        .frame(minHeight: pick(40, 48))
        .transition(.opacity)
    }
}

public extension View {
    /// 물을 때 이 줄이 통째로 물음으로 바뀐다. about 은 물음 아래의 흐린 한 줄.
    /// `Row(…).confirm($asking, "모두 지울까요?", about: "다음부터 다시 물어요.", yes: "지우기") { … }`
    func confirm(_ asking: Binding<Bool>, _ question: String, about: String? = nil, yes: String, accept: @escaping () -> Void) -> some View {
        modifier(ConfirmSwap(asking: asking, question: question, about: about, yes: yes, accept: accept))
    }
}

private struct ConfirmSwap: ViewModifier {
    @Binding var asking: Bool
    let question: String
    let about: String?
    let yes: String
    let accept: () -> Void
    @Environment(\.rowRoom) private var room

    #if os(macOS)
    /// 줄이 있던 자리에 물음 상자가 앉는다.
    func body(content: Content) -> some View {
        Group {
            if asking { AskBox(question, about, yes: yes, accept: agree) { asking = false }.padding(6) } else { content.transition(.opacity) }
        }
        .animation(.easeOut(duration: 0.15), value: asking)
    }
    #else
    func body(content: Content) -> some View {
        ZStack {
            // 자리를 지켜 아래 줄이 움직이지 않는다
            content.opacity(asking ? 0 : 1).allowsHitTesting(!asking).accessibilityHidden(asking)
            if asking { line }
        }
        .animation(Move.small, value: asking)
        .task(id: asking) {
            // 물어 둔 채 다른 줄을 보러 가면 스스로 돌아온다. 화면을 읽어 주는 동안은 기다린다
            guard asking, !UIAccessibility.isVoiceOverRunning else { return }
            try? await Task.sleep(for: .seconds(6))
            if !Task.isCancelled { asking = false }
        }
    }

    private var line: some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(question).type(.value, .semibold, tight: true).foregroundStyle(Tone.strong).lineLimit(2)
                if let about { Text(about).type(.sub).foregroundStyle(Tone.faint).lineLimit(2) }
            }
            // 단추에 바싹 붙지 않게 한 줄로 다 못 들어가면 두 줄로 접는다
            .padding(.trailing, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            PillButton(String(localized: "아니요", bundle: .module)) { asking = false }
            PillButton(yes, isMain: true, action: agree)
        }
        .padding(.leading, room.side)
        .padding(.trailing, room.side == 0 ? -8 : 10)
        .padding(.vertical, 6)
        .transition(.opacity.combined(with: .scale(scale: 0.98)))
    }
    #endif

    private func agree() {
        asking = false
        accept()
    }
}
