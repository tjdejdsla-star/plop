import PlopDesign
import SwiftUI

/// 화면 하나의 틀: 이름과 단추가 있는 위 막대, 그 아래 내용.
/// 아이폰은 시스템의 위 막대를 그대로 쓴다. 밀어서 돌아가기, 유리 단추, 굴릴 때 흐려지는 끝이 함께 온다. Mac 은 칸의 머리를 그린다.
///
///     Leaf(say("메모")) {
///         Column { … }
///     } tail: {
///         BarButton(.plus, say("새 메모")) { … }
///     }
public struct Leaf<Content: View, Tail: View>: View {
    private let title: String
    private let kicker: String?
    private let width: CGFloat
    private let content: Content
    private let tail: Tail
    @Environment(\.leave) private var leave

    /// kicker 는 이름 위의 작은 글(프로젝트 이름). width 는 내용의 너비로, 넓은 Mac 창에서 이름과 단추가 내용과 한 줄에 선다. 칸을 다 쓰는 화면은 `.infinity`.
    public init(_ title: String, kicker: String? = nil, width: CGFloat = Extent.home, @ViewBuilder content: () -> Content, @ViewBuilder tail: () -> Tail = { EmptyView() }) {
        self.title = title
        self.kicker = kicker
        self.width = width
        self.content = content()
        self.tail = tail()
    }

    public var body: some View {
        #if os(macOS)
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .topBar { HeadBar(title, kicker: kicker, back: leave.map { leave in { leave() } }) { tail }.frame(maxWidth: width + Space.medium * 2) }
        #else
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Tone.page)
            .navigationTitle(title)
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) { name }
                ToolbarItemGroup(placement: .topBarTrailing) { tail }
            }
        #endif
    }

    #if os(iOS)
    private var name: some View {
        VStack(spacing: 0) {
            if let kicker { Text(kicker).type(.tag, .regular).foregroundStyle(Tone.faint) }
            Text(title).type(.head).foregroundStyle(Tone.strong)
        }
        .lineLimit(1)
        // 위 막대는 높이가 정해져 있다. 두 줄이면 글이 커져도 그 안에 든다
        .dynamicTypeSize(...(kicker == nil ? .accessibility1 : .xLarge))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
    #endif
}

/// 위 막대의 단추. 아이폰의 위 막대는 단추를 스스로 유리에 담으므로 그림만 준다.
public struct BarButton: View {
    private let icon: Icon
    private let words: String
    private let keys: String?
    private let action: () -> Void

    public init(_ icon: Icon, _ words: String, keys: String? = nil, action: @escaping () -> Void) {
        self.icon = icon
        self.words = words
        self.keys = keys
        self.action = action
    }

    public var body: some View {
        #if os(macOS)
        GlassButton(icon, words, keys: keys, action: action)
        #else
        Button(action: action) { Glyph(icon, 17, .medium) }.accessibilityLabel(words)
        #endif
    }
}

/// 위 막대의 글 단추. 아이폰의 유리는 글에 바싹 붙으므로 옆을 조금 띄운다.
struct BarWord: View {
    private let words: String
    private let action: () -> Void

    init(_ words: String, action: @escaping () -> Void) {
        self.words = words
        self.action = action
    }

    var body: some View {
        WordButton(words, action: action)
            #if os(iOS)
            .padding(.horizontal, Space.small)
            #endif
    }
}

/// 위아래로 구르는 내용. 넓은 창에서도 읽기 좋은 너비를 넘지 않는다.
public struct Column<Content: View>: View {
    private let width: CGFloat
    private let gap: CGFloat
    private let content: Content

    public init(width: CGFloat = Extent.home, gap: CGFloat = 0, @ViewBuilder content: () -> Content) {
        self.width = width
        self.gap = gap
        self.content = content()
    }

    public var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: gap) { content }
                .frame(maxWidth: width)
                .padding(.horizontal, Space.side)
                .padding(.vertical, Space.medium)
                .frame(maxWidth: .infinity)
        }
        .livelyScroll()
    }
}
