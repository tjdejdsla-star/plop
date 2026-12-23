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
