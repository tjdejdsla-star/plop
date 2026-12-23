import Foundation

/// 누른 것을 셸이 아는 글로 바꾼다.
nonisolated extension Term {
    enum Key: Hashable, Sendable {
        case up, down, right, left, home, end, pageUp, pageDown, insert, delete
        case enter, tab, backspace, escape
        case function(Int)
    }

    struct Mods: OptionSet, Hashable, Sendable {
        let rawValue: Int
        static let shift = Mods(rawValue: 1)
        static let option = Mods(rawValue: 2)
        static let control = Mods(rawValue: 4)
    }

    static func bytes(_ key: Key, _ mods: Mods = [], in modes: Modes) -> String {
        let more = mods.isEmpty ? "" : ";\(mods.rawValue + 1)"
        switch key {
        case .up: return arrow("A", more, modes)
        case .down: return arrow("B", more, modes)
        case .right: return mods == .option ? "\u{1B}f" : arrow("C", more, modes)
        case .left: return mods == .option ? "\u{1B}b" : arrow("D", more, modes)
        case .home: return arrow("H", more, modes)
        case .end: return arrow("F", more, modes)
        case .insert: return "\u{1B}[2\(more)~"
        case .delete: return "\u{1B}[3\(more)~"
        case .pageUp: return "\u{1B}[5\(more)~"
        case .pageDown: return "\u{1B}[6\(more)~"
        // 줄만 바꾸는 글쇠를 따로 알아듣는 앱이 많다
        case .enter: return mods.isEmpty ? "\r" : "\u{1B}\r"
        case .tab: return mods.contains(.shift) ? "\u{1B}[Z" : "\t"
        case .backspace: return mods.contains(.option) ? "\u{1B}\u{7F}" : mods.contains(.control) ? "\u{08}" : "\u{7F}"
        case .escape: return "\u{1B}"
        case .function(let n): return function(n, more)
        }
    }

    private static func arrow(_ letter: String, _ more: String, _ modes: Modes) -> String {
        if !more.isEmpty { return "\u{1B}[1\(more)\(letter)" }
        return modes.arrows ? "\u{1B}O\(letter)" : "\u{1B}[\(letter)"
    }

    private static func function(_ n: Int, _ more: String) -> String {
        if (1...4).contains(n) {
            let letter = ["P", "Q", "R", "S"][n - 1]
            return more.isEmpty ? "\u{1B}O\(letter)" : "\u{1B}[1\(more)\(letter)"
        }
        let codes = [5: 15, 6: 17, 7: 18, 8: 19, 9: 20, 10: 21, 11: 23, 12: 24]
        return codes[n].map { "\u{1B}[\($0)\(more)~" } ?? ""
    }

    /// Control 과 함께 누른 글자. 셸이 모르는 짝이면 nil.
    static func control(_ letter: Character) -> String? {
        guard let code = letter.lowercased().unicodeScalars.first?.value else { return nil }
        switch code {
        case 0x61...0x7A: return Unicode.Scalar(code - 0x60).map(String.init)
        case 0x20, 0x40, 0x32: return "\0"
        case 0x5B, 0x33: return "\u{1B}"
        case 0x5C, 0x34: return "\u{1C}"
        case 0x5D, 0x35: return "\u{1D}"
        case 0x5E, 0x36: return "\u{1E}"
        case 0x5F, 0x2D, 0x2F, 0x37: return "\u{1F}"
        case 0x3F, 0x38: return "\u{7F}"
        default: return nil
        }
    }

    /// 한글이 켜져 있어도 Control 짝은 글쇠의 자리로 읽는다(⌃ㅊ 은 ⌃C).
    static func latin(_ letter: Character) -> Character {
        let korean = Array("ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔㅁㄴㅇㄹㅎㅗㅓㅏㅣㅋㅌㅊㅍㅠㅜㅡㅃㅉㄸㄲㅆㅒㅖ")
        let keys = Array("qwertyuiopasdfghjklzxcvbnmqwertop")
        return korean.firstIndex(of: letter).map { keys[$0] } ?? letter
    }

    /// 붙여 넣을 글. 끝 표시를 흉내 낸 글이 셸을 속이지 못하게 뺀다.
    static func paste(_ text: String, in modes: Modes) -> String {
        let lines = text.replacingOccurrences(of: "\r\n", with: "\r").replacingOccurrences(of: "\n", with: "\r")
        let clean = String(String.UnicodeScalarView(lines.unicodeScalars.filter { $0.value >= 32 || $0 == "\r" || $0 == "\t" }))
        return modes.wrapsPaste ? "\u{1B}[200~\(clean)\u{1B}[201~" : clean
    }

    // MARK: 마우스

    enum Mouse: Sendable {
        case press(Int), release(Int), drag(Int), move, wheelUp, wheelDown

        var code: Int {
            switch self {
            case .press(let n), .release(let n): n
            case .drag(let n): 32 + n
            case .move: 35
            case .wheelUp: 64
            case .wheelDown: 65
            }
        }
    }

    /// 앱이 바라는 마우스 알림. 바라지 않는 것이면 nil. x 와 y 는 0 부터.
    static func bytes(_ mouse: Mouse, x: Int, y: Int, _ mods: Mods = [], in modes: Modes) -> String? {
        switch (mouse, modes.mouse) {
        case (_, .none), (.drag, .press), (.move, .press), (.move, .drag): return nil
        default: break
        }
        let code = mouse.code + (mods.contains(.shift) ? 4 : 0) + (mods.contains(.option) ? 8 : 0) + (mods.contains(.control) ? 16 : 0)
        let isUp = if case .release = mouse { true } else { false }
        if modes.exact { return "\u{1B}[<\(code);\(x + 1);\(y + 1)\(isUp ? "m" : "M")" }
        guard x < 94, y < 94 else { return nil }
        let parts = [isUp ? 3 + (code & ~3) : code, x + 1, y + 1].compactMap { Unicode.Scalar(UInt8($0 + 32)) }
        return "\u{1B}[M" + String(String.UnicodeScalarView(parts))
    }
}
