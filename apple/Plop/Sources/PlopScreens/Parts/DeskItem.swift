#if os(macOS)
import PlopDesign
import SwiftUI

/// Mac 의 목록 한 줄: 이름과 그 아래 한 줄, 오른쪽에 표시나 스위치.
struct DeskItem<Tail: View>: View {
    private let title: String
    private let sub: String?
    private let chosen: Bool
    private let isDim: Bool
    private let action: () -> Void
    private let tail: Tail
    @State private var over = false

    init(
        _ title: String, sub: String? = nil, chosen: Bool, isDim: Bool = false, action: @escaping () -> Void,
        @ViewBuilder tail: () -> Tail = { EmptyView() }
    ) {
        self.title = title
        self.sub = sub.flatMap { $0.isEmpty ? nil : $0 }
        self.chosen = chosen
        self.isDim = isDim
        self.action = action
        self.tail = tail()
    }

    var body: some View {
        HStack(spacing: 8) {
            // 스위치가 저마다 눌리게, 줄 전체가 아니라 글만 단추다
            Button(action: action) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).type(14, .semibold).foregroundStyle(Tone.text).lineLimit(1)
                    if let sub { Text(sub).type(13).foregroundStyle(Tone.faint).lineLimit(1) }
                }
                .frame(maxWidth: .infinity, minHeight: sub == nil ? 44 : 55, alignment: .leading)
                .opacity(isDim ? 0.55 : 1)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(chosen ? .isSelected : [])
            tail
        }
        .padding(.horizontal, 12)
        .background(chosen ? Tone.chosen : over ? Tone.hover : .clear, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .contentShape(Rectangle())
        // 오른쪽 끝의 점이나 핀을 눌러도 이 줄이다. 스위치는 제 누르기를 먼저 받는다
        .onTapGesture(perform: action)
        .onHover { over = $0 }
    }
}

/// 목록 끝의 작은 줄: 더 찾기, 보관한 것 펴기.
struct DeskOption: View {
    private let words: String
    private let icon: Icon
    private let count: Int
    private let isOpen: Bool
    private let action: () -> Void

    /// `count` 가 있으면 펴고 접는 줄이다.
    init(_ words: String, _ icon: Icon, count: Int = 0, isOpen: Bool = false, action: @escaping () -> Void) {
        self.words = words
        self.icon = icon
        self.count = count
        self.isOpen = isOpen
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 11) {
                Glyph(icon, 13).foregroundStyle(Tone.muted).frame(width: 16)
                Text(words).type(13.5)
                Spacer(minLength: 0)
                if count > 0 {
                    Text("\(count)").type(12).foregroundStyle(Tone.faint)
                    Glyph(.down, 10, .medium).foregroundStyle(Tone.faint).rotationEffect(.degrees(isOpen ? 180 : 0))
                }
            }
            .padding(.horizontal, 12)
            .frame(height: 38)
        }
        .buttonStyle(DeskStyle(radius: 12, ink: Tone.text))
        .accessibilityValue(count == 0 ? "" : isOpen ? say("펼침") : say("접힘"))
    }
}

/// 목록이 비었거나 불러오지 못했을 때의 한 줄.
struct DeskNone: View {
    private let words: String
    private let again: (() -> Void)?

    init(_ words: String, again: (() -> Void)? = nil) {
        self.words = words
        self.again = again
    }

    var body: some View {
        HStack(spacing: 10) {
            Text(words).type(14).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
            if let again { DeskPill(say("다시"), action: again) }
        }
        .padding(.horizontal, 12)
        .padding(.top, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

public extension EnvironmentValues {
    /// 돌아갈 데를 남기지 않고 오른쪽을 채운다. 목록이 처음 펴졌을 때와 보던 것이 지워졌을 때.
    @Entry var lands: Go?
}

extension View {
    /// 처음에는 첫 줄을 고르고, 보던 것이 목록에서 빠지면 그 자리에 온 줄을 고른다.
    /// 목록이 여러 자료로 되어 있으면 다 온 뒤(`when`)에 고른다. 먼저 온 자료의 줄이 골라지지 않게.
    func picks(among rows: [Place], when isReady: Bool = true) -> some View { modifier(Picking(rows: isReady ? rows : [])) }
}

private struct Picking: ViewModifier {
    let rows: [Place]
    @Environment(\.here) private var here
    @Environment(\.lands) private var lands

    func body(content: Content) -> some View {
        content.onChange(of: rows, initial: true) { old, new in
            guard let lands, !new.isEmpty else { return }
            guard let here else { return lands(new[0]) }
            if !new.contains(here), let at = old.firstIndex(of: here) { lands(new[min(at, new.count - 1)]) }
        }
    }
}
#endif
