import SwiftUI

/// 켜고 끄는 줄. 줄 어디를 눌러도 바뀐다. `SwitchRow("알림 받기", $on, .bell)`
public struct SwitchRow: View {
    private let title: String
    private let sub: String?
    private let warning: String?
    private let icon: Icon?
    @Binding private var on: Bool

    /// `sub` 는 Mac 에서 마우스를 올려야 보이고, `warning` 은 늘 줄 아래에 보인다.
    public init(_ title: String, _ on: Binding<Bool>, _ icon: Icon? = nil, sub: String? = nil, warning: String? = nil) {
        self.title = title
        self.sub = sub
        self.warning = warning
        self.icon = icon
        _on = on
    }

    public var body: some View {
        Row(title, sub: warning ?? pick(nil, sub), action: { on.toggle() }) {
            if let icon { RowIcon(icon) }
        } tail: {
            KnobFace(on: on)
        }
        .hover(words: sub)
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
                    .fill(on ? pick(Tone.desk, Tone.inverse) : Color.white)
                    .shadow(color: .black.opacity(pick(0.18, 0.25)), radius: pick(1, 2), y: pick(0.5, 1))
                    .frame(width: height - room * 2, height: height - room * 2)
                    .padding(room)
            }
            .opacity(enabled ? 1 : 0.4)
            .animation(Move.small, value: on)
            .lively(on)
    }
}

/// 값을 고르는 줄. 아이폰은 줄 어디를 눌러도 시스템의 메뉴가 뜬다.
/// Mac 은 줄이 아니라 값이 눌린다. 고를 것이 몇 없으면 나란한 칸, 많거나 자리가 모자라면 값과 꺾쇠다.
/// `ValueRow("언어", $language, [Choice(.ko, "한국어"), Choice(.en, "English")])`
public struct ValueRow<Value: Hashable>: View {
    private let title: String
    private let sub: String?
    private let icon: Icon?
    private let choices: [Choice<Value>]
    private let look: ValueLook
    @Binding private var chosen: Value

    public init(
        _ title: String, _ chosen: Binding<Value>, _ choices: [Choice<Value>], _ icon: Icon? = nil, sub: String? = nil, look: ValueLook = .plain
    ) {
        self.title = title
        self.sub = sub
        self.icon = icon
        self.choices = choices
        self.look = look
        _chosen = chosen
    }

    #if os(macOS)
    public var body: some View {
        Group {
            if isSpread {
                ViewThatFits(in: .horizontal) {
                    row { Chooser($chosen, choices, .track).fixedSize().accessibilityElement(children: .contain).accessibilityLabel(title) }
                    row { menu }
                }
            } else {
                row { menu }
            }
        }
        .help(sub ?? "")
        .accessibilityHint(sub ?? "")
    }

    private var menu: some View { ChoiceMenu(title, $chosen, choices, isStrong: look == .strong, isRepeated: look == .again) }

    private var isSpread: Bool { look == .plain && choices.count < 5 && choices.allSatisfy { $0.sub == nil && $0.icon == nil } }
    #else
    public var body: some View {
        let now = choices.first { $0.value == chosen }
        Menu {
            ChoiceLines(chosen, choices) { if look == .again || $0 != chosen { chosen = $0 } }
        } label: {
            row { ChoiceWord(now?.title ?? "", now?.icon, isStrong: look == .strong) }
        }
        .menuIndicator(.hidden)
        .buttonStyle(.plain)
        .feel(chosen)
        .accessibilityLabel(title)
        .accessibilityValue(now?.title ?? "")
        .accessibilityHint(sub ?? "")
    }
    #endif

    private func row<Tail: View>(@ViewBuilder _ tail: () -> Tail) -> some View {
        Row(title, sub: pick(nil, sub), action: nil) {
            if let icon { RowIcon(icon) }
        } tail: { tail() }
    }
}

/// 값의 꼴. menu 는 고를 것이 적어도 Mac 에서 메뉴로, strong 은 거기에 처음 값과 달라 굵게, again 은 고른 것을 또 골라도 듣는다.
public enum ValueLook: Sendable { case plain, menu, strong, again }

private extension View {
    /// 줄의 풀이말. Mac 은 줄을 한 줄로 두고 손을 올리면 보인다.
    @ViewBuilder func hover(words: String?) -> some View {
        #if os(macOS)
        help(words ?? "").accessibilityHint(words ?? "")
        #else
        self
        #endif
    }
}
