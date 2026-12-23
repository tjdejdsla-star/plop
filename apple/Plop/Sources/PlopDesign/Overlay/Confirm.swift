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
            GlassRow(gap: 6) {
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
    /// 물을 때 이 줄이 통째로 물음으로 바뀐다. `Row(…).confirm($asking, "되돌릴 수 없어요", yes: "지우기") { … }`
    func confirm(_ asking: Binding<Bool>, _ question: String, yes: String, accept: @escaping () -> Void) -> some View {
        modifier(ConfirmSwap(asking: asking, question: question, yes: yes, accept: accept))
    }
}

private struct ConfirmSwap: ViewModifier {
    @Binding var asking: Bool
    let question: String
    let yes: String
    let accept: () -> Void
    @Environment(\.rowRoom) private var room

    func body(content: Content) -> some View {
        ZStack {
            // 자리를 지켜 아래 줄이 움직이지 않는다
            content.opacity(asking ? 0 : 1).allowsHitTesting(!asking).accessibilityHidden(asking)
            if asking {
                Confirm(question, yes: yes) {
                    asking = false
                    accept()
                } no: {
                    asking = false
                }
                .padding(.horizontal, room.side)
            }
        }
        .animation(Move.small, value: asking)
    }
}
