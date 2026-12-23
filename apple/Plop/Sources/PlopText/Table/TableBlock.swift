import SwiftUI

/// 표에 넣을 글을 미리 만들어 둔 것.
struct TableSheet {
    struct Key: Equatable {
        let table: Block.Table
        let room: CGFloat
        let setting: Setting
        let hits: [Finder.Hit]
        let current: Finder.Hit?
    }

    struct Row: Identifiable {
        let id: Int
        let cells: [AttributedString]
        /// 화면 읽기가 읽을 한 줄: "이름 가, 지난달 1,200"
        let spoken: String
    }

    let plan: TablePlan
    let head: [AttributedString]?
    let rows: [Row]

    init(_ k: Key, acts: Acts) {
        let t = k.table, s = k.setting, n = t.columns
        plan = TablePlan(t, room: k.room, setting: s)
        let face = s.cell, names = (0..<n).map { c in t.head.map { c < $0.count ? $0[c].plain : "" } ?? "" }
        let marks = Dictionary(grouping: k.hits, by: \.place)
        let cell = { (row: Int, c: Int, text: Inline, face: Face, tone: Tone) -> AttributedString in
            s.attributed(text, face: face, tone: tone, acts: acts).marked(marks[row * n + c] ?? [], current: k.current, look: s.look)
        }
        head = t.head.map { h in (0..<n).map { c in c < h.count ? cell(0, c, h[c], s.smallHead, .soft) : AttributedString() } }
        let cards = plan.shape == .cards
        rows = t.rows.enumerated().map { i, row in
            let cells = (0..<n).map { c in
                c < row.count ? cell(i + 1, c, row[c], c == 0 ? face.with(cards ? .semibold : .medium) : face, c == 0 ? .ink : .text) : AttributedString()
            }
            let spoken = zip(names, row).filter { !$1.isEmpty }.map { $0.isEmpty ? $1.plain : "\($0) \($1.plain)" }.joined(separator: ", ")
            return Row(id: i, cells: cells, spoken: spoken)
        }
    }
}

/// 표. 좁으면 카드로, 넓으면 첫 칸을 붙박고 옆으로 굴린다.
struct TableBlock: View {
    let table: Block.Table
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    /// 늘어나는 중인 표는 접지 않는다
    var folds = true

    @Environment(\.setting) private var setting
    @Environment(\.textActs) private var acts
    @Environment(\.room) private var given
    @State private var seen: CGFloat = 0
    @State private var whole = false
    @State private var sheet = Kept<TableSheet.Key, TableSheet>()

    private static let most = 40, first = 30
    private var room: CGFloat { given ?? seen }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if room > 0 { filled(sheet(.init(table: table, room: room, setting: setting, hits: hits, current: current)) { TableSheet(.init(table: table, room: room, setting: setting, hits: hits, current: current), acts: acts) }) }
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
    }

    @ViewBuilder private func filled(_ sheet: TableSheet) -> some View {
        let long = folds && table.rows.count > Self.most
        if long, whole {
            TableWindow(sheet: sheet)
        } else {
            let rows = long ? Array(sheet.rows.prefix(Self.first)) : sheet.rows
            switch sheet.plan.shape {
            case .fit: TableRows(sheet: sheet, rows: rows, pins: false)
            case .wide:
                Sideways(ground: setting.look.paper) { TableRows(sheet: sheet, rows: rows, pins: true) }
            case .cards: TableCards(sheet: sheet, rows: rows, names: table.head ?? [])
            }
            if long { More(Words.all(table.rows.count)) { whole = true }.padding(.top, setting.em(0.7)) }
        }
    }
}

/// 줄과 칸으로 놓은 표.
struct TableRows: View {
    let sheet: TableSheet
    let rows: [TableSheet.Row]
    let pins: Bool
    @Environment(\.setting) private var setting

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let head = sheet.head { TableHead(cells: head, plan: sheet.plan, pins: pins) }
            ForEach(rows) { row in
                if row.id > 0 { Hairline(color: setting.look.line) }
                TableLine(cells: row.cells, plan: sheet.plan, pins: pins)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(row.spoken)
            }
        }
        .frame(width: sheet.plan.total, alignment: .leading)
    }
}

struct TableHead: View {
    let cells: [AttributedString]
    let plan: TablePlan
    let pins: Bool
    @Environment(\.setting) private var setting

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            TableLine(cells: cells, plan: plan, pins: pins, isHead: true)
            Hairline(color: setting.look.faint)
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

struct TableLine: View {
    let cells: [AttributedString]
    let plan: TablePlan
    let pins: Bool
    var isHead = false
    @Environment(\.setting) private var setting

