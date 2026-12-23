import Foundation

/// 터미널의 화면 계산. 화면을 모르고 어느 스레드에서나 돈다.
nonisolated enum Term {}

nonisolated extension Term {
    /// 글자 한 칸. 큰 글이 쏟아져도 가볍게 옮기려고 16바이트에 모두 담는다.
    struct Cell: Equatable, Sendable {
        /// 글자의 번호. `joined` 가 붙었으면 여러 글자가 합쳐진 것이고 나머지는 표의 자리다.
        var code: UInt32 = 32
        var ink = Ink.usual
        var paper = Ink.usual
        var style: Style = []
        /// 글에 붙어 온 링크의 자리. 없으면 0.
        var link: UInt16 = 0

        static let joined: UInt32 = 0x8000_0000

        /// 글도 바탕도 없는 칸인가. 줄 끝의 이런 칸은 버린다. 두 칸 글자의 뒤칸은 비어 보여도 글자의 반이다.
        var isBlank: Bool { code == 32 && paper == .usual && style.isDisjoint(with: [.inverse, .underline, .tail]) }
    }

    struct Style: OptionSet, Sendable {
        let rawValue: UInt16
        static let bold = Style(rawValue: 1)
        static let dim = Style(rawValue: 2)
        static let italic = Style(rawValue: 4)
        static let underline = Style(rawValue: 8)
        static let inverse = Style(rawValue: 16)
        static let hidden = Style(rawValue: 32)
        static let strike = Style(rawValue: 64)
        /// 두 칸을 쓰는 글자의 앞칸과 뒤칸.
        static let wide = Style(rawValue: 128)
        static let tail = Style(rawValue: 256)
        /// 두 칸 글자가 들어가지 않아 줄 끝에 남은 빈칸. 글이 아니다.
        static let gap = Style(rawValue: 512)
        /// 글로 읽지 않는 칸.
        static let silent: Style = [.tail, .gap]
    }

    /// 색 하나: 바탕색 그대로, 표의 번호, 또는 정해진 색.
    struct Ink: Equatable, Hashable, Sendable {
        let raw: UInt32
        static let usual = Ink(raw: 0)
        static func table(_ n: Int) -> Ink { Ink(raw: 0x0100_0000 | UInt32(n & 0xFF)) }
        static func exact(_ r: Int, _ g: Int, _ b: Int) -> Ink { Ink(raw: 0x0200_0000 | UInt32(r & 0xFF) << 16 | UInt32(g & 0xFF) << 8 | UInt32(b & 0xFF)) }

        var number: Int? { raw >> 24 == 1 ? Int(raw & 0xFF) : nil }
        var rgb: UInt32? { raw >> 24 == 2 ? raw & 0xFF_FFFF : nil }
    }

    /// 화면의 한 줄.
    struct Strip: Sendable {
        var cells: [Cell]
        /// 자리가 모자라 다음 줄로 이어졌나. 너비가 바뀌면 이어 붙인다.
        var wraps = false
        /// 고칠 때마다 바뀌는 도장. 그린 그림을 다시 써도 되는지 이것으로 안다.
        var stamp = 0

        init(_ columns: Int, _ blank: Cell = Cell()) { cells = Array(repeating: blank, count: columns) }
        static let gap = {
            var cell = Cell()
            cell.style = .gap
            return cell
        }()

        init(cells: [Cell], wraps: Bool) { (self.cells, self.wraps) = (cells, wraps) }

        /// 글이 있는 데까지의 칸 수.
        var used: Int { (cells.lastIndex { !$0.isBlank } ?? -1) + 1 }
    }

    /// 글 가운데의 한 자리. 줄은 처음부터 센 번호라 글이 밀려 올라가도 그대로다.
    struct Spot: Comparable, Hashable, Sendable {
        var line: Int
        var x: Int
        static func < (a: Spot, b: Spot) -> Bool { (a.line, a.x) < (b.line, b.x) }
    }

    /// 이어진 글의 앞과 뒤(뒤는 들지 않는다).
    struct Span: Hashable, Sendable {
        var from: Spot
        var to: Spot
        var isEmpty: Bool { from >= to }

        /// 그 줄에서 차지하는 칸.
        func columns(on line: Int, of width: Int) -> Range<Int>? {
            guard line >= from.line, line <= to.line else { return nil }
            let left = line == from.line ? from.x : 0
            let right = min(line == to.line ? to.x : width, width)
            return left < right ? left..<right : nil
        }
    }

    private static let wide: [ClosedRange<UInt32>] = [
        0x2E80...0x303E, 0x3041...0x33FF, 0xA000...0xA4CF, 0xF900...0xFAFF, 0xFE30...0xFE6F, 0xFF00...0xFF60, 0xFFE0...0xFFE6,
        0x1F300...0x1F64F, 0x20000...0x3FFFD,
    ]

    /// 글자가 차지하는 칸. 0 은 앞 글자에 붙는 것이다.
    static func columns(of scalar: Unicode.Scalar) -> Int {
        let code = scalar.value
        if code < 0x300 { return code == 0xAD ? 0 : 1 }
        // 한글과 한자가 거의 모두라 먼저 가린다
        if (0xAC00...0xD7A3).contains(code) || (0x3400...0x9FFF).contains(code) { return 2 }
        if (0x1100...0x115F).contains(code) || (0xA960...0xA97C).contains(code) { return 2 }
        // 풀어 쓴 한글의 가운뎃소리와 끝소리는 첫소리 칸에 모인다(Mac 의 파일 이름이 이렇게 온다)
        if (0x1160...0x11FF).contains(code) || (0xD7B0...0xD7FB).contains(code) { return 0 }
        if (0xFE00...0xFE0F).contains(code) || (0x1F3FB...0x1F3FF).contains(code) { return 0 }
        switch scalar.properties.generalCategory {
        case .nonspacingMark, .enclosingMark, .format: return 0
        default: return wide.contains { $0.contains(code) } || scalar.properties.isEmojiPresentation ? 2 : 1
        }
    }
}
