import Foundation

/// 쉼표나 탭으로 나눈 표(csv)를 글의 표로 바꾼다. 표가 아니면 nil.
nonisolated enum Commas {
    static func table(_ text: String) -> String? {
        let head = text.prefix { !$0.isNewline }
        let mark: Character = head.contains("\t") ? "\t" : ","
        // "가, 나, 다" 처럼 쉼표 뒤를 띄운 것은 글이다
        guard head.contains(mark), !head.contains(", ") else { return nil }
        var rows = rows(text, mark)
        let wide = rows[0].count
        guard rows.count > 1, wide > 1, rows.dropLast(rows.count > 2 ? 1 : 0).allSatisfy({ $0.count == wide }), rows.last.map({ $0.count <= wide }) ?? false
        else { return nil }
        // 맨 끝 줄은 미리보기에서 잘렸을 수 있다
        rows[rows.count - 1] += Array(repeating: "", count: wide - rows[rows.count - 1].count)
        rows.insert(Array(repeating: "---", count: wide), at: 1)
        return rows.map { "| " + $0.joined(separator: " | ") + " |" }.joined(separator: "\n")
    }

    private static func rows(_ text: String, _ mark: Character) -> [[String]] {
        var rows: [[String]] = [], row: [String] = [], cell = "", quoted = false
        func close() {
            row.append(cell.replacing("|", with: "\\|").trimmingCharacters(in: .whitespaces))
            cell = ""
        }
        for letter in text {
            switch letter {
            case "\"": quoted.toggle()
            case mark where !quoted: close()
            case _ where letter.isNewline && !quoted:
                close()
                if row.contains(where: { !$0.isEmpty }) { rows.append(row) }
                row = []
            default: cell.append(letter.isNewline ? " " : letter)
            }
        }
        close()
        if row.contains(where: { !$0.isEmpty }) { rows.append(row) }
        return rows.isEmpty ? [[]] : rows
    }
}
