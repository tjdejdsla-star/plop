import SwiftUI

/// 긴 글 한 편. 제 스크롤을 갖고, 보이는 조각만 앉힌다.
///
///     Page(writing)
///         .textLook(look)
///         .textActs(Acts(open: { openURL($0) }, picture: { await photos.load($0, fitting: $1) }))
public struct Page: View {
    private let writing: Writing
    private let finder: Finder?
    @Environment(\.textLook) private var look
    @State private var folding = Folding()
    @State private var place = ScrollPosition(idType: Int.self)
    /// 지금 보이는 조각들. 화면을 다시 그릴 일이 아니라서 살펴보는 값으로 두지 않는다.
    @State private var seen = Seen()

    private final class Seen { var parts: [Int] = [] }

    public init(_ writing: Writing, finder: Finder? = nil) {
        self.writing = writing
        self.finder = finder
    }

    public var body: some View {
        GeometryReader { space in
            let side: CGFloat = space.size.width < 560 ? 20 : 32, room = max(80, min(space.size.width - side * 2, look.width))
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) { Blocks(writing, finder: finder, folding: folding) }
                    .scrollTargetLayout()
                    .frame(width: room)
                    .frame(maxWidth: .infinity)
                    .padding(.top, side * 0.8)
                    .padding(.bottom, 64)
            }
            .scrollPosition($place)
            .onScrollTargetVisibilityChange(idType: Int.self, threshold: 0.01) { [seen] in seen.parts = $0 }
            .environment(\.room, room)
        }
        .typeset()
        .onChange(of: finder?.current) { _, hit in
            guard let hit, let part = writing.parts.last(where: { $0.id <= hit.block }) else { return }
            if let under = part.under { folding.open.insert(under) }
            if !seen.parts.contains(part.id) { place.scrollTo(id: part.id, anchor: .top) }
        }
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
