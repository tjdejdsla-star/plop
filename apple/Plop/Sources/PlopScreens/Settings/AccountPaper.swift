import PlopDesign
import SwiftUI

/// 계정을 더하는 쪽의 틀. Mac 에서는 상자 없이 종이에 줄만 늘어놓고, 뒤로 단추는 굴려도 위에 남는다. 아이폰은 여느 설정 쪽과 같다.
struct AccountPaper<Content: View>: View {
    private let title: String
    private let lead: String?
    private let content: Content
    @Environment(\.settingBack) private var back
    @Environment(\.leave) private var leave
    @State private var isLow = false

    init(_ title: String, lead: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.lead = lead
        self.content = content()
    }

    #if os(macOS)
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(title).type(.page, .bold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
                    if let lead { Text(lead).type(.value).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true) }
                }
                .paperSide()
                .padding(.top, PaperSpot.bar + 6)
                content
            }
            .frame(maxWidth: 720, alignment: .leading)
            .padding(.leading, 12)
            .padding(.bottom, 40)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollIndicators(.hidden)
        .onScrollGeometryChange(for: Bool.self, of: { $0.contentOffset.y + $0.contentInsets.top > 40 }) { isLow = $1 }
        .overlay(alignment: .top) { bar }
        .background(Tone.paper)
    }

    private var bar: some View {
        ZStack {
            HStack(spacing: 0) {
                if let leave {
                    Button { leave() } label: {
                        HStack(spacing: 5) {
                            Glyph(.back, 13, .medium)
                            Text(back).type(.sub, .medium).lineLimit(1)
                        }
                        .foregroundStyle(Tone.muted)
                        .padding(.horizontal, 5)
                        .frame(minWidth: 30, minHeight: 30)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(DimStyle())
                    .keyboardShortcut("[", modifiers: .command)
                }
                Spacer(minLength: 0)
            }
            Text(title).type(.body, .semibold).foregroundStyle(Tone.strong).lineLimit(1).padding(.horizontal, 96)
                .opacity(isLow ? 1 : 0).accessibilityHidden(true).allowsHitTesting(false)
        }
        .padding(.horizontal, Space.small)
        .frame(height: PaperSpot.bar)
        .background {
            ZStack(alignment: .bottom) {
                Rectangle().fill(.ultraThinMaterial)
                Rectangle().fill(Tone.paper.opacity(0.82))
                Hairline()
            }
            .opacity(isLow ? 1 : 0)
        }
        .animation(.easeOut(duration: 0.2), value: isLow)
    }
    #else
    var body: some View { SettingPage(title, lead: lead) { content } }
    #endif
}

/// 이 종이 위의 묶음. 이름은 작은 회색 글이고 줄 사이의 선은 글이 시작하는 자리에서 오른쪽 끝까지 간다.
struct PaperGroup<Content: View>: View {
    private let title: String?
    private let lead: CGFloat
    private let content: Content

    /// `lead` 는 선이 시작하는 자리.
    init(_ title: String? = nil, lead: CGFloat = Space.row, @ViewBuilder content: () -> Content) {
        self.title = title
        self.lead = lead
        self.content = content()
    }

    #if os(macOS)
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let title { PaperHead(title) } else { Color.clear.frame(height: 16) }
            Group(subviews: content) { rows in
                ForEach(rows) { row in
                    row.overlay(alignment: .top) { if row.id != rows.first?.id { Tone.rule.frame(height: 0.5).padding(.leading, lead) } }
                }
            }
            .padding(.leading, PaperSpot.side - Space.row)
        }
    }
    #else
    var body: some View { SettingGroup(title) { content } }
    #endif
}

struct PaperHead: View {
    private let title: String

    init(_ title: String) { self.title = title }

    #if os(macOS)
    var body: some View {
        Text(title).type(12, .semibold).foregroundStyle(Tone.faint).accessibilityAddTraits(.isHeader)
            .frame(minHeight: 18)
            .paperSide()
            .padding(.top, 28)
            .padding(.bottom, 10)
    }
    #else
    var body: some View { SettingHead(title) }
    #endif
}

private enum PaperSpot {
    static let bar: CGFloat = 52
    static let side: CGFloat = 20
}

extension View {
    /// 종이의 양옆. 아이폰은 쪽이 이미 비운다.
    func paperSide() -> some View { padding(.horizontal, isMac ? PaperSpot.side : 0) }
}
