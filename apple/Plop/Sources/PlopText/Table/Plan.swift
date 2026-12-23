import SwiftUI

/// 표를 놓는 법. 칸마다 글의 폭을 재어 화면에 맞는 꼴을 고른다.
nonisolated struct TablePlan: Equatable, Sendable {
    enum Shape: Sendable {
        /// 모든 칸이 들어간다
        case fit
        /// 옆으로 굴리고 첫 칸은 붙박는다
        case wide
        /// 한 줄이 카드 하나가 된다
        case cards
    }

    var shape: Shape
    var widths: [CGFloat]
    var align: [Block.Table.Align]
    /// 칸 사이
    var gap: CGFloat

    var total: CGFloat { widths.reduce(0, +) + gap * CGFloat(max(0, widths.count - 1)) }

    init(_ table: Block.Table, room: CGFloat, setting: Setting) {
        let n = table.columns, face = setting.cell
        let numbers = (0..<n).map { c in Self.isNumeric(table.rows.lazy.map { c < $0.count ? $0[c].plain : "" }) }
        align = (0..<n).map { (c: Int) -> Block.Table.Align in (c < table.align.count ? table.align[c] : nil) ?? (numbers[c] ? .trailing : .leading) }
        gap = (setting.table * (room < 480 ? 1.1 : 1.6)).rounded()

        // 넓은 표는 앞의 줄들만 재어도 폭이 나온다
        let head = setting.smallHead, seen = table.rows.prefix(80)
        var wants = [CGFloat](repeating: 0, count: n), needs = wants
        for c in 0..<n {
            let f = c == 0 ? face.with(.medium) : face
            for row in seen where c < row.count {
                wants[c] = max(wants[c], setting.width(row[c], face: f))
                needs[c] = max(needs[c], setting.longestWord(row[c], face: f))
            }
            if let h = table.head, c < h.count {
                wants[c] = max(wants[c], setting.width(h[c], face: head))
                needs[c] = max(needs[c], min(setting.longestWord(h[c], face: head), setting.table * 8))
            }
            wants[c] = max(wants[c], setting.table)
            // 숫자와 짧은 말은 줄을 바꾸지 않는다
            if numbers[c] || wants[c] <= setting.table * 6 { needs[c] = wants[c] } else { needs[c] = min(max(needs[c], setting.table * 6), setting.table * 14) }
        }
        let free = room - gap * CGFloat(max(0, n - 1))
        (shape, widths) = Self.choose(wants: wants, needs: needs, free: free, table: table, em: setting.table, flat: setting.flat)
    }

    private static func choose(wants: [CGFloat], needs: [CGFloat], free: CGFloat, table: Block.Table, em: CGFloat, flat: Bool) -> (Shape, [CGFloat]) {
        let want = wants.reduce(0, +), n = wants.count
        if want <= free {
            // 남는 폭은 고루 나누되, 칸이 몇 안 되면 서로 남남처럼 멀어지지 않게 제 폭에서 끝낸다
            let share = (free - want) / CGFloat(max(1, n)), most = em * 6
            let spare = share <= most || want + most * CGFloat(n) > free * 0.7 ? share : most
            return (.fit, wants.map { ($0 + spare).rounded(.down) })
        }
        let long = wants.indices.filter { wants[$0] > needs[$0] }
        let fixed = wants.indices.filter { wants[$0] <= needs[$0] }.reduce(0) { $0 + wants[$1] }
        let share = long.isEmpty ? 0 : (free - fixed) / CGFloat(long.count)
        // 좁은 화면에서 긴 글이 든 칸이 둘 이상이면 한 칸에 몇 글자씩 끊기는 것보다 카드가 읽기 좋다
        let wordy = wants.count { $0 > em * 13 }, narrow = free < 460 && table.head != nil && n >= 2 && table.rows.count <= 40
        let tight = narrow && wordy >= 2 && share < em * 10.5
        if needs.reduce(0, +) <= free, flat || (share >= em * 7 && !tight) { return (.fit, shrink(wants, needs, to: free)) }
        if flat || (narrow && wordy > 0) { return (.cards, wants) }
        return (.wide, wants.map { min($0, em * 18).rounded(.up) })
    }

    /// 넓은 칸부터 같은 폭까지 깎는다.
    private static func shrink(_ wants: [CGFloat], _ needs: [CGFloat], to free: CGFloat) -> [CGFloat] {
        var low: CGFloat = 0, high = wants.max() ?? 0
        for _ in 0..<24 {
            let cap = (low + high) / 2
            if zip(wants, needs).reduce(0, { $0 + max($1.1, min($1.0, cap)) }) > free { high = cap } else { low = cap }
        }
        return zip(wants, needs).map { max($1, min($0, low)).rounded(.down) }
    }

    /// 숫자 칸인가. "1,200", "₩3,000", "12%", "-0.4", "240명", "3.2 MB"
    static func isNumeric(_ cells: some Sequence<String>) -> Bool {
        var yes = 0, all = 0
        for cell in cells.prefix(80) {
            let text = cell.trimmed
            guard !text.isEmpty, text != "-", text != "—", text != "–" else { continue }
            all += 1
            if isNumber(text) { yes += 1 }
        }
        return all > 0 && Double(yes) >= Double(all) * 0.8
    }

    private static func isNumber(_ text: Substring) -> Bool {
        var rest = text.drop { "+-−±~≈<>≤≥▲▼₩$€¥£ ".contains($0) }
        let digits = rest.prefix { $0.isNumber || $0 == "," || $0 == "." || $0 == ":" }
        guard digits.contains(where: \.isNumber) else { return false }
        rest = rest.dropFirst(digits.count).trimmed
        return rest.count <= 4 && !rest.contains { $0.isNumber || $0 == "-" || $0 == "." }
    }
}
