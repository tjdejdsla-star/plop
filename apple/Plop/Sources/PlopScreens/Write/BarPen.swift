#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 메뉴 막대의 판에 놓는 한 줄 칸. 떠오른 말을 적고 돌아옴 글쇠를 누르면 끝이다.
/// 쓰던 글과 끌어다 놓은 파일은 첫 화면의 쓰는 칸과 같은 것이라, 큰 창에서 이어 쓸 수 있다.
public struct BarPen: View {
    private let sent: (Line) -> Void
    @Environment(Plop.self) private var plop

    public init(sent: @escaping (Line) -> Void) { self.sent = sent }

    public var body: some View { PenLine(pen: plop.pens[.home], plop: plop, sent: sent) }
}

private struct PenLine: View {
    let pen: Pen
    let plop: Plop
    let sent: (Line) -> Void
    @State private var isTyping = true

    var body: some View {
        @Bindable var pen = pen
        VStack(alignment: .leading, spacing: Space.small) {
            Tray(pen: pen)
            HStack(alignment: .bottom, spacing: 10) {
                Editor($pen.text, say("생각나는 대로 쓰세요"), lines: 1...8, size: 14.5, gap: 3, focus: $isTyping, send: send, paste: { Clip(pen: pen, plop: plop).take($0) })
                    .frame(minHeight: 30)
                Button(action: send) {
                    Glyph(.send, 13, .semibold).foregroundStyle(Tone.inverse).frame(width: 30, height: 30)
                        .background(Tone.strong.opacity(pen.isReady ? 1 : 0.28), in: Circle())
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .disabled(!pen.isReady)
                .accessibilityLabel(say("보내기"))
                .tip(say("보내기"), say("(↩), 줄바꿈 (⇧↩)"))
            }
        }
        .tellsRefusal(pen)
        .padding(.leading, 18)
        .padding(.trailing, 12)
        .padding(.vertical, 12)
    }

    private func send() {
        guard let line = pen.take() else { return }
        plop.send(line)
        sent(line)
    }
}
#endif
