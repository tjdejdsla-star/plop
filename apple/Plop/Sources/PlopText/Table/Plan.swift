import SwiftUI

/// 표를 놓는 법. 칸마다 글의 폭을 재어 화면에 맞는 꼴을 고른다.
nonisolated struct TablePlan: Equatable, Sendable {
    enum Shape: Sendable {
        /// 모든 칸이 들어간다
        case fit
        /// 옆으로 굴리고 첫 칸은 붙박는다
        case wide
    }

    var shape: Shape
    var widths: [CGFloat]
    var align: [Block.Table.Align]
    /// 칸 사이
    var gap: CGFloat

    var total: CGFloat { widths.reduce(0, +) + gap * CGFloat(max(0, widths.count - 1)) }

    init(_ table: Block.Table, room: CGFloat, setting: Setting) {
        let n = table.columns, face = setting.cell, em = setting.table
        align = (0..<n).map { c in (c < table.align.count ? table.align[c] : nil) ?? .leading }
        gap = setting.isTight ? 12 : 16
        let wants = (0..<n).map { c in
            let f = c == 0 ? face.with(.semibold) : face
            let head = table.head.flatMap { c < $0.count ? setting.width($0[c], face: setting.smallHead) : nil } ?? 0
            return max(head, Self.telling(table.rows, c).map { setting.width($0, face: f) }.max() ?? 0) + 1
        }
        let free = room - gap * CGFloat(max(0, n - 1))
        // 짧은 칸은 제 폭만 갖고, 남는 폭은 글이 긴 칸들이 모자란 만큼씩 나눠 갖는다
        var least = wants.map { min(max($0, em), em * 4.5) }
        let sum = least.reduce(0, +)
        if setting.flat, sum > free { least = least.map { $0 * max(0.2, free / sum) } }
        let needs = zip(wants, least).map { max(0, min($0, em * 24) - $1) }, need = needs.reduce(0, +)
        let spare = max(0, free - least.reduce(0, +))
        widths = zip(least, needs).map { ($0 + (need > 0 ? spare * $1 / need : spare / CGFloat(max(1, n)))).rounded(.down) }
        shape = !setting.flat && sum > free ? .wide : .fit
    }

    /// 이 칸의 폭을 재 볼 글들. 긴 표를 다 재면 열릴 때 멈칫하므로, 여든 줄 뒤로는 토막마다 가장 길어 보이는 것만 고른다.
    private static func telling(_ rows: [[Inline]], _ c: Int) -> [Inline] {
        let cells = rows.prefix(80).compactMap { c < $0.count ? $0[c] : nil }, step = max(40, (rows.count - 80) / 6 + 1)
        return cells + stride(from: 80, to: rows.count, by: step).compactMap { from in
            rows[from..<min(from + step, rows.count)].lazy.compactMap { c < $0.count ? $0[c] : nil }.max { $0.breadth < $1.breadth }
        }
    }
}

nonisolated extension Inline {
    /// 재지 않고 어림한 폭. 한글 한 자는 40, 영어 한 자는 22.
    fileprivate var breadth: Int { pieces.reduce(0) { $0 + $1.text.utf8.count * 9 + $1.text.utf16.count * 13 } }
}
