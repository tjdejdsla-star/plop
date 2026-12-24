import PlopDesign
import SwiftUI

/// 설정 한 쪽의 틀. 안에 묶음을 늘어놓는다. 앞 화면의 이름은 `SettingsFrame` 이 안다.
///
///     SettingPage(say("화면 및 소리")) {
///         SettingGroup(say("이 기기")) { ValueRow(…); SwitchRow(…) }
///         SettingGroup(say("모든 기기"), hint: say("…")) { … }
///     }
struct SettingPage<Content: View, Tail: View>: View {
    private let title: String
    private let lead: String?
    private let content: Content
    private let tail: Tail
    @Environment(\.settingBack) private var back
    @Environment(\.leave) private var leave

    /// `lead` 는 큰 이름 아래의 한 줄, `tail` 은 위 막대 오른쪽의 단추.
    init(_ title: String, lead: String? = nil, @ViewBuilder content: () -> Content, @ViewBuilder tail: () -> Tail = { EmptyView() }) {
        self.title = title
        self.lead = lead
        self.content = content()
        self.tail = tail()
    }

    var body: some View {
        #if os(macOS)
        SettingScroll(lead: lead) {
            VStack(alignment: .leading, spacing: 0) {
                head
                VStack(alignment: .leading, spacing: SettingGap.between) {
                    if let lead { Text(lead).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true).padding(.horizontal, 2) }
                    content
                }
            }
        }
        #else
        Leaf(title, back: back, width: Extent.reading) { SettingScroll(lead: lead) { content } } tail: { tail }
        #endif
    }

    #if os(macOS)
    /// 창에는 위 막대가 없다. 이름과 돌아가는 단추가 내용과 함께 구른다.
    private var head: some View {
        VStack(alignment: .leading, spacing: 4) {
            if let leave {
                Button { leave() } label: {
                    HStack(spacing: 4) {
                        Glyph(.back, 11, .semibold)
                        Text(back).type(.sub, .medium)
                    }
                    .foregroundStyle(Tone.faint)
                    .frame(height: 26)
                    .contentShape(Rectangle())
                }
                .buttonStyle(DimStyle())
                .keyboardShortcut("[", modifiers: .command)
            }
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(title).type(.title).foregroundStyle(Tone.strong).lineLimit(1).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 0)
                tail.bareButtons()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, 10)
        .padding(.bottom, 20)
    }
    #endif
}

/// 설정의 구르는 내용. 찾아서 온 줄이 있으면 그 줄이 스스로 눈앞에 온다.
private struct SettingScroll<Content: View>: View {
    private let lead: String?
    private let content: Content
    @Environment(\.settingAt) private var at
    @Environment(\.pageName) private var name

    init(lead: String?, @ViewBuilder content: () -> Content) {
        self.lead = lead
        self.content = content()
    }

    var body: some View {
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if let name { PageName(name, gap: 0) }
                    if let lead, !isMac {
                        Text(lead).type(.value, tight: true).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true).padding(.top, 6)
                    }
                    content
                }
                .frame(maxWidth: Extent.reading, alignment: .leading)
                .padding(.horizontal, pick(32, Space.side))
                .padding(.top, name == nil ? Space.medium : 0)
                .padding(.bottom, pick(36, 40))
                .frame(maxWidth: .infinity)
            }
            .background { if isMac { Tone.card } }
            .livelyScroll()
            .scrollDismissesKeyboard(.interactively)
            .lifts()
            .environment(\.settingSeek, SettingSeek(at: at) { reader.scrollTo($0, anchor: .center) })
        }
    }
}

/// 묶음 둘레의 빈 곳. 아이폰은 이름이 있는 묶음과 없는 묶음이 위를 다르게 비워서, 묶음 사이가 아니라 묶음이 스스로 비운다.
nonisolated enum SettingGap {
    static let between: CGFloat = pick(20, 0)
    static let named: CGFloat = pick(0, 28)
    static let plain: CGFloat = pick(0, 16)
    static let hint: CGFloat = pick(Space.small, 12)
}

/// 묶음 하나: 이름, 줄들, 아래 귀띔. 줄은 PlopDesign 의 `SwitchRow`, `ValueRow`, `Row` 를 쓴다.
/// 단추가 있는 줄은 `Row("…", sub: "…") { 앞의 표시 } tail: { GlassButton("…", size: .small) { … } }`
struct SettingGroup<Content: View, Tail: View>: View {
    private let title: String?
    private let hint: String?
    private let icons: Bool
    private let isLined: Bool
    private let content: Content
    private let tail: Tail

    /// `icons` 는 줄마다 앞에 그림이나 표시가 있을 때. `tail` 은 이름 오른쪽의 작은 글이나 단추.
    init(
        _ title: String? = nil, hint: String? = nil, icons: Bool = false, isLined: Bool = true,
        @ViewBuilder content: () -> Content, @ViewBuilder tail: () -> Tail = { EmptyView() }
    ) {
        self.title = title
        self.hint = hint
        self.icons = icons
        self.isLined = isLined
        self.content = content()
        self.tail = tail()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let title { SettingHead(title) { tail } }
            Rows(icons: icons, isLined: isLined) { content }
            if let hint, !hint.isEmpty { SettingHint(hint) }
        }
        .padding(.top, title == nil ? SettingGap.plain : 0)
    }
}

