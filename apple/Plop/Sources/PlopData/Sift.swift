import Foundation

/// 치는 대로 찾기. 한글을 글쇠 차례대로 풀어서 견준다.
/// "여해"까지만 쳐도 "여행"이 나오고, "ㅇㅎ" 처럼 첫소리만 쳐도 나온다. 띄어쓰기는 보지 않는다.
///
///     let sift = Sift("여행 사진")
///     rows.filter { sift?.finds($0.hay) ?? true }
public struct Sift: Sendable {
    /// 찾아볼 글을 미리 풀어 둔 것. 글마다 한 번만 만들어 두고 쓴다.
    public struct Hay: Sendable, Equatable {
        fileprivate let strokes: [UInt16]
        fileprivate let heads: [UInt16]

        public init(_ texts: String?...) {
            // 글과 글 사이에 걸쳐서 찾아지지 않게 막아 둔다
            let text = texts.compactMap(\.self).joined(separator: "\n")
            strokes = Sift.strokes(text)
            heads = Sift.heads(text)
        }
    }

    private struct Word {
        var strokes: [UInt16]
        var isHeads: Bool
    }

    private let words: [Word]

    /// 찾을 말이 없으면 nil.
    public init?(_ text: String) {
        words = text.split(whereSeparator: \.isWhitespace).map { word in
            Word(strokes: Self.strokes(String(word)), isHeads: word.unicodeScalars.allSatisfy { (0x3131...0x314E).contains($0.value) })
        }
        if words.isEmpty { return nil }
    }

    /// 적은 낱말이 모두 들어 있나.
    public func finds(_ hay: Hay) -> Bool {
        words.allSatisfy { Self.has(hay.strokes, $0.strokes) || $0.isHeads && Self.has(hay.heads, $0.strokes) }
    }

    /// 그 글이 적은 말로 시작하나. 맨 위에 올릴 것을 고를 때 쓴다.
    public func leads(_ hay: Hay) -> Bool {
        guard let first = words.first else { return false }
        return hay.strokes.starts(with: first.strokes) || first.isHeads && hay.heads.starts(with: first.strokes)
    }

    private static func has(_ hay: [UInt16], _ needle: [UInt16]) -> Bool {
        guard !needle.isEmpty else { return true }
        return hay.withUnsafeBytes { hay in
            needle.withUnsafeBytes { needle in
                guard let start = hay.baseAddress, let asked = needle.baseAddress else { return false }
                var from = 0
                // 글자 하나가 두 칸이라, 홀수 칸에서 걸린 것은 글자의 뒷부분과 앞부분이 우연히 맞은 것이다
                while from < hay.count, let found = memmem(start + from, hay.count - from, asked, needle.count) {
                    let place = UnsafeRawPointer(found) - start
                    if place.isMultiple(of: 2) { return true }
                    from = place + 1
                }
                return false
            }
        }
    }

    // MARK: 한글 풀기

    private static let firsts = letters("ㄱ ㄲ ㄴ ㄷ ㄸ ㄹ ㅁ ㅂ ㅃ ㅅ ㅆ ㅇ ㅈ ㅉ ㅊ ㅋ ㅌ ㅍ ㅎ")
    private static let middles = letters("ㅏ ㅐ ㅑ ㅒ ㅓ ㅔ ㅕ ㅖ ㅗ ㅗㅏ ㅗㅐ ㅗㅣ ㅛ ㅜ ㅜㅓ ㅜㅔ ㅜㅣ ㅠ ㅡ ㅡㅣ ㅣ")
    private static let lasts = [[]] + letters("ㄱ ㄲ ㄱㅅ ㄴ ㄴㅈ ㄴㅎ ㄷ ㄹ ㄹㄱ ㄹㅁ ㄹㅂ ㄹㅅ ㄹㅌ ㄹㅍ ㄹㅎ ㅁ ㅂ ㅂㅅ ㅅ ㅆ ㅇ ㅈ ㅊ ㅋ ㅌ ㅍ ㅎ")
    private static func letters(_ line: String) -> [[UInt16]] { line.split(separator: " ").map { Array($0.utf16) } }

    private static func strokes(_ text: String) -> [UInt16] {
        var all: [UInt16] = []
        each(text) { unit, place in
            guard let place else { return all.append(unit) }
            all += firsts[place / 588]
            all += middles[place % 588 / 28]
            all += lasts[place % 28]
        }
        return all
    }

    private static func heads(_ text: String) -> [UInt16] {
        var all: [UInt16] = []
        each(text) { unit, place in if let place { all += firsts[place / 588] } else { all.append(unit) } }
        return all
    }

    /// 글자마다 한 번. 다 이루어진 한글이면 몇째 글자인지도 준다.
    private static func each(_ text: String, _ body: (UInt16, Int?) -> Void) {
        for unit in text.lowercased().precomposedStringWithCanonicalMapping.utf16 where unit != 0x20 {
            body(unit, (0xAC00...0xD7A3).contains(unit) ? Int(unit) - 0xAC00 : nil)
        }
    }
}
