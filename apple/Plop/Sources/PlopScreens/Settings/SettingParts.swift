import PlopDesign
import SwiftUI

/// 설정 한 쪽의 틀. 안에 묶음을 늘어놓는다.
///
///     SettingPage(say("화면 및 소리")) {
///         SettingGroup(say("화면")) { ValueRow(…); SwitchRow(…) }
///         SettingGroup(say("소리"), hint: say("…")) { … }
///     }
struct SettingPage<Content: View>: View {
    private let title: String
    private let content: Content

    init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        Leaf(title, back: say("설정"), width: Extent.reading) { SettingScroll { content } }
    }
}

/// 담을 것이 많은 쪽. 위에서 구획을 고르게 한다.
///
///     enum Part: String { case level, kinds }
///     SettingParts(say("권한"), [Choice(Part.level, say("단계")), Choice(.kinds, say("종류"))]) { part in
///         switch part { … }
///     }
///
/// 찾아서 온 자리(`at`)가 "kinds" 나 "kinds.send" 면 그 구획으로 열린다.
struct SettingParts<Part: Hashable & RawRepresentable<String>, Content: View>: View {
    private let title: String
    private let parts: [Choice<Part>]
    private let content: (Part) -> Content
    @State private var picked: Part?
    @Environment(\.settingAt) private var at

    init(_ title: String, _ parts: [Choice<Part>], @ViewBuilder content: @escaping (Part) -> Content) {
        self.title = title
        self.parts = parts
        self.content = content
    }

    var body: some View {
        Leaf(title, back: say("설정"), width: Extent.reading) {
            if let part {
                SettingScroll { content(part) } head: {
                    Chooser(Binding { part } set: { picked = $0 }, parts).padding(.bottom, pick(0, 6))
                }
                .id(part)
            }
        }
    }

    private var part: Part? {
        let asked = at.flatMap { Part(rawValue: String($0.prefix { $0 != "." })) }
        return [picked, asked].compactMap(\.self).first { part in parts.contains { $0.value == part } } ?? parts.first?.value
    }
}

/// 설정의 구르는 내용. 찾아서 온 줄이 있으면 그 줄이 스스로 눈앞에 온다.
private struct SettingScroll<Content: View, Head: View>: View {
    private let content: Content
    private let head: Head
    @Environment(\.settingAt) private var at
    @Environment(\.pageName) private var name

    /// head 는 첫머리의 구획 고르기.
    init(@ViewBuilder content: () -> Content, @ViewBuilder head: () -> Head = { EmptyView() }) {
        self.content = content()
        self.head = head()
    }

    var body: some View {
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if let name { PageName(name) }
                    VStack(alignment: .leading, spacing: Space.group) {
                        head
                        content
                    }
                }
                .frame(maxWidth: Extent.reading, alignment: .leading)
                .padding(.horizontal, Space.side)
                .padding(.top, name == nil ? Space.medium : 0)
                .padding(.bottom, pick(Space.medium, 40))
                .frame(maxWidth: .infinity)
            }
            .livelyScroll()
            .lifts()
            .environment(\.settingSeek, SettingSeek(at: at) { reader.scrollTo($0, anchor: .center) })
        }
    }
}

/// 묶음 하나: 이름, 카드에 담은 줄들, 아래 귀띔. 줄은 PlopDesign 의 `SwitchRow`, `ValueRow`, `Row` 를 쓴다.
/// 단추가 있는 줄은 `Row("…", sub: "…") { 앞의 표시 } tail: { GlassButton("…", size: .small) { … } }`
struct SettingGroup<Content: View, Tail: View>: View {
    private let title: String?
    private let hint: String?
    private let icons: Bool
    private let content: Content
    private let tail: Tail

    /// `icons` 는 줄마다 앞에 그림이나 표시가 있을 때. `tail` 은 이름 오른쪽의 작은 단추.
    init(
        _ title: String? = nil, hint: String? = nil, icons: Bool = false,
        @ViewBuilder content: () -> Content, @ViewBuilder tail: () -> Tail = { EmptyView() }
    ) {
        self.title = title
        self.hint = hint
        self.icons = icons
        self.content = content()
        self.tail = tail()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            if let title { SectionHead(title) { tail }.padding(.horizontal, Space.card) }
            Rows(icons: icons) { content }
            if let hint { Hint(hint).padding(.horizontal, Space.card) }
        }
    }
}

// MARK: 찾아서 온 줄

extension EnvironmentValues {
    /// 이 쪽에서 눈앞에 둘 구획이나 줄.
    @Entry var settingAt: String?
    @Entry fileprivate var settingSeek = SettingSeek(at: nil) { _ in }
}

private struct SettingSeek {
    let at: String?
    let scroll: (String) -> Void
}

extension View {
    /// 찾기로 올 수 있는 줄. 이름은 `SettingItem` 의 `at` 과 같다. 찾아서 왔으면 눈앞으로 굴러와 한 번 짙어진다.
    func here(_ name: String) -> some View { modifier(Here(name: name)) }
}

private struct Here: ViewModifier {
    let name: String
    @Environment(\.settingSeek) private var seek
    @State private var isLit = false

    func body(content: Content) -> some View {
        content
            .background { Tone.chosen.opacity(isLit ? 1 : 0) }
            .animation(.easeOut(duration: 0.3), value: isLit)
            .id(name)
            .task {
                guard seek.at == name else { return }
                seek.scroll(name)
                isLit = true
                try? await Task.sleep(for: .seconds(1.4))
                isLit = false
            }
    }
}
