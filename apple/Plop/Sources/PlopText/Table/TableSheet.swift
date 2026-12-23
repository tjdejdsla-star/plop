import SwiftUI

/// 표를 판에 놓는 일. 줄의 높이와 칸의 자리를 정하고, 옆으로 굴릴 표는 첫 칸을 따로 떼어 둔다.
struct TableSheet {
    struct Key: Equatable {
        let table: Block.Table
        let room: CGFloat
        let setting: Setting
        let palette: Palette
        let hits: [Finder.Hit]
        let current: Finder.Hit?
    }

    /// 화면 읽기가 읽을 한 줄: "이름 가, 지난달 1,200"
    struct Row: Identifiable {
        let id: Int
        let height: CGFloat
        let spoken: String
    }

    struct Slab {
        let main: Slate
        /// 붙박는 첫 칸
        let pinned: Slate?
        let rows: [Row]
    }

    let plan: TablePlan
    private let key: Key
    private let text: ProseText
    private let marks: [Int: [Finder.Hit]]
    private var setting: Setting { key.setting }
    private var table: Block.Table { key.table }

    init(_ key: Key, acts: Errands) {
        self.key = key
        plan = TablePlan(key.table, room: key.room, setting: key.setting)
        text = ProseText(setting: key.setting, palette: key.palette, acts: acts)
        marks = Dictionary(grouping: key.hits, by: \.place)
    }

    /// 표의 몇 줄을 판 하나로.
    func slab(_ range: Range<Int>, head: Bool) -> Slab {
        plan.shape == .cards ? cards(range) : grid(range, head: head)
    }

    // MARK: 줄과 칸

    private func grid(_ range: Range<Int>, head: Bool) -> Slab {
        let main = Slate(), pinned = plan.shape == .wide ? Slate() : nil, line = setting.tableLine
        var y: CGFloat = 0, rows: [Row] = []
        if head, let names = table.head {
            let pad = (setting.table * 0.45).rounded(), cells = (0..<table.columns).map { cell(0, $0, names, setting.smallHead, .soft) }
            let deep = cells.indices.map { Slate.lines(cells[$0], width: plan.widths[$0]) }, most = CGFloat(deep.max() ?? 1)
            for c in cells.indices { put(cells[c], c, y + pad + (most - CGFloat(deep[c])) * line, main, pinned) }
            y += most * line + pad * 2
            rule(y, key.palette.faint, main, pinned)
            rows.append(Row(id: -1, height: y, spoken: names.map(\.plain).joined(separator: ", ")))
        }
        let pad = (setting.table * 0.62).rounded()
        for i in range {
            let top = y
            if i > 0 { rule(max(y, 0.5), key.palette.line, main, pinned) }
            var tall = line
            for c in 0..<table.columns {
                let face = c == 0 ? setting.cell.with(.medium) : setting.cell
                tall = max(tall, put(cell(i + 1, c, table.rows[i], face, c == 0 ? .ink : .text), c, y + pad, main, pinned))
            }
            y += tall + pad * 2
            rows.append(Row(id: i, height: y - top, spoken: spoken(i)))
        }
        main.reach(CGPoint(x: plan.total, y: y))
        if let pinned {
            pinned.reach(CGPoint(x: plan.widths[0] + plan.gap / 2, y: y))
            main.covered = pinned.size.width
        }
        return Slab(main: main, pinned: pinned, rows: rows)
    }

    @discardableResult
    private func put(_ text: NSAttributedString, _ c: Int, _ y: CGFloat, _ main: Slate, _ pinned: Slate?) -> CGFloat {
        guard text.length > 0 else { return 0 }
        let x = plan.widths[..<c].reduce(0, +) + plan.gap * CGFloat(c)
        return (c == 0 ? pinned ?? main : main).set(text, x: x, y: y, width: plan.widths[c], align: plan.align[c], em: setting.table, line: setting.tableLine)
    }

    private func rule(_ y: CGFloat, _ color: NativeColor, _ main: Slate, _ pinned: Slate?) {
        main.fill(CGRect(x: 0, y: y - 0.5, width: plan.total, height: 0.5), color)
        pinned?.fill(CGRect(x: 0, y: y - 0.5, width: plan.widths[0] + plan.gap / 2, height: 0.5), color)
    }

    // MARK: 카드

    /// 좁은 화면에서 한 줄을 카드 하나로. 첫 칸이 이름이 되고 나머지는 제목과 값이 된다.
    private func cards(_ range: Range<Int>) -> Slab {
        let slate = Slate(), line = setting.tableLine, em = setting.table, pad = (em * 0.8).rounded(), gap = (em * 0.3).rounded(), room = key.room
        let names = (table.head ?? []).map { text.cell($0, face: setting.smallHead, tone: .soft) }
        let label = min((table.head ?? []).dropFirst().map { setting.width($0, face: setting.smallHead) }.max() ?? 0, em * 6), side = (label + em * 0.8).rounded()
        var y: CGFloat = 0, rows: [Row] = []
        for i in range {
            let top = y
            if i > 0 { slate.fill(CGRect(x: 0, y: y, width: room, height: 0.5), key.palette.line) }
            y += pad
            for c in 0..<table.columns {
                let value = cell(i + 1, c, table.rows[i], c == 0 ? setting.cell.with(.semibold) : setting.cell.with(.medium), c == 0 ? .ink : .text)
                guard value.length > 0 else { continue }
                if c == 0 {
                    y += slate.set(value, x: 0, y: y, width: room, em: em, line: line) + gap + 2
                } else {
                    let name = c < names.count ? slate.set(names[c], x: 0, y: y, width: label, em: em, line: line) : 0
                    y += max(name, slate.set(value, x: side, y: y, width: room - side, em: em, line: line)) + gap
                }
            }
            y += pad - gap
            rows.append(Row(id: i, height: y - top, spoken: spoken(i)))
        }
        slate.reach(CGPoint(x: room, y: y))
        return Slab(main: slate, pinned: nil, rows: rows)
    }

    // MARK: 글

    /// `row` 는 머리 줄을 0 으로 센 줄 번호. 찾은 자리도 그렇게 센다.
    private func cell(_ row: Int, _ c: Int, _ cells: [Inline], _ face: Face, _ tone: Tone) -> NSAttributedString {
        guard c < cells.count, !cells[c].isEmpty else { return NSAttributedString() }
        return text.cell(cells[c], face: face, tone: tone, hits: marks[row * table.columns + c] ?? [], current: key.current)
    }

    private func spoken(_ i: Int) -> String {
        table.rows[i].enumerated().filter { !$1.isEmpty }.map { c, cell in
            guard let head = table.head, c < head.count, !head[c].isEmpty else { return cell.plain }
            return "\(head[c].plain) \(cell.plain)"
        }.joined(separator: ", ")
    }

    /// 표 안의 링크. 화면 읽기에서는 표를 줄로 읽으므로 따로 건넨다.
    func links(_ range: Range<Int>) -> [(title: String, url: URL)] {
        table.rows[range].joined().flatMap(\.pieces).compactMap { piece in piece.link.flatMap(text.acts.url).map { (piece.text, $0) } }
    }
}