    var body: some View {
        HStack(alignment: isHead ? .bottom : .top, spacing: 0) {
            ForEach(cells.indices, id: \.self) { c in
                let first = c == 0
                Text(cells[c])
                    .line(setting.tableLine, setting.cell)
                    .multilineTextAlignment(plan.align[c].text)
                    .frame(width: plan.widths[c], alignment: plan.align[c].frame)
                    .padding(.trailing, c == cells.count - 1 ? 0 : first && pins ? plan.gap / 2 : plan.gap)
                    .padding(.vertical, (setting.table * (isHead ? 0.45 : 0.62)).rounded())
                    .background { if first, pins { setting.look.paper } }
                    .modifier(Pinned(on: first && pins))
                    .padding(.trailing, first && pins && c < cells.count - 1 ? plan.gap / 2 : 0)
                    .zIndex(first ? 1 : 0)
            }
        }
    }
}

/// 옆으로 굴려도 제자리에 남는 칸.
private struct Pinned: ViewModifier {
    let on: Bool

    func body(content: Content) -> some View {
        content.visualEffect { [on] view, place in
            view.offset(x: on ? max(0, -place.frame(in: .scrollView(axis: .horizontal)).minX) : 0)
        }
    }
}

/// 좁은 화면에서 한 줄을 카드 하나로.
struct TableCards: View {
    let sheet: TableSheet
    let rows: [TableSheet.Row]
    let names: [Inline]
    @Environment(\.setting) private var setting

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(rows) { row in
                if row.id > 0 { Hairline(color: setting.look.line) }
                VStack(alignment: .leading, spacing: (setting.table * 0.3).rounded()) {
                    ForEach(row.cells.indices, id: \.self) { c in
                        if !row.cells[c].characters.isEmpty { pair(c, row.cells[c]) }
                    }
                }
                .padding(.vertical, (setting.table * 0.8).rounded())
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(row.spoken)
            }
        }
    }

    @ViewBuilder private func pair(_ c: Int, _ text: AttributedString) -> some View {
        if c == 0 {
            Text(text).line(setting.tableLine, setting.cell).padding(.bottom, 2)
        } else {
            HStack(alignment: .firstTextBaseline, spacing: setting.table * 0.8) {
                Text(sheet.head?[c] ?? AttributedString())
                    .line(setting.tableLine, setting.smallHead)
                    .frame(width: label, alignment: .leading)
                Text(text).line(setting.tableLine, setting.cell)
            }
        }
    }

    private var label: CGFloat {
        min(names.dropFirst().map { setting.width($0, face: setting.smallHead) }.max() ?? 0, setting.table * 6)
    }
}

/// 아주 긴 표. 제 칸 안에서 굴리며 보이는 줄만 만든다.
struct TableWindow: View {
    let sheet: TableSheet
    @Environment(\.setting) private var setting

    var body: some View {
        ScrollView([.vertical, .horizontal]) {
            LazyVStack(alignment: .leading, spacing: 0, pinnedViews: .sectionHeaders) {
                Section {
                    ForEach(sheet.rows) { row in
                        TableLine(cells: row.cells, plan: sheet.plan, pins: true)
                            .overlay(alignment: .bottom) { Hairline(color: setting.look.line) }
                            .accessibilityElement(children: .ignore)
                            .accessibilityLabel(row.spoken)
                    }
                } header: {
                    if let head = sheet.head { TableHead(cells: head, plan: sheet.plan, pins: true).background(setting.look.paper) }
                }
            }
            .frame(width: sheet.plan.total)
        }
        .frame(height: 520)
    }
}

extension Block.Table.Align {
    var text: TextAlignment { self == .leading ? .leading : self == .center ? .center : .trailing }
    var frame: Alignment { self == .leading ? .topLeading : self == .center ? .top : .topTrailing }
}

/// 옆으로 굴리는 칸. 오른쪽에 더 있으면 끝을 옅게 지워 알린다.
struct Sideways<Content: View>: View {
    let ground: Color
    @ViewBuilder let content: Content
    @State private var more = false

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) { content }
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
            .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.x + $0.containerSize.width < $0.contentSize.width - 4 } action: { more = $1 }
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

nonisolated extension AttributedString {
    /// 찾은 자리의 바탕을 칠한다.
    func marked(_ hits: [Finder.Hit], current: Finder.Hit?, look: Look) -> AttributedString {
        guard !hits.isEmpty else { return self }
        var out = self
        for hit in hits {
            let units = out.utf16
            guard let a = units.index(units.startIndex, offsetBy: hit.range.lowerBound, limitedBy: units.endIndex),
                  let z = units.index(a, offsetBy: hit.range.count, limitedBy: units.endIndex) else { continue }
            out[a..<z].backgroundColor = hit == current ? look.ink.opacity(0.34) : look.mark
        }
        return out
    }
}
