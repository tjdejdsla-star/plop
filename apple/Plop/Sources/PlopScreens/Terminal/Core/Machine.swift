import Foundation

nonisolated extension Term {
    /// 셸이 켜고 끄는 것들.
    struct Modes: Equatable, Sendable {
        enum Mouse: Sendable { case none, press, drag, move }

        /// 화살표를 앱의 글쇠로 보낸다.
        var arrows = false
        var keypad = false
        var wraps = true
        var inserts = false
        var origin = false
        var shows = true
        /// 되감을 것이 없는 다른 화면(vim, less).
        var isOther = false
        var mouse = Mouse.none
        /// 마우스 자리를 숫자로 보낸다. 넓은 화면은 이것이 있어야 한다.
        var exact = false
        var focus = false
        /// 붙여 넣은 글을 감싸서 보낸다.
        var wrapsPaste = false
        /// 다 그릴 때까지 화면을 바꾸지 않는다.
        var holds = false
        var newline = false
    }

    enum Caret: Sendable { case block, line, bar }

    /// 화면 하나. 앱이 다른 화면을 쓰는 동안 본래 것은 치워 둔다.
    struct Plane: Sendable {
        var strips: [Strip]
        var x = 0
        var y = 0
        /// 줄 끝까지 찼다. 다음 글자가 와야 줄을 바꾼다.
        var waits = false
        var pen = Cell()
        /// 구르는 자리의 첫 줄과 마지막 줄.
        var top = 0
        var bottom: Int
        var kept: Kept?

        struct Kept: Sendable { var x, y: Int, pen: Cell, origin: Bool, sets: [Bool], slot: Int }

        init(_ columns: Int, _ rows: Int) {
            strips = Array(repeating: Strip(columns), count: rows)
            bottom = rows - 1
        }
    }

    /// 터미널의 화면. 글과 시킴을 받아 칸을 채운다.
    struct Machine: Sendable {
        static let deepest = 10_000

        var columns: Int
        var rows: Int
        var plane: Plane
        /// 다른 화면을 쓰는 동안 치워 둔 본래 화면.
        var aside: Plane?
        /// 위로 밀려 올라간 줄.
        var past: [Strip] = []
        /// 너무 오래되어 버린 줄 수. 줄의 번호가 바뀌지 않게 센다.
        var dropped = 0
        var modes = Modes()
        var caret = Caret.block
        /// 셸이 물은 것의 답. 가져가면 비워진다.
        private(set) var answers = ""
        /// 셸이 바탕색을 물으면 알려 줄 글자색과 바탕색.
        var ground: (ink: UInt32, paper: UInt32) = (0, 0xFFFFFF)
        /// 여러 글자가 합쳐진 칸들과 링크들. 0 번은 비워 둔다.
        private(set) var joined: [String] = [""]
        private(set) var links: [String] = [""]
        private var joinedAt: [String: UInt32] = [:]
        private var tabs: Set<Int> = []
        private var sets = [false, false]
        private var slot = 0
        var clock = 0
        private var last: Unicode.Scalar = " "
        /// 다음 글자가 앞 글자에 붙는다(이모지를 잇는 글자 뒤, 국기의 앞 절반 뒤).
        private var glues = false

        init(columns: Int, rows: Int) {
            (self.columns, self.rows) = (columns, rows)
            plane = Plane(columns, rows)
            tabs = Self.stops(columns)
        }

        static func stops(_ columns: Int) -> Set<Int> { Set(stride(from: 8, to: max(columns, 500), by: 8)) }

        /// 화면 첫 줄의 번호.
        var base: Int { dropped + past.count }

        mutating func takeAnswers() -> String {
            defer { answers = "" }
            return answers
        }

        mutating func answer(_ text: String) { answers += text }

        mutating func mark(_ y: Int) {
            clock += 1
            plane.strips[y].stamp = clock
        }

        // MARK: 글자

        mutating func put(_ run: Slice<UnsafeBufferPointer<UInt8>>) {
            if sets[slot] || modes.inserts || glues {
                for byte in run { put(Unicode.Scalar(byte)) }
                return
            }
            var at = run.startIndex
            while at < run.endIndex {
                if plane.waits { fold() }
                let (x, y) = (plane.x, plane.y)
                let count = min(columns - x, run.endIndex - at)
                mend(y, x, x + count)
                var cell = plane.pen
                plane.strips[y].cells.withUnsafeMutableBufferPointer { cells in
                    for k in 0..<count {
                        cell.code = UInt32(run[at + k])
                        cells[x + k] = cell
                    }
                }
                mark(y)
                at += count
                advance(count)
            }
            last = Unicode.Scalar(run[run.endIndex - 1])
        }

        mutating func put(_ scalar: Unicode.Scalar) {
            let scalar = sets[slot] ? Self.drawn(scalar) : scalar
            let width = Term.columns(of: scalar)
            if width == 0 || glues {
                attach(scalar)
                return
            }
            if modes.wraps, !plane.waits, width > columns - plane.x { plane.strips[plane.y].cells[columns - 1] = Term.Strip.gap }
            if modes.wraps, plane.waits || width > columns - plane.x { fold() }
            if width > columns - plane.x { plane.x = columns - width }
            let (x, y) = (plane.x, plane.y)
            if modes.inserts { push(width) }
            mend(y, x, x + width)
            var cell = plane.pen
            cell.code = scalar.value
            if width == 2 {
                var tail = cell
                tail.code = 32
                tail.style.insert(.tail)
                plane.strips[y].cells[x + 1] = tail
                cell.style.insert(.wide)
            }
            plane.strips[y].cells[x] = cell
            mark(y)
            advance(width)
            last = scalar
            glues = (0x1F1E6...0x1F1FF).contains(scalar.value)
        }

        /// 앞 글자에 붙인다.
        private mutating func attach(_ scalar: Unicode.Scalar) {
            glues = scalar.value == 0x200D
            var x = plane.waits ? plane.x : plane.x - 1
            guard x >= 0 else { return }
            if plane.strips[plane.y].cells[x].style.contains(.tail), x > 0 { x -= 1 }
            let whole = (word(plane.strips[plane.y].cells[x]) + String(scalar)).precomposedStringWithCanonicalMapping
            let scalars = whole.unicodeScalars
            // 끝없이 붙는 글자가 표를 채우지 않게
            guard scalars.count <= 16 else { return }
            plane.strips[plane.y].cells[x].code = scalars.count == 1 ? scalars[scalars.startIndex].value : keep(whole)
            mark(plane.y)
        }

        private mutating func keep(_ word: String) -> UInt32 {
            if let at = joinedAt[word] { return Cell.joined | at }
            guard joined.count < 100_000 else { return 0xFFFD }
            joined.append(word)
            joinedAt[word] = UInt32(joined.count - 1)
            return Cell.joined | UInt32(joined.count - 1)
        }

        func word(_ cell: Cell) -> String { Term.word(cell, joined) }

        private mutating func advance(_ count: Int) {
            plane.x += count
            if plane.x >= columns {
                plane.x = columns - 1
                plane.waits = modes.wraps
            }
        }

        private mutating func fold() {
            plane.strips[plane.y].wraps = true
            plane.x = 0
            down()
        }

        /// 두 칸 글자의 한쪽만 덮어쓰면 남은 쪽을 비운다.
        mutating func mend(_ y: Int, _ from: Int, _ to: Int) {
            if from > 0, from < columns, plane.strips[y].cells[from].style.contains(.tail) { plane.strips[y].cells[from - 1] = Cell() }
            if to < columns, plane.strips[y].cells[to].style.contains(.tail) { plane.strips[y].cells[to] = Cell() }
        }

        /// 같은 글자를 되풀이한다.
        mutating func again(_ count: Int) { for _ in 0..<min(count, columns * rows) { put(last) } }

        // MARK: 줄 그림 글자

        private static let drawings = Array("◆▒␉␌␍␊°±␤␋┘┐┌└┼⎺⎻─⎼⎽├┤┴┬│≤≥π≠£·".unicodeScalars)
        private static func drawn(_ scalar: Unicode.Scalar) -> Unicode.Scalar {
            (0x60...0x7E).contains(scalar.value) ? drawings[Int(scalar.value) - 0x60] : scalar
        }

        mutating func draws(_ slot: Int, lines: Bool) { sets[slot] = lines }

        // MARK: 줄 옮기기

        mutating func control(_ byte: UInt8) {
            switch byte {
            case 0x08: move(to: plane.x - 1, plane.y)
            case 0x09: tab(1)
            case 0x0A...0x0C:
                if modes.newline { plane.x = 0 }
                down()
            case 0x0D: move(to: 0, plane.y)
            case 0x0E: slot = 1
            case 0x0F: slot = 0
            default: break
            }
        }

        mutating func move(to x: Int, _ y: Int) {
            plane.x = min(max(0, x), columns - 1)
            plane.y = min(max(0, y), rows - 1)
            plane.waits = false
            glues = false
        }

        mutating func tab(_ count: Int) {
            var x = plane.x
            for _ in 0..<min(abs(count), columns) {
                let step = count > 0 ? 1 : -1
                repeat { x += step } while x > 0 && x < columns - 1 && !tabs.contains(x)
            }
            move(to: x, plane.y)
        }

        mutating func setTab() { tabs.insert(plane.x) }
        mutating func clearTabs(all: Bool) { if all { tabs = [] } else { tabs.remove(plane.x) } }

        mutating func down() {
            plane.waits = false
            glues = false
            if plane.y == plane.bottom { rise(1) } else if plane.y < rows - 1 { plane.y += 1 }
        }

        mutating func up() {
            plane.waits = false
            if plane.y == plane.top { sink(1) } else if plane.y > 0 { plane.y -= 1 }
        }

        // MARK: 자리 기억하기

        mutating func save() {
            plane.kept = Plane.Kept(x: plane.x, y: plane.y, pen: plane.pen, origin: modes.origin, sets: sets, slot: slot)
        }

        mutating func restore() {
            let kept = plane.kept ?? Plane.Kept(x: 0, y: 0, pen: Cell(), origin: false, sets: [false, false], slot: 0)
            move(to: kept.x, kept.y)
            (plane.pen, modes.origin, sets, slot) = (kept.pen, kept.origin, kept.sets, kept.slot)
        }

        mutating func reset() {
            let ground = ground
            let (past, dropped, clock) = (past, dropped, clock)
            self = Machine(columns: columns, rows: rows)
            (self.past, self.dropped, self.clock, self.ground) = (past, dropped, clock, ground)
            for y in 0..<rows { mark(y) }
        }

        // MARK: 창 이름 자리로 오는 것

        mutating func tell(_ text: String) {
            let parts = text.split(separator: ";", maxSplits: 1, omittingEmptySubsequences: false)
            guard parts.count == 2 else { return }
            switch parts[0] {
            case "8":
                let url = parts[1].split(separator: ";", maxSplits: 1, omittingEmptySubsequences: false).last.map(String.init) ?? ""
                plane.pen.link = url.isEmpty ? 0 : keep(link: url)
            case "10" where parts[1] == "?": answer("\u{1B}]10;\(Self.told(ground.ink))\u{1B}\\")
            case "11" where parts[1] == "?": answer("\u{1B}]11;\(Self.told(ground.paper))\u{1B}\\")
            default: break
            }
        }

        private mutating func keep(link: String) -> UInt16 {
            if let at = links.lastIndex(of: link) { return UInt16(at) }
            guard links.count < Int(UInt16.max) else { return 0 }
            links.append(link)
            return UInt16(links.count - 1)
        }

        private static func told(_ color: UInt32) -> String {
            let parts = [color >> 16 & 0xFF, color >> 8 & 0xFF, color & 0xFF].map { String(format: "%02x%02x", $0, $0) }
            return "rgb:" + parts.joined(separator: "/")
        }
    }

    static func word(_ cell: Cell, _ joined: [String]) -> String {
        if cell.code & Cell.joined != 0 {
            let at = Int(cell.code & ~Cell.joined)
            return at < joined.count ? joined[at] : " "
        }
        return Unicode.Scalar(cell.code).map(String.init) ?? " "
    }
}
