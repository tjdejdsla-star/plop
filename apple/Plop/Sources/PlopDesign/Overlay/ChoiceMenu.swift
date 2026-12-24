import SwiftUI

/// 값 하나를 고르는 시스템 메뉴의 줄들. 고른 줄에 체크가 붙는다.
///
///     Menu { ChoiceLines(level, choices) { set($0) } } label: { … }
public struct ChoiceLines<Value: Hashable>: View {
    private let chosen: Value
    private let choices: [Choice<Value>]
    private let choose: (Value) -> Void

    public init(_ chosen: Value, _ choices: [Choice<Value>], choose: @escaping (Value) -> Void) {
        self.chosen = chosen
        self.choices = choices
        self.choose = choose
    }

    public var body: some View {
        ForEach(choices) { one in
            Button { choose(one.value) } label: {
                if one.value == chosen {
                    Label(one.title, systemImage: Icon.check.rawValue)
                } else if let icon = one.icon {
                    Label { Text(one.title) } icon: { icon.drawn }
                } else {
                    Text(one.title)
                }
                if let sub = one.sub { Text(sub) }
            }
        }
    }
}

/// 값과 꺾쇠. 누르면 시스템의 메뉴가 뜬다. 줄 안에서 값만 눌리는 자리에 쓴다.
/// strong 은 처음 값과 다른 것, isRepeated 는 고른 것을 또 골라도 부른다(소리 다시 듣기).
public struct ChoiceMenu<Value: Hashable>: View {
    private let words: String
    private let choices: [Choice<Value>]
    private let isStrong: Bool
    private let isRepeated: Bool
    @Binding private var chosen: Value

    public init(_ words: String, _ chosen: Binding<Value>, _ choices: [Choice<Value>], isStrong: Bool = false, isRepeated: Bool = false) {
        self.words = words
        self.choices = choices
        self.isStrong = isStrong
        self.isRepeated = isRepeated
        _chosen = chosen
    }

    public var body: some View {
        let now = choices.first { $0.value == chosen }
        Menu {
            ChoiceLines(chosen, choices) { if isRepeated || $0 != chosen { chosen = $0 } }
        } label: {
            ChoiceWord(now?.title ?? "", now?.icon, isStrong: isStrong).frame(minHeight: pick(28, 44)).contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(words)
        .accessibilityValue(now?.title ?? "")
    }
}

/// 고른 값을 적은 글. 옆의 꺾쇠가 고를 수 있다고 알린다.
struct ChoiceWord: View {
    private let words: String
    private let icon: Icon?
    private let isStrong: Bool
    @Environment(\.dynamicTypeSize) private var size

    init(_ words: String, _ icon: Icon? = nil, isStrong: Bool = false) {
        self.words = words
        self.icon = icon
        self.isStrong = isStrong
    }

    var body: some View {
        HStack(spacing: 5) {
            if let icon { Glyph(icon, 11).padding(.trailing, -1) }
            // 아주 큰 글씨에서는 한 줄에 다 못 들어가 잘린다
            Text(words).type(pick(.sub, .value), isStrong ? .semibold : .regular)
                .lineLimit(size.isAccessibilitySize ? 3 : 1).multilineTextAlignment(.trailing)
            Glyph(pick(.down, .choose), pick(9, 10), .semibold).foregroundStyle(Tone.faint)
        }
        .foregroundStyle(isStrong ? Tone.strong : Tone.muted)
    }
}

private extension Icon {
    /// 시스템의 메뉴는 화면에 그리는 것을 받지 않는다. 직접 그린 것은 그림 한 장으로 구워 준다.
    var drawn: Image {
        guard let vector = vector(filled: false) else { return Image(systemName: rawValue) }
        let baker = ImageRenderer(content: VectorMark(vector: vector, side: 13, weight: .regular).foregroundStyle(.black))
        baker.scale = 3
        guard let sheet = baker.cgImage else { return Image(systemName: "bolt.shield") }
        return Image(decorative: sheet, scale: 3).renderingMode(.template)
    }
}