/// 묶음의 이름. 글자의 자리는 18 이지만 오른쪽에 단추가 앉을 수 있게 28 을 잡고, 그만큼 위아래를 덜 비운다.
struct SettingHead<Tail: View>: View {
    private let title: String
    private let tail: Tail

    init(_ title: String, @ViewBuilder tail: () -> Tail = { EmptyView() }) {
        self.title = title
        self.tail = tail()
    }

    var body: some View {
        #if os(macOS)
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            Text(title).type(12.5, .semibold).foregroundStyle(Tone.muted).accessibilityAddTraits(.isHeader)
            Spacer(minLength: 0)
            tail
        }
        .frame(height: 16)
        .padding(.horizontal, 2)
        .padding(.bottom, Space.small)
        #else
        SectionHead(title) { tail }.padding(.top, SettingGap.named - 5).padding(.bottom, 5)
        #endif
    }
}

/// 묶음 아래의 귀띔.
struct SettingHint: View {
    private let words: String
    private let icon: Icon?

    init(_ words: String, _ icon: Icon? = nil) {
        self.words = words
        self.icon = icon
    }

    var body: some View {
        #if os(macOS)
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            if let icon { Glyph(icon, 11) }
            Text(words).type(12).fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(Tone.muted)
        .padding(.horizontal, 2)
        .padding(.top, SettingGap.hint)
        #else
        Hint(words, icon).padding(.top, SettingGap.hint)
        #endif
    }
}

/// 자주 쓰지 않는 묶음을 접어 두는 자리. "더 보기 ⌄" 를 누르면 아래로 펼친다.
struct SettingFold<Content: View>: View {
    private let title: String
    private let names: [String]
    private let isNear: Bool
    private let content: Content
    @Environment(\.settingAt) private var at
    @State private var opened: Bool?

    /// `holding` 은 안에 든 줄들의 `here` 이름. 찾아서 온 줄이 이 안의 것이면 펼친 채로 연다.
    /// `isNear` 는 이름 없는 묶음이 바로 아래에 올 때. 이름이 있는 묶음이 오면 끈다.
    init(_ title: String = say("더 보기"), holding names: [String] = [], isNear: Bool = true, @ViewBuilder content: () -> Content) {
        self.title = title
        self.names = names
        self.isNear = isNear
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: SettingGap.between) {
            Button { withAnimation(Move.small) { opened = !isOpen } } label: {
                HStack(spacing: Space.tight) {
                    Text(isOpen ? say("접기") : title).type(.sub)
                    Glyph(.down, pick(9, 10), .semibold).rotationEffect(.degrees(isOpen ? 180 : 0))
                }
                .foregroundStyle(Tone.faint)
                .frame(minHeight: pick(24, Extent.touch))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .feel(isOpen)
            .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
            .padding(.horizontal, pick(2, 0))
            .padding(.top, pick(4, 12))
            .padding(.bottom, isMac && isOpen && isNear ? 8 - SettingGap.between : 0)
            if isOpen { content.transition(.opacity) }
        }
    }

    private var isOpen: Bool { opened ?? at.map(names.contains) ?? isFirstOpen }

    #if DEBUG
    private var isFirstOpen: Bool { Trial.showsMore }
    #else
    private var isFirstOpen: Bool { false }
    #endif
}

// MARK: 찾아서 온 줄

extension EnvironmentValues {
    /// 이 쪽에서 눈앞에 둘 줄.
    @Entry var settingAt: String?
    /// 뒤로 단추에 적을 앞 화면의 이름.
    @Entry var settingBack = say("설정")
    @Entry fileprivate var settingSeek = SettingSeek(at: nil) { _ in }
}

private struct SettingSeek {
    let at: String?
    let scroll: (String) -> Void
}

extension View {
    /// 찾기로 올 수 있는 줄. 이름은 `SettingItem` 의 `at` 과 같다. 찾아서 왔으면 눈앞으로 굴러온다.
    /// 아이폰은 줄이 한 번 짙어지고, Mac 은 그 줄만 밝게 남는다. `words` 는 그때 줄 아래에 할 말.
    func here(_ name: String, words: String? = nil) -> some View { modifier(Here(name: name, words: words)) }
}

private struct Here: ViewModifier {
    let name: String
    let words: String?
    @Environment(\.settingSeek) private var seek
    @State private var isLit = false

    func body(content: Content) -> some View {
        content
            #if os(macOS)
            .anchorPreference(key: SettingSpot.Key.self, value: .bounds) { isLit ? SettingSpot(anchor: $0, words: words) : nil }
            #else
            .background { Tone.chosen.opacity(isLit ? 1 : 0).padding(.horizontal, -Space.side) }
            .animation(.easeOut(duration: 0.3), value: isLit)
            #endif
            .id(name)
            // 이미 펼쳐 둔 쪽에서 다른 줄을 찾아올 수도 있다
            .task(id: seek.at) {
                isLit = false
                guard seek.at == name else { return }
                // 접어 둔 묶음이 펼쳐져 자리를 잡은 뒤에
                if isMac { try? await Task.sleep(for: .milliseconds(120)) }
                seek.scroll(name)
                isLit = true
                try? await Task.sleep(for: .seconds(isMac && words == nil ? 2.2 : 1.4))
                isLit = false
            }
    }
}
