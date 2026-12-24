#if os(iOS)
import PlopDesign
import SwiftUI

/// 잇기와 첫 실행의 한 장. 가운데 줄에 놓고, 글이 커져 넘치면 구른다.
struct JoinPage<Content: View>: View {
    /// 잇는 두 장에는 맨 위에 앱의 이름이 있다.
    var isNamed = false
    @ViewBuilder let content: Content

    var body: some View {
        GeometryReader { room in
            ScrollView {
                VStack(spacing: 0) {
                    if isNamed { BrandMark().foregroundStyle(Tone.strong).padding(.top, 22) }
                    content
                }
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 410, minHeight: min(room.size.height, 824))
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 24)
                    .frame(maxWidth: .infinity, minHeight: room.size.height)
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .type(.row)
        .environment(\.isUntracked, true)
        .foregroundStyle(Tone.strong)
        .background(Tone.page.ignoresSafeArea())
    }
}

/// 이 화면들의 으뜸 단추. 설정의 큰 단추보다 조금 낮다.
struct StartButton: View {
    private let title: String
    private let icon: Icon?
    private let action: () -> Void
    @State private var taps = 0
    @Environment(\.isEnabled) private var enabled

    init(_ title: String, _ icon: Icon? = nil, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.action = action
    }

    var body: some View {
        Button {
            taps += 1
            action()
        } label: {
            HStack(spacing: 8) {
                if let icon { Glyph(icon, 16, .semibold).accessibilityHidden(true) }
                Text(title).type(.row, .semibold).fixedSize(horizontal: false, vertical: true)
            }
            .foregroundStyle(Tone.inverse)
            .padding(.horizontal, 14).padding(.vertical, 10)
            .frame(maxWidth: .infinity, minHeight: 54)
            .contentShape(Capsule())
            .glass(Capsule(), tint: Tone.strong, interactive: true)
        }
        .buttonStyle(.plain)
        .opacity(enabled ? 1 : 0.35)
        .feel(taps)
    }
}

/// 유리 없는 글 단추.
struct StartWord: View {
    let title: String
    var weight = Font.Weight.regular
    var height: CGFloat = 48
    var tone = Tone.faint
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title).type(.row, weight).foregroundStyle(tone).frame(maxWidth: .infinity, minHeight: height).contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
    }
}

/// 어느 컴퓨터인지 이름으로 짐작해 그린다.
struct MacMark: View {
    let name: String
    var width: CGFloat = 82

    var body: some View {
        Glyph(icon, width * 0.71, .light).foregroundStyle(Tone.strong).frame(width: width, height: width * 0.74).accessibilityHidden(true)
    }

    private var icon: Icon {
        let icon = Icon.computer(name)
        return icon == .notebook ? .laptop : icon
    }
}
#endif
