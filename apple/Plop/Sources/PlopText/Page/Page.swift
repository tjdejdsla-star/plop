import SwiftUI

/// 긴 글 한 편. 제 스크롤을 갖고, 보이는 조각만 앉힌다.
///
///     Page(writing, title: job.title)   // 글이 같은 제목으로 시작하면 한 번만 보인다
///         .textLook(look)
///         .textActs(Acts(open: { openURL($0) }, picture: { await photos.load($0, fitting: $1) }))
public struct Page<Tail: View>: View {
    private let writing: Writing
    private let title: String?
    private let finder: Finder?
    private let tail: Tail
    @Environment(\.textLook) private var look
    @State private var folding = Folding()

    /// `tail` 은 글이 끝난 자리에 함께 굴러가는 것.
    public init(_ writing: Writing, title: String? = nil, finder: Finder? = nil, @ViewBuilder tail: () -> Tail = { EmptyView() }) {
        self.tail = tail()
        self.writing = writing
        self.title = title.flatMap { writing.isNamed($0) ? nil : $0 }
        self.finder = finder
    }

    public var body: some View {
        GeometryReader { space in
            let side = Native.side(space.size.width), room = max(80, min(space.size.width - side.across * 2, look.width))
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if let title { PageTitle(text: title) }
                    Blocks(writing, finder: finder, folding: folding)
                    tail
                }
                    .scrollTargetLayout()
                    .frame(width: room)
                    .frame(maxWidth: .infinity)
                    .padding(.top, side.top)
                    .padding(.bottom, 44)
            }
            .goes(to: goal?.id, turn: finder?.turn)
            .environment(\.room, room)
        }
        .typeset()
        .onChange(of: finder?.turn, initial: true) { if let under = goal?.under { folding.open.insert(under) } }
    }

    /// 지금 보는 찾은 글이 든 조각.
    private var goal: Part? {
        guard let hit = finder?.current else { return nil }
        return writing.parts.last { $0.id <= hit.block }
    }
}

private struct PageTitle: View {
    let text: String
    @Environment(\.setting) private var setting

    var body: some View {
        let face = setting.heading(1)
        Text(text).font(face.font).tracking(face.tracking).foregroundStyle(setting.look.ink)
            .fixedSize(horizontal: false, vertical: true).padding(.bottom, 18).accessibilityAddTraits(.isHeader)
    }
}

nonisolated extension Writing {
    /// 글이 이 이름의 큰 제목으로 시작하는가.
    fileprivate func isNamed(_ name: String) -> Bool {
        guard case .heading(let h) = blocks.first?.body, h.level == 1 else { return false }
        return h.text.plain.filter { !$0.isWhitespace } == name.filter { !$0.isWhitespace }
    }
}

extension View {
    /// 찾기가 옮겨 가면 찾은 글이 든 조각을 화면에 올린다. 그 안의 정확한 자리까지는 조각이 스스로 굴린다.
    func goes(to id: Int?, turn: Int?) -> some View { modifier(Going(id: id, turn: turn)) }
}

private struct Going: ViewModifier {
    let id: Int?
    let turn: Int?
    @State private var place = ScrollPosition(idType: Int.self)
    /// 지금 보이는 조각들. 화면을 다시 그릴 일이 아니라서 살펴보는 값으로 두지 않는다.
    @State private var seen = Seen()

    private final class Seen { var parts: [Int] = [] }

    func body(content: Content) -> some View {
        content
            .scrollPosition($place)
            .onScrollTargetVisibilityChange(idType: Int.self, threshold: 0.01) { [seen] in seen.parts = $0 }
            .onChange(of: turn, initial: true) { if let id, !seen.parts.contains(id) { place.scrollTo(id: id, anchor: .topLeading) } }
    }
}

/// 이미 스크롤이 있는 화면에 넣을 때. `LazyVStack(spacing: 0)` 의 바로 안에 둔다.
///
///     ScrollView { LazyVStack(alignment: .leading, spacing: 0) { Header(); Blocks(writing) } }
public struct Blocks: View {
    private let writing: Writing
    private let finder: Finder?
    private let given: Folding?
    @State private var own = Folding()

    public init(_ writing: Writing, finder: Finder? = nil) { self.init(writing, finder: finder, folding: nil) }

    init(_ writing: Writing, finder: Finder?, folding: Folding?) {
        self.writing = writing
        self.finder = finder
        given = folding
    }

    public var body: some View {
        let folding = given ?? own
        ForEach(writing.shown(folding.open)) { part in
            PartRow(part: part, folding: folding, finder: finder).modifier(TypesetIfNeeded(needed: given == nil))
        }
    }
}

private struct TypesetIfNeeded: ViewModifier {
    let needed: Bool
    func body(content: Content) -> some View { if needed { content.typeset() } else { content } }
}

nonisolated extension Writing {
    /// 접힌 머리 아래의 조각을 뺀다.
    func shown(_ open: Set<Int>) -> [Part] {
        parts.contains { $0.under != nil } ? parts.filter { $0.under.map(open.contains) ?? true } : parts
    }
}
