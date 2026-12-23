import PlopDesign
import SwiftUI

/// 카드 아래의 단추들. 으뜸은 오른쪽 끝, 버금은 그 바로 왼쪽, 나머지는 왼쪽 끝에 글자만. 드물게 쓰는 것은 그 옆에 더 작게.
/// 한 줄에 다 들어가지 않으면 으뜸 줄을 위로 올려 두 줄로, 그것도 좁으면 하나씩 쌓는다.
struct ActRow: View {
    enum Role { case main, near, side, tuck }

    struct Item: Identifiable {
        let id: String
        let label: String
        let role: Role
        /// Mac 에서 마우스를 올리면 보이는 글쇠.
        var key: String?
        let run: () -> Void
    }

    let items: [Item]
    var size: GlassButton.Size = .regular

    var body: some View {
        ViewThatFits(in: .horizontal) {
            line
            if items.contains(where: { $0.role == .main || $0.role == .near }) { twoLines }
            column
        }
    }

    private var line: some View {
        HStack(spacing: Space.large) {
            words
            Spacer(minLength: Space.small)
            GlassRow { plates(wide: false) }.fixedSize()
        }
    }

    private var twoLines: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            GlassRow { plates(wide: true) }
            HStack(spacing: Space.large) { words }
        }
    }

    private var column: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            ForEach(items.filter { $0.role == .main } + items.filter { $0.role == .near }) { plate($0, wide: true) }
            words
        }
    }

    @ViewBuilder private var words: some View {
        ForEach(items.filter { $0.role == .side }) { item in
            WordButton(item.label, action: item.run).tip(item.label, item.key)
        }
        ForEach(items.filter { $0.role == .tuck }) { WordButton($0.label, step: .sub, action: $0.run) }
    }

    @ViewBuilder private func plates(wide: Bool) -> some View {
        ForEach(items.filter { $0.role == .near } + items.filter { $0.role == .main }) { plate($0, wide: wide) }
    }

    private func plate(_ item: Item, wide: Bool) -> some View {
        GlassButton(item.label, nil, item.role == .main ? .main : .plain, size: size, wide: wide, action: item.run).tip(item.label, item.key)
    }
}

/// 글자만 있는 조용한 단추.
public struct WordButton: View {
    private let title: String
    private let icon: Icon?
    private let step: TypeStep
    private let action: () -> Void

    public init(_ title: String, _ icon: Icon? = nil, step: TypeStep = .row, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.step = step
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            HStack(spacing: 5) {
                Text(title).type(step, .medium).multilineTextAlignment(.leading)
                if let icon { Glyph(icon, 10, .semibold) }
            }
            .frame(minHeight: Extent.touch)
            .contentShape(Rectangle())
        }
        .buttonStyle(WordStyle())
    }
}

private struct WordStyle: ButtonStyle {
    @State private var over = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(over ? Tone.strong : Tone.muted)
            .opacity(configuration.isPressed ? 0.5 : 1)
            .onHover { over = $0 }
    }
}

/// 카드 오른쪽 위의 X. 누르는 자리만 넓고, 줄의 높이는 글을 따른다.
struct CloseButton: View {
    private let label: String
    private let action: () -> Void

    init(_ label: String, action: @escaping () -> Void) {
        self.label = label
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            Glyph(.close, 11, .semibold).foregroundStyle(Tone.faint).frame(width: Extent.touch, height: Extent.touch).contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(label)
        .tip(label)
        .padding((20 - Extent.touch) / 2)
    }
}

/// 네모 판이나 줄을 통째로 누르는 단추. 누르는 동안만 옅어진다.
struct DimStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.label.opacity(configuration.isPressed ? 0.6 : 1) }
}
