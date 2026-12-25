import PlopDesign
import SwiftUI

/// 말풍선의 보통 글. 붙여 넣은 긴 글은 접어 둔다.
struct BubbleWords: View {
    let text: String
    /// 지난 대화는 스레드보다 줄이 조금 촘촘하다.
    var isClose = false
    @State private var isWhole = false
    @Environment(\.unfold) private var unfold

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(text)
                .transformEnvironment(\.lineSpacing) { if let gap { $0 = gap } }
                .type(.body).foregroundStyle(pick(Tone.text, Tone.strong)).lineLimit(isWhole || !isLong ? nil : 12)
                .environment(\.isUntracked, isMac)
            if isLong {
                Button { unfold { isWhole.toggle() } } label: {
                    Text(isWhole ? say("접기") : say("더 보기")).type(.sub, .semibold).foregroundStyle(Tone.muted).frame(minHeight: 28).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .feel(isWhole)
            }
        }
    }

    /// 내 말의 줄 사이. 답의 글보다 촘촘하다.
    private var gap: CGFloat? { isClose ? 4 : isMac ? 5 : nil }

    /// 열두 줄을 넘길 만한 글. 재지 않고 어림한다.
    private var isLong: Bool { text.utf8.count > 1400 || text.utf8.count { $0 == 0x0A } > 13 }
}
