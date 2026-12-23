import Foundation

/// 읽는 중인 글의 바이트. 글자(Character)로 훑으면 긴 글에서 수십 배 느리다.
typealias Bytes = UnsafeBufferPointer<UInt8>

/// 마크다운에서 뜻을 갖는 글자들.
nonisolated enum Sign {
    static let tab = UInt8(ascii: "\t"), newline = UInt8(ascii: "\n"), space = UInt8(ascii: " ")
    static let bang = UInt8(ascii: "!"), hash = UInt8(ascii: "#"), dollar = UInt8(ascii: "$"), amp = UInt8(ascii: "&")
    static let openRound = UInt8(ascii: "("), closeRound = UInt8(ascii: ")"), star = UInt8(ascii: "*"), plus = UInt8(ascii: "+")
    static let dash = UInt8(ascii: "-"), dot = UInt8(ascii: "."), colon = UInt8(ascii: ":"), less = UInt8(ascii: "<")
    static let equal = UInt8(ascii: "="), greater = UInt8(ascii: ">"), at = UInt8(ascii: "@"), slash = UInt8(ascii: "/")
    static let openSquare = UInt8(ascii: "["), back = UInt8(ascii: "\\"), closeSquare = UInt8(ascii: "]")
    static let under = UInt8(ascii: "_"), tick = UInt8(ascii: "`"), bar = UInt8(ascii: "|"), wave = UInt8(ascii: "~")
}

nonisolated extension UInt8 {
    var isBlank: Bool { self == 0x20 || self == 0x09 || self == 0x0D }
    var isDigit: Bool { self >= 0x30 && self <= 0x39 }
    var isLetter: Bool { (self | 0x20) >= 0x61 && (self | 0x20) <= 0x7A }
    /// 영어 글자나 숫자
    var isWord: Bool { isLetter || isDigit }
    var isPunctuation: Bool { self > 0x20 && self < 0x7F && !isWord }
}

nonisolated extension UnsafeBufferPointer<UInt8> {
    /// from 이 있는 줄의 끝(줄바꿈 글자의 자리). 없으면 글의 끝.
    func lineEnd(_ from: Int) -> Int {
        guard from < count, let base = baseAddress, let hit = memchr(base + from, 0x0A, count - from) else { return count }
        return UnsafeRawPointer(hit) - UnsafeRawPointer(base)
    }

    func contains(_ byte: UInt8, in range: Range<Int>) -> Bool {
        guard !range.isEmpty, let base = baseAddress else { return false }
        return memchr(base + range.lowerBound, Int32(byte), range.count) != nil
    }

    func text(_ range: Range<Int>) -> String {
        String(decoding: UnsafeBufferPointer(rebasing: self[range]), as: UTF8.self)
    }

    func has(_ word: StaticString, at i: Int) -> Bool {
        let n = word.utf8CodeUnitCount
        guard i >= 0, i + n <= count, let base = baseAddress else { return false }
        return memcmp(base + i, word.utf8Start, n) == 0
    }

    /// i 에서 같은 글자가 이어지는 수.
    func run(at i: Int, to end: Int) -> Int {
        guard i < end else { return 0 }
        let c = self[i]
        var k = i + 1
        while k < end, self[k] == c { k += 1 }
        return k - i
    }

    /// 앞뒤 빈칸을 뺀 자리.
    func trimmed(_ range: Range<Int>) -> Range<Int> {
        var a = range.lowerBound, z = range.upperBound
        while a < z, self[a].isBlank { a += 1 }
        while z > a, self[z - 1].isBlank { z -= 1 }
        return a..<z
    }

    /// 줄에 이런 글자들만 있는가.
    func only(_ range: Range<Int>, _ allowed: (UInt8) -> Bool) -> Bool {
        for i in range where !allowed(self[i]) { return false }
        return true
    }

    func scalar(at i: Int) -> Unicode.Scalar? {
        guard i >= 0, i < count else { return nil }
        let c = self[i]
        if c < 0x80 { return Unicode.Scalar(c) }
        let n = c >= 0xF0 ? 4 : c >= 0xE0 ? 3 : 2
        guard c >= 0xC0, i + n <= count else { return nil }
        var v = UInt32(c & (0x7F >> UInt8(n)))
        for k in 1..<n { v = v << 6 | UInt32(self[i + k] & 0x3F) }
        return Unicode.Scalar(v)
    }

    func scalar(before i: Int) -> Unicode.Scalar? {
        var k = i - 1
        while k > 0, self[k] & 0xC0 == 0x80, i - k < 4 { k -= 1 }
        return scalar(at: k)
    }

    /// 끝에서 쓰다 만 글자(여러 바이트 가운데 앞만 온 것)를 뺀 길이.
    var whole: Int {
        var k = count - 1
        while k >= 0, count - k < 4, self[k] & 0xC0 == 0x80 { k -= 1 }
        guard k >= 0, self[k] >= 0xC0 else { return count }
        let n = self[k] >= 0xF0 ? 4 : self[k] >= 0xE0 ? 3 : 2
        return k + n > count ? k : count
    }
}

nonisolated extension Unicode.Scalar {
    var isGap: Bool { value == 0x20 || (value >= 0x09 && value <= 0x0D) || value == 0xA0 || value == 0x3000 || (value >= 0x2000 && value <= 0x200B) }
    var isHangul: Bool { (value >= 0xAC00 && value <= 0xD7A3) || (value >= 0x3131 && value <= 0x318E) || (value >= 0x1100 && value <= 0x11FF) }
    /// 두 칸을 차지하는 글자(한글, 한자, 가나, 전각)
    var isWide: Bool {
        guard value >= 0x1100 else { return false }
        switch value {
        case 0x1100...0x115F, 0x2E80...0xA4CF, 0xAC00...0xD7A3, 0xF900...0xFAFF, 0xFE30...0xFE6F, 0xFF00...0xFF60, 0xFFE0...0xFFE6,
            0x1F300...0x1FAFF, 0x20000...0x3FFFD: return true
        default: return false
        }
    }
    /// 낱말을 이루는 글자나 숫자
    var isWordPart: Bool {
        value < 0x80 ? UInt8(value).isWord : isHangul || (value >= 0x3040 && value <= 0x9FFF) || properties.isAlphabetic || properties.numericType != nil
    }
    var isLatinWord: Bool { value < 0x80 && UInt8(value).isWord }
}

nonisolated extension StringProtocol {
    var hasHangul: Bool { unicodeScalars.contains { $0.isHangul } }
}
