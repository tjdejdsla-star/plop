import Foundation

/// 글자의 색과 꼴, 그리고 화면의 크기.
nonisolated extension Term.Machine {
    mutating func dress(_ order: Term.Order) {
        var i = 0
        while i < order.numbers.count {
            let n = order.value(i)
            switch n {
            case 0: plane.pen = bareLink
            case 1: plane.pen.style.insert(.bold)
            case 2: plane.pen.style.insert(.dim)
            case 3: plane.pen.style.insert(.italic)
            case 4: if order.isTied(i + 1), order.value(i + 1) == 0 { plane.pen.style.remove(.underline) } else { plane.pen.style.insert(.underline) }
            case 7: plane.pen.style.insert(.inverse)
            case 8: plane.pen.style.insert(.hidden)
            case 9: plane.pen.style.insert(.strike)
            case 21: plane.pen.style.insert(.underline)
            case 22: plane.pen.style.subtract([.bold, .dim])
            case 23: plane.pen.style.remove(.italic)
            case 24: plane.pen.style.remove(.underline)
            case 27: plane.pen.style.remove(.inverse)
            case 28: plane.pen.style.remove(.hidden)
            case 29: plane.pen.style.remove(.strike)
            case 38: if let ink = color(order, &i) { plane.pen.ink = ink }
            case 48: if let ink = color(order, &i) { plane.pen.paper = ink }
            case 58: _ = color(order, &i)
            default: paint(n)
            }
            i += 1
            while order.isTied(i) { i += 1 }
        }
    }

    /// 색을 되돌려도 링크는 이어진다.
    private var bareLink: Cell {
        var cell = Cell()
        cell.link = plane.pen.link
        return cell
    }

    private mutating func paint(_ n: Int) {
        switch n {
        case 30...37: plane.pen.ink = .table(n - 30)
        case 39: plane.pen.ink = .usual
        case 40...47: plane.pen.paper = .table(n - 40)
        case 49: plane.pen.paper = .usual
        case 90...97: plane.pen.ink = .table(n - 82)
        case 100...107: plane.pen.paper = .table(n - 92)
        default: break
        }
    }

    /// `38;5;n`, `38;2;r;g;b`, 그리고 `:` 로 이은 꼴(빛깔 자리가 하나 더 있을 때가 있다).
    private func color(_ order: Term.Order, _ i: inout Int) -> Term.Ink? {
        let isTied = order.isTied(i + 1)
        let kind = order.value(i + 1)
        if kind == 5 {
            let n = order.value(i + 2)
            i += isTied ? 1 : 2
            return .table(n)
        }
        guard kind == 2 else { return nil }
        var tied = 0
        while order.isTied(i + 1 + tied) { tied += 1 }
        let from = i + (tied >= 5 ? 3 : 2)
        let ink = Term.Ink.exact(order.value(from), order.value(from + 1), order.value(from + 2))
        i += isTied ? 1 : 4
        return ink
    }

    // MARK: 크기

    /// 창의 크기가 바뀌었다. 본래 화면의 글은 새 너비로 다시 나누고, 다른 화면은 앱이 스스로 다시 그린다.
    mutating func resize(_ columns: Int, _ rows: Int) {
        guard columns != self.columns || rows != self.rows, columns >= 2, rows >= 2 else { return }
        if modes.isOther {
            let other = plane
            if let main = aside { plane = main }
            refold(columns, rows)
            aside = plane
            plane = Self.cut(other, columns, rows)
        } else {
            refold(columns, rows)
        }
        (self.columns, self.rows) = (columns, rows)
        for y in 0..<rows { mark(y) }
    }

    private static func cut(_ plane: Term.Plane, _ columns: Int, _ rows: Int) -> Term.Plane {
        var new = plane
        new.strips = (0..<rows).map { y in fit(y < plane.strips.count ? plane.strips[y] : Term.Strip(columns), columns) }
        (new.x, new.y) = (min(plane.x, columns - 1), min(plane.y, rows - 1))
        (new.top, new.bottom, new.waits, new.kept) = (0, rows - 1, false, nil)
        return new
    }

    private static func fit(_ strip: Term.Strip, _ columns: Int) -> Term.Strip {
        var new = strip
        if new.cells.count > columns { new.cells.removeLast(new.cells.count - columns) }
        if new.cells.last?.style.contains(.wide) == true { new.cells[new.cells.count - 1] = Cell() }
        if new.cells.count < columns { new.cells.append(contentsOf: repeatElement(Cell(), count: columns - new.cells.count)) }
        return new
    }

    private mutating func refold(_ columns: Int, _ rows: Int) {
        let last = max(plane.y, plane.strips.lastIndex { $0.used > 0 } ?? 0)
        var folder = Folder(columns: columns, cursor: Term.Spot(line: past.count + plane.y, x: plane.x), top: past.count, clock: clock)
        let all = past + plane.strips[...last]
        if columns == self.columns { folder.out = all } else { folder.fold(all) }
        clock = folder.clock
        // 보던 첫 줄을 지키되, 커서가 있는 아래쪽이 잘리지 않게 한다
        let start = min(max(folder.top, folder.out.count - rows), folder.cursor.line)
        past = Array(folder.out[..<start])
        var new = Term.Plane(columns, rows)
        for (y, strip) in folder.out[start...].prefix(rows).enumerated() { new.strips[y] = Self.fit(strip, columns) }
        (new.x, new.y, new.pen) = (folder.cursor.x, min(folder.cursor.line - start, rows - 1), plane.pen)
        if var kept = plane.kept {
            (kept.x, kept.y) = (new.x, new.y)
            new.kept = kept
        }
        plane = new
    }

    /// 이어진 줄을 붙였다가 새 너비로 나눈다.
    private struct Folder {
        let columns: Int
        var cursor: Term.Spot
        var top: Int
        var clock: Int
        var out: [Term.Strip] = []

        mutating func fold(_ strips: [Term.Strip]) {
            out.reserveCapacity(strips.count)
            var (words, i) = ([Cell](), 0)
            var (newTop, newCursor): (Int?, Term.Spot?)
            while i < strips.count {
                words.removeAll(keepingCapacity: true)
                var mark: Int?
                let first = i
                repeat {
                    if i == cursor.line { mark = words.count + cursor.x }
                    words.append(contentsOf: strips[i].wraps ? strips[i].cells[...] : strips[i].cells[..<strips[i].used])
                    if words.last?.style.contains(.gap) == true { words.removeLast() }
                    i += 1
                } while strips[i - 1].wraps && i < strips.count
                if newTop == nil, i > top { newTop = out.count + (top - first) }
                if let at = cut(words, mark) { newCursor = at }
            }
            cursor = newCursor ?? Term.Spot(line: out.count - 1, x: 0)
            top = min(newTop ?? 0, out.count - 1)
        }

        /// 이어 붙인 글을 나눠 담는다. 답은 커서가 앉은 자리.
        private mutating func cut(_ words: [Cell], _ mark: Int?) -> Term.Spot? {
            var (from, found): (Int, Term.Spot?) = (0, nil)
            repeat {
                var to = min(from + columns, words.count)
                // 두 칸 글자가 두 줄에 걸치지 않게
                if to < words.count, words[to].style.contains(.tail) { to -= 1 }
                var strip = Term.Strip(cells: Array(words[from..<to]), wraps: to < words.count)
                if strip.wraps, strip.cells.count < columns { strip.cells.append(Term.Strip.gap) }
                clock += 1
                strip.stamp = clock
                if let mark, mark >= from, mark < to || to == words.count { found = Term.Spot(line: out.count, x: min(mark - from, columns - 1)) }
                out.append(strip)
                from = to
            } while from < words.count
            return found
        }
    }
}
