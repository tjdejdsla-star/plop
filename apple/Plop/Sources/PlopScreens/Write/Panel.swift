import PlopDesign
import SwiftUI

/// 누른 단추 옆에 뜨는 작은 판. 줄을 누르면 닫히지 않고 다음 장으로 넘어갈 수 있다. 한 번 고르고 닫히는 것은 시스템의 `Menu` 를 쓴다.
struct Panel<Content: View>: View {
    private let title: String?
    private let back: (() -> Void)?
    private let content: Content

    init(_ title: String? = nil, back: (() -> Void)? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.back = back
        self.content = content()
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let title {
                    if let back {
                        Button(action: back) { head(title, .back) }.buttonStyle(.plain).accessibilityLabel(say("뒤로, \(title)"))
                    } else {
                        head(title).accessibilityAddTraits(.isHeader)
                    }
                }
                content
            }
            .padding(6)
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.never)
        .denseRows()
        .frame(width: 286)
    }

    private func head(_ title: String, _ icon: Icon? = nil) -> some View {
        HStack(spacing: Space.small) {
            if let icon { Glyph(icon, 12, .semibold).foregroundStyle(Tone.muted) }
            Text(title).type(.row, .semibold).foregroundStyle(Tone.strong)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 10)
        .frame(minHeight: Extent.touch + 4)
        .contentShape(Rectangle())
    }
}

/// 판 안의 줄 하나.
struct PanelRow: View {
    private let title: String
    private let icon: Icon?
    private let sub: String?
    private let note: String?
    private let chosen: Bool
    private let opens: Bool
    private let action: () -> Void

    init(
        _ title: String, _ icon: Icon? = nil, sub: String? = nil, note: String? = nil, chosen: Bool = false, opens: Bool = false,
        action: @escaping () -> Void
    ) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.note = note
        self.chosen = chosen
        self.opens = opens
        self.action = action
    }

    var body: some View {
        Row(title, sub: sub, note: note, opens: opens, action: action) {
            if let icon { RowIcon(icon) }
        } tail: {
            if chosen { Glyph(.check, 12, .semibold).foregroundStyle(Tone.strong) }
        }
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// 묶음 사이의 가는 선.
struct PanelLine: View {
    var body: some View { Hairline().padding(.horizontal, 10).padding(.vertical, 5) }
}
