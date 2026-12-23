import Foundation

/// `ESC [` 로 온 시킴을 따른다.
nonisolated extension Term.Machine {
    typealias Cell = Term.Cell

    mutating func obey(_ order: Term.Order) {
        let last = Character(Unicode.Scalar(order.last))
        switch (order.mark, order.middle) {
        case (0, 0): plain(last, order)
        case (UInt8(ascii: "?"), 0): asked(last, order)
        case (UInt8(ascii: ">"), 0): if last == "c" { answer("\u{1B}[>0;10;1c") }
        case (0, UInt8(ascii: "!")): if last == "p" { soften() }
        case (0, UInt8(ascii: " ")): if last == "q" { shape(order.value(0)) }
        case (UInt8(ascii: "?"), UInt8(ascii: "$")): if last == "p" { report(order.value(0)) }
        default: break
        }
    }

    private mutating func plain(_ last: Character, _ order: Term.Order) {
        let n = order.count()
        switch last {
        case "A": move(to: plane.x, max(plane.y - n, plane.y >= plane.top ? plane.top : 0))
        case "B", "e": move(to: plane.x, min(plane.y + n, plane.y <= plane.bottom ? plane.bottom : rows - 1))
        case "C", "a": move(to: plane.x + n, plane.y)
        case "D": move(to: plane.x - n, plane.y)
        case "E": move(to: 0, min(plane.y + n, plane.bottom))
        case "F": move(to: 0, max(plane.y - n, plane.top))
        case "G", "`": move(to: n - 1, plane.y)
        case "H", "f": go(to: order.count(1) - 1, n - 1)
        case "I": tab(n)
        case "Z": tab(-n)
        case "d": go(to: plane.x, n - 1)
        case "J": wipe(screen: order.value(0))
        case "K": wipe(line: order.value(0))
        case "m": dress(order)
        default: edit(last, order)
        }
    }

    private mutating func edit(_ last: Character, _ order: Term.Order) {
        let n = order.count()
        switch last {
        case "@": push(n)
        case "P": pull(n)
        case "X": blank(plane.y, plane.x..<min(plane.x + n, columns))
        case "L": within { $0.sink(n) }
        case "M": within { $0.rise(n) }
        case "S": rise(n)
        case "T": sink(n)
        case "b": again(n)
        case "g": clearTabs(all: order.value(0) == 3)
        case "h", "l": set(order, last == "h")
        case "r": region(order.count() - 1, order.value(1) == 0 ? rows - 1 : order.value(1) - 1)
        case "s": save()
        case "u": restore()
        case "c": answer("\u{1B}[?62;22c")
        case "n": report(state: order.value(0))
        default: break
        }
    }

    private mutating func report(state: Int) {
        switch state {
        case 5: answer("\u{1B}[0n")
        case 6: answer("\u{1B}[\(plane.y - (modes.origin ? plane.top : 0) + 1);\(plane.x + 1)R")
        default: break
        }
    }

    /// 구르는 자리를 기준으로 삼으면 줄은 그 자리의 첫 줄부터 센다.
    private mutating func go(to x: Int, _ y: Int) {
        move(to: x, modes.origin ? min(y + plane.top, plane.bottom) : y)
    }

    private mutating func region(_ top: Int, _ bottom: Int) {
        let bottom = min(bottom, rows - 1)
        guard top < bottom else { return }
        (plane.top, plane.bottom) = (top, bottom)
        go(to: 0, 0)
    }

    // MARK: 지우기와 밀기

    /// 지운 자리는 지금 붓의 바탕색을 띤다.
    private var bare: Cell {
        var cell = Cell()
        cell.paper = plane.pen.paper
        return cell
    }

    mutating func blank(_ y: Int, _ range: Range<Int>) {
        guard !range.isEmpty else { return }
        mend(y, range.lowerBound, range.upperBound)
        let bare = bare
        for x in range { plane.strips[y].cells[x] = bare }
        if range.upperBound == columns { plane.strips[y].wraps = false }
        mark(y)
    }

    private mutating func wipe(line how: Int) {
        plane.waits = false
        switch how {
        case 0: blank(plane.y, plane.x..<columns)
        case 1: blank(plane.y, 0..<plane.x + 1)
        case 2: blank(plane.y, 0..<columns)
        default: break
        }
    }

    private mutating func wipe(screen how: Int) {
        plane.waits = false
        switch how {
        case 0:
            blank(plane.y, plane.x..<columns)
            for y in plane.y + 1..<max(rows, plane.y + 1) { blank(y, 0..<columns) }
        case 1:
            for y in 0..<plane.y { blank(y, 0..<columns) }
            blank(plane.y, 0..<plane.x + 1)
        case 2: for y in 0..<rows { blank(y, 0..<columns) }
        case 3 where !modes.isOther:
            dropped += past.count
            past.removeAll()
        default: break
        }
    }

    /// 커서부터 오른쪽으로 민다.
    mutating func push(_ count: Int) {
        let (x, y) = (plane.x, plane.y)
        let count = min(count, columns - x)
        mend(y, x, columns)
        plane.strips[y].cells.removeLast(count)
        plane.strips[y].cells.insert(contentsOf: repeatElement(bare, count: count), at: x)
        halve(y, columns - 1)
        mark(y)
    }

    private mutating func pull(_ count: Int) {
        let (x, y) = (plane.x, plane.y)
        let count = min(count, columns - x)
        mend(y, x, x + count)
        plane.strips[y].cells.removeSubrange(x..<x + count)
        plane.strips[y].cells.append(contentsOf: repeatElement(bare, count: count))
        plane.waits = false
        mark(y)
    }

    /// 뒤칸이 밀려 나간 두 칸 글자를 지운다.
    private mutating func halve(_ y: Int, _ x: Int) {
        if plane.strips[y].cells[x].style.contains(.wide) { plane.strips[y].cells[x] = Cell() }
    }

    /// 줄 넣기와 빼기는 커서 아래에서만, 구르는 자리 안에서만 한다.
    private mutating func within(_ act: (inout Self) -> Void) {
        guard plane.y >= plane.top, plane.y <= plane.bottom else { return }
        let top = plane.top
        plane.top = plane.y
        act(&self)
        plane.top = top
        plane.x = 0
    }

    /// 구르는 자리를 위로 민다. 화면 맨 위로 밀려난 줄은 되감아 볼 수 있게 남긴다.
    mutating func rise(_ count: Int) {
        let (top, bottom) = (plane.top, plane.bottom)
        let count = min(count, bottom - top + 1)
        if top == 0, !modes.isOther {
            for strip in plane.strips[0..<count] {
                var kept = Term.Strip(cells: strip.wraps ? strip.cells : Array(strip.cells[..<strip.used]), wraps: strip.wraps)
                kept.stamp = strip.stamp
                past.append(kept)
            }
            // 한 줄마다 앞을 당기지 않게 모아서 버린다
            if past.count > Self.deepest + 1000 {
                let old = past.count - Self.deepest
                past.removeFirst(old)
                dropped += old
            }
        }
        plane.strips.removeSubrange(top..<top + count)
        plane.strips.insert(contentsOf: repeatElement(Term.Strip(columns, bare), count: count), at: bottom - count + 1)
        for y in bottom - count + 1...bottom { mark(y) }
    }

    mutating func sink(_ count: Int) {
        let (top, bottom) = (plane.top, plane.bottom)
        let count = min(count, bottom - top + 1)
        plane.strips.removeSubrange(bottom - count + 1...bottom)
        plane.strips.insert(contentsOf: repeatElement(Term.Strip(columns, bare), count: count), at: top)
        for y in top..<top + count { mark(y) }
    }

    mutating func fillWithE() {
        var cell = Cell()
        cell.code = 69
        for y in 0..<rows {
            plane.strips[y].cells = Array(repeating: cell, count: columns)
            mark(y)
        }
        move(to: 0, 0)
    }

    // MARK: 켜고 끄기

    private mutating func set(_ order: Term.Order, _ on: Bool) {
        for n in order.numbers {
            if n == 4 { modes.inserts = on }
            if n == 20 { modes.newline = on }
        }
    }

    private mutating func asked(_ last: Character, _ order: Term.Order) {
        switch last {
        case "h", "l": for n in order.numbers { set(asked: n, last == "h") }
        case "J": wipe(screen: order.value(0))
        case "K": wipe(line: order.value(0))
        case "n": if order.value(0) == 6 { answer("\u{1B}[?\(plane.y + 1);\(plane.x + 1)R") }
        default: break
        }
    }

    private mutating func set(asked mode: Int, _ on: Bool) {
        switch mode {
        case 1: modes.arrows = on
        case 6:
            modes.origin = on
            go(to: 0, 0)
        case 7: modes.wraps = on
        case 25: modes.shows = on
        case 9, 1000: modes.mouse = on ? .press : .none
        case 1002: modes.mouse = on ? .drag : .none
        case 1003: modes.mouse = on ? .move : .none
        case 1004: modes.focus = on
        case 1006: modes.exact = on
        case 47, 1047: other(on)
        case 1048: if on { save() } else { restore() }
        case 1049:
            if on { save() }
            other(on)
            if !on { restore() }
        case 2004: modes.wrapsPaste = on
        case 2026: modes.holds = on
        default: break
        }
    }

    /// 켜고 끄는 것 가운데 무엇을 아는지 묻는 앱이 있다. 모르면 0.
    private mutating func report(_ mode: Int) {
        let on: Bool? =
            switch mode {
            case 1: modes.arrows
            case 6: modes.origin
            case 7: modes.wraps
            case 25: modes.shows
            case 1000: modes.mouse == .press
            case 1002: modes.mouse == .drag
            case 1003: modes.mouse == .move
            case 1004: modes.focus
            case 1006: modes.exact
            case 1049: modes.isOther
            case 2004: modes.wrapsPaste
            case 2026: modes.holds
            default: nil
            }
        answer("\u{1B}[?\(mode);\(on.map { $0 ? 1 : 2 } ?? 0)$y")
    }

    /// 다른 화면으로 가거나 돌아온다.
    private mutating func other(_ on: Bool) {
        guard on != modes.isOther else { return }
        modes.isOther = on
        if on {
            aside = plane
            var new = Term.Plane(columns, rows)
            (new.x, new.y, new.pen) = (plane.x, plane.y, plane.pen)
            plane = new
        } else if let main = aside {
            plane = main
            aside = nil
        }
        for y in 0..<rows { mark(y) }
    }

    private mutating func soften() {
        modes.inserts = false
        modes.origin = false
        modes.wraps = true
        modes.shows = true
        modes.arrows = false
        modes.keypad = false
        plane.pen = Cell()
        (plane.top, plane.bottom, plane.kept) = (0, rows - 1, nil)
    }

    private mutating func shape(_ n: Int) {
        caret = n == 3 || n == 4 ? .line : n == 5 || n == 6 ? .bar : .block
    }
}
