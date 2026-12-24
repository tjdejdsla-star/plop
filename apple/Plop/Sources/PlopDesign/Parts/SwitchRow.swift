import SwiftUI

/// 켜고 끄는 줄. 줄 어디를 눌러도 바뀐다. `SwitchRow("알림 받기", $on, .bell)`
public struct SwitchRow: View {
    private let title: String
    private let sub: String?
    private let icon: Icon?
    @Binding private var on: Bool

    public init(_ title: String, _ on: Binding<Bool>, _ icon: Icon? = nil, sub: String? = nil) {
        self.title = title
        self.sub = sub
        self.icon = icon
        _on = on
    }

    public var body: some View {
        Row(title, sub: sub, action: { on.toggle() }) {
            if let icon { RowIcon(icon) }
        } tail: {
            KnobFace(on: on)
        }
        .feel(on)
        .accessibilityRepresentation { Toggle(title, isOn: $on) }
    }
}

/// 스위치만. words 는 화면 읽기에 쓰인다.
public struct Knob: View {
    private let words: String
    @Binding private var on: Bool

    public init(_ words: String, _ on: Binding<Bool>) {
        self.words = words
        _on = on
    }

    public var body: some View {
        Button { on.toggle() } label: { KnobFace(on: on) }
            .buttonStyle(.plain)
            .feel(on)
            .accessibilityRepresentation { Toggle(words, isOn: $on) }
    }
}

struct KnobFace: View {
    let on: Bool
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        let height: CGFloat = pick(20, 28), width: CGFloat = pick(36, 46), room: CGFloat = pick(2, 3)
        Capsule()
            .fill(on ? pick(Tone.text, Tone.strong) : Tone.deep)
            .frame(width: width, height: height)
            .overlay(alignment: on ? .trailing : .leading) {
                Circle()
                    .fill(on ? Tone.inverse : Color.white)
                    .shadow(color: .black.opacity(0.25), radius: pick(1, 2), y: pick(0.5, 1))
                    .frame(width: height - room * 2, height: height - room * 2)
                    .padding(room)
            }
            .opacity(enabled ? 1 : 0.4)
            .animation(Move.small, value: on)
            .lively(on)
    }
}

/// 값을 고르는 줄. 누르면 바로 옆에 작은 메뉴가 뜬다. 바깥 어딘가에 `popups()` 가 있어야 한다.
/// `ValueRow("언어", $language, [Choice(.ko, "한국어"), Choice(.en, "English")])`
public struct ValueRow<Value: Hashable>: View {
    private let title: String
    private let sub: String?
    private let icon: Icon?
    private let choices: [Choice<Value>]
    @Binding private var chosen: Value
    @State private var open = false
    @Environment(\.dynamicTypeSize) private var size

    public init(_ title: String, _ chosen: Binding<Value>, _ choices: [Choice<Value>], _ icon: Icon? = nil, sub: String? = nil) {
        self.title = title
        self.sub = sub
        self.icon = icon
        self.choices = choices
        _chosen = chosen
    }

    public var body: some View {
        Row(title, sub: sub, action: { open.toggle() }) {
            if let icon { RowIcon(icon) }
        } tail: {
            HStack(spacing: 5) {
                // 아주 큰 글씨에서는 한 줄에 다 못 들어가 잘린다
                Text(current).type(pick(.sub, .value)).foregroundStyle(open ? Tone.strong : pick(Tone.faint, Tone.muted))
                    .lineLimit(size.isAccessibilitySize ? 3 : 1).multilineTextAlignment(.trailing)
                Glyph(.choose, pick(9, 10), .semibold).foregroundStyle(pick(Tone.trace, Tone.faint))
            }
            .popup($open) {
                MenuList(choices.map { choice in
                    MenuItem(choice.title, choice.icon, sub: choice.sub, chosen: choice.value == chosen) { chosen = choice.value }
                })
            }
        }
        .feel(chosen)
        .accessibilityValue(current)
    }

    private var current: String { choices.first { $0.value == chosen }?.title ?? "" }
}
