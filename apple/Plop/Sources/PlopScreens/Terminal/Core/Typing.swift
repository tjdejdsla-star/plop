import Foundation

nonisolated extension Term {
    /// 아이폰의 글자판은 한글을 글 상자의 끝 글자를 고쳐 가며 짜 맞춘다. 마지막 한 글자가 다 될 때까지 들고 있다가 보낸다.
    /// 그래야 "ㅎ, 지움, 하, 지움, 한" 이 아니라 "한" 하나만 셸에 간다.
    struct Typing: Sendable {
        /// 지울 것이 늘 하나 있어야 글자판이 지움을 알려 준다.
        static let floor = "\u{200B}"
        /// 글 상자에 있어야 할 글. 짜 맞추는 사이에는 손대지 않는다.
        private(set) var text = floor
        /// 아직 보내지 않은 마지막 글자.
        private(set) var making = ""
        private var sent = 0

        /// 글 상자가 이렇게 바뀌었다. 답은 이제 보낼 글.
        mutating func take(_ now: String) -> String {
            let letters = Array(now.replacingOccurrences(of: Self.floor, with: ""))
            text = now
            let holds = letters.last.map(Self.isKorean) ?? false
            let ready = letters.count - (holds ? 1 : 0)
            let words = ready > sent ? String(letters[sent..<ready]) : ""
            sent = max(sent, ready)
            making = holds && letters.count > sent ? String(letters[letters.count - 1]) : ""
            if making.isEmpty { clear() }
            return words
        }

        /// 들고 있던 글자를 마저 보낸다.
        mutating func finish() -> String {
            defer { clear() }
            return making
        }

        private mutating func clear() { (text, making, sent) = (Self.floor, "", 0) }

        private static func isKorean(_ letter: Character) -> Bool {
            letter.unicodeScalars.contains { (0x1100...0x11FF).contains($0.value) || (0x3131...0x318E).contains($0.value) || (0xAC00...0xD7A3).contains($0.value) }
        }
    }
}
