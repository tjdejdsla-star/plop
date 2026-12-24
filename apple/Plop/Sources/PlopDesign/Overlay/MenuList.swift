import SwiftUI

/// 작은 메뉴의 한 줄.
public struct MenuItem: Identifiable {
    public let id = UUID()
    let title: String
    let icon: Icon?
    let sub: String?
    let keys: String?
    let chosen: Bool
    let again: String?
    let isDanger: Bool
    let under: [[MenuItem]]
    let action: () -> Void

    /// again 은 되돌릴 수 없는 일에만. 누르면 그 줄이 물음으로 바뀌어 한 번 더 묻는다.
    /// isDanger 는 지우는 일. 시스템의 메뉴가 그 색으로 그린다.
    public init(
        _ title: String, _ icon: Icon? = nil, sub: String? = nil, keys: String? = nil, chosen: Bool = false,
        again: String? = nil, isDanger: Bool = false, action: @escaping () -> Void
    ) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.keys = keys
        self.chosen = chosen
        self.again = again
        self.isDanger = isDanger
        self.action = action
        under = []
    }

    /// 한 겹 더 들어가서 고르는 줄.
    public init(_ title: String, _ icon: Icon? = nil, sub: String? = nil, under: [[MenuItem]]) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.under = under.filter { !$0.isEmpty }
        (keys, again, chosen, isDanger, action) = (nil, nil, false, false, {})
    }
}

/// 작은 메뉴. `popup` 안에 넣는다. Mac 에서는 위아래 화살표와 돌아옴 글쇠로도 고른다.
public struct MenuList: View {
    private let groups: [[MenuItem]]
    @State private var over: MenuItem.ID?
    @State private var asking: MenuItem.ID?
    /// 그 자리에서 펼친 줄.
    @State private var opened: MenuItem.ID?
    @FocusState private var focused: Bool
    @Environment(\.closePopup) private var close

    /// 묶음마다 사이에 가는 선이 들어간다.
    public init(_ groups: [MenuItem]...) { self.init(groups) }
    public init(_ groups: [[MenuItem]]) { self.groups = groups.filter { !$0.isEmpty } }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(groups.indices, id: \.self) { index in
                    if index > 0 { Hairline().padding(.horizontal, 12).padding(.vertical, 5) }
                    ForEach(laid(groups[index])) { line($0).padding(.leading, isUnder($0) ? 14 : 0) }
                }
            }
            .padding(pick(6, 8))
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.never)
        .frame(minWidth: pick(190, 230), maxWidth: pick(320, 340))
        .fixedSize(horizontal: true, vertical: false)
        .focusable(isMac)
        .focusEffectDisabled()
        .focused($focused)
        .onKeyPress(.downArrow) { step(1) }
        .onKeyPress(.upArrow) { step(-1) }
        .onKeyPress(.return) { choose() }
        .onAppear { focused = isMac }
    }

    @ViewBuilder private func line(_ item: MenuItem) -> some View {
        if asking == item.id, let again = item.again {
            Confirm(again, yes: item.title) {
                run(item)
            } no: {
                withAnimation(Move.small) { asking = nil }
            }
            .padding(.leading, 10)
        } else {
            Button { press(item) } label: { MenuFace(item: item, icons: hasIcons, over: over == item.id) }
                .buttonStyle(.plain)
                .onHover { if $0 { over = item.id } else if over == item.id { over = nil } }
                .accessibilityAddTraits(item.chosen ? .isSelected : [])
        }
    }

    private var items: [MenuItem] { groups.flatMap(laid) }

    private func laid(_ group: [MenuItem]) -> [MenuItem] { group.flatMap { $0.id == opened ? [$0] + $0.under.flatMap(\.self) : [$0] } }
    private func isUnder(_ item: MenuItem) -> Bool { groups.joined().contains { $0.id == opened && $0.under.joined().contains { $0.id == item.id } } }
    private var hasIcons: Bool { items.contains { $0.icon != nil } }

    private func press(_ item: MenuItem) {
        if !item.under.isEmpty {
            withAnimation(Move.small) { opened = opened == item.id ? nil : item.id }
        } else if item.again == nil {
            run(item)
        } else {
            withAnimation(Move.small) { asking = item.id }
        }
    }

    private func run(_ item: MenuItem) {
        close()
        item.action()
    }

    private func step(_ by: Int) -> KeyPress.Result {
        let all = items
        guard !all.isEmpty else { return .ignored }
        let now = all.firstIndex { $0.id == over } ?? (by > 0 ? -1 : all.count)
        over = all[(now + by + all.count) % all.count].id
        return .handled
    }

    private func choose() -> KeyPress.Result {
        guard let item = items.first(where: { $0.id == over }) else { return .ignored }
        press(item)
        return .handled
    }
}

private struct MenuFace: View {
    let item: MenuItem
    let icons: Bool
    let over: Bool

    var body: some View {
        HStack(spacing: 10) {
            if icons {
                ZStack { if let icon = item.icon { Glyph(icon, pick(13, 16)) } }
                    .foregroundStyle(over ? Tone.strong : Tone.muted)
                    .frame(width: pick(16, 20))
            }
            VStack(alignment: .leading, spacing: 1) {
                Text(item.title).type(.row, item.chosen ? .semibold : .regular)
                    .foregroundStyle(item.chosen || over ? Tone.strong : Tone.text)
                if let sub = item.sub { Text(sub).type(.sub).foregroundStyle(Tone.faint) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let keys = item.keys, isMac { Keys(keys) }
            if item.chosen { Glyph(.check, pick(11, 13), .semibold).foregroundStyle(Tone.strong) }
            if !item.under.isEmpty { Glyph(.down, 10, .semibold).foregroundStyle(Tone.trace) }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .frame(minHeight: pick(32, 44))
        .background { RoundedRectangle(cornerRadius: pick(10, 16), style: .continuous).fill(over ? Tone.hover : .clear) }
        .contentShape(Rectangle())
    }
}
