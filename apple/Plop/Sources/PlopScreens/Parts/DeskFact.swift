#if os(macOS)
import PlopDesign
import SwiftUI

// `DeskRows` 안에 놓이는 줄들.

/// 이름은 왼쪽, 값이나 단추는 오른쪽 끝.
struct DeskFact<Tail: View>: View {
    private let name: String
    private let note: String?
    private let tail: Tail

    init(_ name: String, note: String? = nil, @ViewBuilder tail: () -> Tail) {
        self.name = name
        self.note = note
        self.tail = tail()
    }

    var body: some View {
        HStack(spacing: 10) {
            Text(name).type(14, .medium).lineLimit(1)
            if let note { Text(note).type(13).foregroundStyle(Tone.faint).lineLimit(1) }
            Spacer(minLength: 12)
            tail.foregroundStyle(Tone.muted)
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 46)
    }
}

extension DeskFact where Tail == Text {
    init(_ name: String, _ value: String) { self.init(name) { Text(value) } }
}

/// 누르면 열리는 줄.
struct DeskGo<Label: View>: View {
    private let icon: Icon
    private let action: () -> Void
    private let label: Label

    init(_ icon: Icon = .next, action: @escaping () -> Void, @ViewBuilder label: () -> Label) {
        self.icon = icon
        self.action = action
        self.label = label()
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 10) {
                label.frame(maxWidth: .infinity, alignment: .leading)
                Glyph(icon, 11, .medium).foregroundStyle(Tone.faint)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .frame(minHeight: 46)
        }
        .buttonStyle(DeskStyle(radius: 0, ink: Tone.text))
    }
}

/// 읽는 글 한 덩이. 이름이 있으면 왼쪽에 옅게.
struct DeskTell: View {
    private let name: String?
    private let text: String

    init(_ text: String) {
        name = nil
        self.text = text
    }

    init(_ name: String, _ text: String) {
        self.name = name
        self.text = text
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            if let name { Text(name).type(13).foregroundStyle(Tone.muted).frame(minWidth: 82, alignment: .leading) }
            Text(text).lineSpacing(5).fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 13)
    }
}

/// 원본 주소를 여는 줄.
struct DeskSource: View {
    let url: URL
    let name: String?
    var opened: () -> Void = {}
    @Environment(\.openURL) private var open

    var body: some View {
        DeskGo(.open) {
            open(url)
            opened()
        } label: {
            HStack {
                Text(say("원본")).type(14, .medium)
                Spacer()
                Text(name ?? (url.host() ?? "").replacing("www.", with: "")).foregroundStyle(Tone.muted).lineLimit(1)
            }
        }
        .help(url.absoluteString)
    }
}

/// 켜고 끄는 줄.
struct DeskSwitch: View {
    private let name: String
    private let note: String?
    @Binding private var on: Bool

    init(_ name: String, _ on: Binding<Bool>, note: String? = nil) {
        self.name = name
        self.note = note
        _on = on
    }

    var body: some View { DeskFact(name, note: note) { Knob(name, $on) } }
}

/// 값을 메뉴에서 고르는 줄.
struct DeskChoice<Value: Hashable & Sendable>: View {
    private let name: String
    private let note: String?
    @Binding private var value: Value
    private let all: [Choice<Value>]

    init(_ name: String, note: String? = nil, _ value: Binding<Value>, _ all: [Choice<Value>]) {
        self.name = name
        self.note = note
        _value = value
        self.all = all
    }

    var body: some View { DeskFact(name, note: note) { DeskValue(name, $value, all) } }
}

/// 줄의 오른쪽에서 메뉴로 고르는 값.
struct DeskValue<Value: Hashable & Sendable>: View {
    private let name: String
    @Binding private var value: Value
    private let all: [Choice<Value>]

    init(_ name: String, _ value: Binding<Value>, _ all: [Choice<Value>]) {
        self.name = name
        _value = value
        self.all = all
    }

    var body: some View {
        DeskMenu(name) { [all.map { one in MenuItem(one.title, chosen: one.id == value) { value = one.id } }] } face: {
            HStack(spacing: 8) {
                Text(all.first { $0.id == value }?.title ?? "").type(14).lineLimit(1)
                Glyph(.down, 10, .medium)
            }
            .padding(.horizontal, 6)
            .frame(height: 28)
        }
        .fixedSize()
        .padding(.trailing, -6)
    }
}

/// 둘에서 여섯 가지 가운데 하나.
struct DeskPicks<Value: Hashable & Sendable>: View {
    @Binding private var value: Value
    private let all: [Choice<Value>]
    private let isWide: Bool

    init(_ value: Binding<Value>, _ all: [Choice<Value>], isWide: Bool = false) {
        _value = value
        self.all = all
        self.isWide = isWide
    }

    var body: some View {
        HStack(spacing: 0) {
            ForEach(all) { one in
                let isOn = one.id == value
                Button { value = one.id } label: {
                    Text(one.title).type(12.5, isOn ? .semibold : .regular).lineLimit(1)
                        .foregroundStyle(isOn ? Tone.strong : Tone.muted)
                        .padding(.horizontal, isWide ? 0 : 11)
                        .frame(maxWidth: isWide ? .infinity : nil)
                        .frame(height: 28)
                        .background(isOn ? Tone.card : .clear, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                        .shadow(color: .black.opacity(isOn ? 0.08 : 0), radius: 1.5, y: 0.5)
                        .contentShape(Rectangle())
                }
                .buttonStyle(DimStyle())
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
        }
        .padding(2)
        .background(Tone.chosen, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}
#endif
