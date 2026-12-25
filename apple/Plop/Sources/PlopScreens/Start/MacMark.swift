#if os(iOS)
import PlopDesign
import SwiftUI

/// 어느 컴퓨터인지 이름으로 짐작해 그린다. 맥북은 뚜껑이 한 번 열린다.
struct MacMark: View {
    let name: String
    /// 컴퓨터가 스스로 밝힌 갈래("book-pro"). 있으면 이름보다 먼저 믿는다.
    var family: String?
    var width: CGFloat = 82

    private static let families = ["book-pro": "macbookpro", "book-air": "macbookair", "air": "macbookair", "pro": "macpro", "imac": "imac"]

    var body: some View {
        let name = family.map { Self.families[$0] ?? "mac\($0)" } ?? name
        Group {
            if let build = Notebook.Build(name) {
                Notebook(build: build, width: width)
            } else {
                Image(systemName: Icon.computer(name).rawValue)
                    .resizable().scaledToFit().symbolRenderingMode(.hierarchical)
                    .frame(width: width * 0.92, height: width * 0.69)
                    .accessibilityElement().accessibilityLabel("Mac")
            }
        }
        .foregroundStyle(Tone.strong)
        .frame(width: width, height: width * 0.74)
        .id(name)
    }
}

/// 앞에서 본 맥북. 값은 모두 너비에 대한 비율이다.
private struct Notebook: View {
    enum Build {
        case plain, air, pro

        /// 맥북이 아니면 nil.
        init?(_ name: String) {
            let name = name.lowercased().filter { $0.isLetter || $0.isNumber }
            if name.contains("macbookpro") || name.contains("맥북프로") { self = .pro } else if name.contains("macbookair") || name.contains("맥북에어") { self = .air } else if
                name.contains("macbook") || name.contains("맥북")
            { self = .plain } else { return nil }
        }

        var lid: CGSize { self == .air ? CGSize(width: 0.84, height: 0.53) : CGSize(width: 0.86, height: 0.56) }
        var edge: CGFloat { self == .pro ? 0.044 : 0.036 }
        var base: CGFloat { self == .air ? 0.041 : 0.061 }
    }

    let build: Build
    let width: CGFloat
    @State private var hasOpened = false
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.colorScheme) private var light

    var body: some View {
        VStack(spacing: 0) {
            lid.rotation3DEffect(.degrees(isOpen ? 0 : -90), axis: (1, 0, 0), anchor: .bottom, perspective: 0.16).zIndex(1)
            base
        }
        .frame(width: width, height: width * 0.66, alignment: .bottom)
        .accessibilityElement()
        .accessibilityLabel("MacBook")
        .accessibilityValue(isOpen ? say("열림") : say("닫힘"))
        .task {
            guard !calm else { return }
            try? await Task.sleep(for: .milliseconds(180))
            if !Task.isCancelled { withAnimation(.timingCurve(0.22, 0.66, 0.19, 1, duration: 0.76)) { hasOpened = true } }
        }
    }

    private var isOpen: Bool { hasOpened || calm }

    private var lid: some View {
        let frame = RoundedRectangle(cornerRadius: width * 0.055, style: .continuous)
        let glow: [Color] = light == .dark ? [Color(white: 0.42), Color(white: 0.21)] : [Color(white: 0.89), Color(white: 0.7)]
        return frame.fill(Tone.strong)
            .overlay { frame.inset(by: width * build.edge).fill(LinearGradient(colors: glow, startPoint: .topLeading, endPoint: .bottomTrailing)) }
            .overlay(alignment: .top) { if build == .pro { hanging(width * 0.019).fill(Tone.strong).frame(width: width * 0.133, height: width * 0.075) } }
            .frame(width: width * build.lid.width, height: width * build.lid.height)
    }

    private var base: some View {
        hanging(width * 0.067, top: 0.5).fill(Tone.strong)
            .frame(width: width, height: max(width * build.base, 1.6))
            .overlay(alignment: .top) { Capsule().fill(Tone.page.opacity(0.64)).frame(width: width * 0.16, height: width * 0.018) }
            // 닫혀 있을 때 위에 얹힌 뚜껑의 옆모습
            .overlay(alignment: .top) {
                Capsule().fill(Tone.strong).frame(width: width * 0.88, height: width * 0.026).offset(y: width * -0.028).opacity(isOpen ? 0 : 1)
            }
    }

    /// 아래 두 모서리만 둥근 조각.
    private func hanging(_ bottom: CGFloat, top: CGFloat = 0) -> UnevenRoundedRectangle {
        UnevenRoundedRectangle(topLeadingRadius: top, bottomLeadingRadius: bottom, bottomTrailingRadius: bottom, topTrailingRadius: top)
    }
}
#endif
