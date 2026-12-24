import PlopDesign
import SwiftUI

/// 카드 아래의 단추들. 으뜸은 오른쪽 끝, 버금은 그 바로 왼쪽, 나머지는 왼쪽 끝에 글자만. 드물게 쓰는 것은 그 아래에 더 작게.
/// 한 줄에 다 들어가지 않으면 으뜸 줄을 위로 올려 두 줄로, 그것도 좁으면 하나씩 오른쪽에 쌓는다.
struct ActRow: View {
    enum Role { case main, near, side, tuck }

    struct Item: Identifiable {
        let id: String
        let label: String
        let role: Role
        /// 누를 수 있는 글쇠. Mac 의 맨 앞 카드에서만 이름 옆에 보인다.
        var key: String?
        let run: () -> Void
    }

    let items: [Item]
    var size: GlassButton.Size = .regular

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if items.contains(where: { $0.role != .tuck }) {
                ViewThatFits(in: .horizontal) {
                    line
                    if items.contains(where: { $0.role == .main || $0.role == .near }) { twoLines }
                    column
                }
            }
            let tucked = items.filter { $0.role == .tuck }
            if !tucked.isEmpty { FlowRow(gap: 14) { ForEach(tucked) { Quiet($0.label, action: $0.run) } } }
        }
    }

    private var line: some View {
        HStack(spacing: Space.small) {
            words
            Spacer(minLength: 0)
            GlassRow { plates(wide: false) }.fixedSize()
        }
    }

    private var twoLines: some View {
        VStack(alignment: .trailing, spacing: 6) {
            GlassRow { plates(wide: false) }.fixedSize()
            words
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }

    private var column: some View {
        VStack(alignment: .trailing, spacing: 6) {
            ForEach(items.filter { $0.role == .main } + items.filter { $0.role == .near }) { plate($0, wide: true) }
            words
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }

    @ViewBuilder private var words: some View {
        ForEach(items.filter { $0.role == .side }) { item in
            WordButton(item.label, step: pick(.sub, .plain), weight: .semibold, tone: CardInk.mute, number: item.key, action: item.run)
                // 손 닿는 자리는 넓게 두고, 줄의 높이는 옆 단추에 맞춘다
                .padding(.vertical, pick(0, -2))
                .padding(.trailing, 10)
        }
    }

    @ViewBuilder private func plates(wide: Bool) -> some View {
        ForEach(items.filter { $0.role == .near } + items.filter { $0.role == .main }) { plate($0, wide: wide) }
    }

    private func plate(_ item: Item, wide: Bool) -> some View {
        GlassButton(item.label, nil, item.role == .main ? .main : .plain, size: size, wide: wide, number: item.key, action: item.run)
    }
}

/// 글자만 있는 조용한 단추.
public struct WordButton: View {
    private let title: String
    private let icon: Icon?
    private let step: TypeStep
    private let weight: Font.Weight
    private let tone: Color
    private let number: String?
    private let action: () -> Void
    @Environment(\.thud) private var thud

    public init(
        _ title: String, _ icon: Icon? = nil, step: TypeStep = .row, weight: Font.Weight = .medium, tone: Color = Tone.muted,
        number: String? = nil, action: @escaping () -> Void
    ) {
        self.title = title
        self.icon = icon
        self.step = step
        self.weight = weight
        self.tone = tone
        self.number = number
        self.action = action
    }

    public var body: some View {
        Button { thud(); action() } label: {
            HStack(spacing: 5) {
                Text(title).type(step, weight).multilineTextAlignment(.leading)
                if let number { Text(number).type(.tag, .medium).opacity(0.55).accessibilityHidden(true) }
                if let icon { Glyph(icon, 10, .semibold) }
            }
            .frame(minHeight: Extent.touch)
            .contentShape(Rectangle())
        }
        .buttonStyle(WordStyle(tone: tone))
    }
}

private struct WordStyle: ButtonStyle {
    let tone: Color
    @State private var over = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(over ? Tone.strong : tone)
            .opacity(configuration.isPressed ? 0.5 : 1)
            .onHover { over = $0 }
    }
}
