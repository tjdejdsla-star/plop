import SwiftUI

/// 표. 좁으면 카드로, 넓으면 첫 칸을 붙박고 옆으로 굴린다.
struct TableBlock: View {
    let table: Block.Table
    let hits: [Finder.Hit]
    let current: Finder.Hit?

    @Environment(\.setting) private var setting
    @Environment(\.palette) private var palette
    @Environment(\.errands) private var acts
    @Environment(\.room) private var given
    @State private var seen: CGFloat = 0
    @State private var whole = false
    @State private var made = Kept<TableSheet.Key, (sheet: TableSheet, slab: TableSheet.Slab)>()

    private static let most = 40, first = 30
    private var isLong: Bool { table.rows.count > Self.most }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let room = given ?? (seen > 0 ? seen : nil) { filled(room) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { if given == nil { seen = $0 } }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Words.rows(table.rows.count, table.columns))
        .contextMenu {
            Button(Words.copy, systemImage: "square.on.square") {
                Native.copy(table.plain)
                acts.copied()
            }
        }
        .onChange(of: current, initial: true) { if let current, hits.contains(current), current.place / max(1, table.columns) > Self.first { whole = true } }
    }

    @ViewBuilder private func filled(_ room: CGFloat) -> some View {
        let key = TableSheet.Key(table: table, room: room, setting: setting, palette: palette, hits: hits, current: current)
        let (sheet, slab) = made(key) {
            let sheet = TableSheet(key, acts: acts)
            return (sheet, sheet.slab(0..<(isLong ? Self.first : table.rows.count), head: true))
        }
        if isLong, whole {
            TableWindow(sheet: sheet, key: key)
        } else {
            SlabView(slab: slab, links: slab.main.hasLinks ? sheet.links(0..<slab.rows.count { $0.id >= 0 }) : [])
            if isLong { More(Words.all(table.rows.count)) { whole = true }.padding(.top, setting.em(0.7)) }
        }
    }
}

/// 판 하나와, 옆으로 굴려도 제자리에 남는 첫 칸.
private struct SlabView: View {
    let slab: TableSheet.Slab
    let links: [(title: String, url: URL)]
    @Environment(\.setting) private var setting
    @Environment(\.errands) private var acts

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let pinned = slab.pinned {
                Sideways(ground: setting.look.paper) { SlateView(slate: slab.main) }
                SlateView(slate: pinned).background(setting.look.paper)
            } else {
                SlateView(slate: slab.main)
            }
        }
        .spoken(slab.rows)
        .accessibilityActions { ForEach(links.indices, id: \.self) { i in Button(links[i].title) { acts.open(links[i].url) } } }
    }
}

/// 아주 긴 표. 제 칸 안에서 굴리며 보이는 줄만 만든다.
private struct TableWindow: View {
    let sheet: TableSheet
    let key: TableSheet.Key
    @Environment(\.setting) private var setting
    @Environment(\.finder) private var finder

    private static let step = 12

    var body: some View {
        let count = key.table.rows.count
        ScrollView([.vertical, .horizontal]) {
            LazyVStack(alignment: .leading, spacing: 0, pinnedViews: .sectionHeaders) {
                Section {
                    ForEach(Array(stride(from: 0, to: count, by: Self.step)), id: \.self) { from in
                        TableChunk(sheet: sheet, key: key, rows: from..<min(from + Self.step, count), head: false)
                    }
                } header: {
                    TableChunk(sheet: sheet, key: key, rows: 0..<0, head: true).background(setting.look.paper)
                }
            }
            .scrollTargetLayout()
            .frame(width: sheet.plan.total)
        }
        .goes(to: goal, turn: finder?.turn)
        .frame(height: 520)
    }

    /// 지금 보는 찾은 글이 든 토막.
    private var goal: Int? {
        guard let hit = key.current, key.hits.contains(hit) else { return nil }
        return max(0, hit.place / max(1, key.table.columns) - 1) / Self.step * Self.step
    }
}

private struct TableChunk: View {
    let sheet: TableSheet
    let key: TableSheet.Key
    let rows: Range<Int>
    let head: Bool
    @Environment(\.setting) private var setting
    @State private var made = Kept<TableSheet.Key, TableSheet.Slab>()

    var body: some View {
        let slab = made(key) { sheet.slab(rows, head: head) }
        ZStack(alignment: .topLeading) {
            SlateView(slate: slab.main)
            if let pinned = slab.pinned {
                SlateView(slate: pinned).background(setting.look.paper)
                    .visualEffect { view, place in view.offset(x: max(0, -place.frame(in: .scrollView(axis: .horizontal)).minX)) }
            }
        }
        .spoken(slab.rows)
    }
}

extension View {
    /// 화면 읽기는 판을 그림이 아니라 줄들로 읽는다.
    fileprivate func spoken(_ rows: [TableSheet.Row]) -> some View {
        accessibilityElement(children: .ignore).accessibilityChildren {
            VStack(spacing: 0) {
                ForEach(rows) { row in
                    Color.clear.frame(height: row.height).accessibilityElement().accessibilityLabel(row.spoken).accessibilityAddTraits(row.id < 0 ? .isHeader : .isStaticText)
                }
            }
        }
    }
}

/// 옆으로 굴리는 칸. 오른쪽에 더 있으면 끝을 옅게 지워 알린다. 칸 사이만큼 넘친 것은 가려진 글이 없어 그대로 둔다.
struct Sideways<Content: View>: View {
    let ground: Color
    @ViewBuilder let content: Content
    @State private var more = false

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) { content }
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
            .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.x + $0.containerSize.width < $0.contentSize.width - 16 } action: { more = $1 }
            .overlay(alignment: .trailing) {
                LinearGradient(colors: [ground.opacity(0), ground], startPoint: .leading, endPoint: .trailing)
                    .frame(width: 28)
                    .opacity(more ? 1 : 0)
                    .allowsHitTesting(false)
            }
    }
}

struct Hairline: View {
    let color: Color
    @Environment(\.pixelLength) private var pixel

    var body: some View { color.frame(height: max(pixel, 0.5)) }
}
