import PlopDesign
import PlopStore
import SwiftUI

/// 말 하나를 펴 놓고 글자를 짚어 고르는 화면. 말풍선 메뉴의 "텍스트 선택"이 연다.
struct WordsPage: View {
    let text: String
    @Environment(Plop.self) private var plop

    var body: some View {
        Leaf(say("텍스트 선택"), .plain, width: Extent.reading) {
            #if os(iOS)
            PickedWords(text: text).ignoresSafeArea(edges: .bottom)
            #else
            ScrollView {
                Text(text).type(.body).foregroundStyle(Tone.strong).textSelection(.enabled)
                    .frame(maxWidth: Extent.reading, alignment: .leading)
                    .padding(.horizontal, Space.side)
                    .padding(.vertical, 12)
            }
            #endif
        } tail: {
            BarWord(say("전체 복사")) { BubbleHand.copy(text, plop, saying: say("전체를 복사했어요")) }
        }
    }
}

#if os(iOS)
/// 처음에는 모두 골라 둔다. 바로 복사하거나 손잡이로 줄인다.
private struct PickedWords: UIViewRepresentable {
    let text: String
    @Environment(\.dynamicTypeSize) private var size

    func makeUIView(context: Context) -> UITextView {
        let view = UITextView()
        view.isEditable = false
        view.backgroundColor = .clear
        view.textContainerInset = UIEdgeInsets(top: 12, left: 16, bottom: 40, right: 16)
        view.alwaysBounceVertical = true
        view.tintColor = .label
        Task {
            // 화면이 다 밀려온 뒤에 골라야 손잡이가 제자리에 놓인다
            try? await Task.sleep(for: .milliseconds(450))
            view.becomeFirstResponder()
            view.selectedRange = NSRange(location: 0, length: (view.text as NSString).length)
        }
        return view
    }

    func updateUIView(_ view: UITextView, context: Context) {
        let font = UIFontMetrics(forTextStyle: .body).scaledFont(for: .systemFont(ofSize: TypeStep.body.size))
        guard view.text != text || view.font?.pointSize != font.pointSize else { return }
        let lines = NSMutableParagraphStyle()
        lines.lineSpacing = 6
        view.attributedText = NSAttributedString(string: text, attributes: [.font: font, .paragraphStyle: lines, .foregroundColor: UIColor(Tone.strong), .kern: -0.2])
    }
}
#endif
