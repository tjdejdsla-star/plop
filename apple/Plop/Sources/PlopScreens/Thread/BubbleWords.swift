import PlopDesign
import SwiftUI

/// 말풍선의 보통 글. 붙여 넣은 긴 글은 접어 두고, 골라서 복사하는 중이면 글자를 짚을 수 있는 글로 바뀐다.
struct BubbleWords: View {
    let text: String
    let isPicking: Bool
    /// 지난 대화는 스레드보다 줄이 조금 촘촘하다.
    var isClose = false
    @State private var isWhole = false

    var body: some View {
        #if os(iOS)
        if isPicking { PickedWords(text: text) } else { plain }
        #else
        // 늘 고를 수 있게 두면 오른쪽 단추가 말풍선 메뉴 대신 시스템의 글 메뉴를 연다
        if isPicking { plain.textSelection(.enabled) } else { plain }
        #endif
    }

    private var plain: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(text)
                .transformEnvironment(\.lineSpacing) { if isClose { $0 = 4 } }
                .type(.body).foregroundStyle(Tone.strong).lineLimit(isWhole || !isLong ? nil : 12)
            if isLong {
                Button { isWhole.toggle() } label: {
                    Text(isWhole ? say("접기") : say("더 보기")).type(.sub, .semibold).foregroundStyle(Tone.muted).frame(minHeight: 28).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
    }

    /// 열두 줄을 넘길 만한 글. 재지 않고 어림한다.
    private var isLong: Bool { text.utf8.count > 1400 || text.utf8.count { $0 == 0x0A } > 13 }
}

#if os(iOS)
/// 아이폰에서 글자를 짚어 고르는 글. 처음에는 모두 골라 둔다.
private struct PickedWords: UIViewRepresentable {
    let text: String
    @Environment(\.dynamicTypeSize) private var size

    func makeUIView(context: Context) -> UITextView {
        let view = UITextView()
        view.isEditable = false
        view.isScrollEnabled = false
        view.backgroundColor = .clear
        view.textContainerInset = .zero
        view.textContainer.lineFragmentPadding = 0
        view.tintColor = .label
        view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        Task {
            view.becomeFirstResponder()
            view.selectAll(nil)
        }
        return view
    }

    func updateUIView(_ view: UITextView, context: Context) {
        if view.text != text { view.text = text }
        view.font = UIFontMetrics(forTextStyle: .body).scaledFont(for: .systemFont(ofSize: TypeStep.body.size))
        view.textColor = UIColor(Tone.strong)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UITextView, context: Context) -> CGSize? {
        let room = proposal.width ?? 300
        let fit = uiView.sizeThatFits(CGSize(width: room, height: .greatestFiniteMagnitude))
        return CGSize(width: min(fit.width, room), height: fit.height)
    }
}
#endif
