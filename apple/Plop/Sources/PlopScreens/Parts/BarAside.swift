import PlopDesign
import SwiftUI

/// 아래 찾는 칸이 쓰는 칸으로 바뀐 동안 그 위에 놓는 한 줄: 무엇을 쓰는지와 그만두는 단추.
struct BarAside: View {
    private let title: String
    private let close: () -> Void

    init(_ title: String, close: @escaping () -> Void) { (self.title, self.close) = (title, close) }

    var body: some View {
        HStack(spacing: 0) {
            Text(title).type(.sub, .medium).foregroundStyle(Tone.faint)
            Spacer(minLength: Space.small)
            Button(action: close) {
                Glyph(.close, 13, .semibold).foregroundStyle(Tone.muted)
                    .frame(width: Extent.touch, height: Extent.touch)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("\(title) 닫기"))
        }
        .padding(.leading, 28)
        .padding(.trailing, 14)
        .frame(maxWidth: Extent.home)
        .frame(height: 30)
    }
}
