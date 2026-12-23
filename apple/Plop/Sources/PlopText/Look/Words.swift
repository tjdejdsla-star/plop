import Foundation

/// 화면에 보이는 말. 앱의 사전(String Catalog)에서 찾고, 없으면 여기 적힌 한국어가 보인다.
nonisolated enum Words {
    static var more: String { String(localized: "더 보기") }
    static var less: String { String(localized: "접기") }
    static var copy: String { String(localized: "복사") }
    static var copied: String { String(localized: "복사했어요") }
    static var done: String { String(localized: "끝낸 일") }
    static var undone: String { String(localized: "남은 일") }
    static var writing: String { String(localized: "쓰고 있어요") }
    static var drawing: String { String(localized: "그림을 그리고 있어요") }
    static var lostPicture: String { String(localized: "그림을 불러오지 못했어요") }
    static var bottom: String { String(localized: "맨 아래로") }
    static var quote: String { String(localized: "인용") }
    static var chart: String { String(localized: "흐름 그림") }

    static func all(_ lines: Int) -> String { String(localized: "\(lines)줄 모두 보기") }
    static func rows(_ rows: Int, _ columns: Int) -> String { String(localized: "표, \(rows)줄 \(columns)칸") }
    static func code(_ language: String, _ lines: Int) -> String { String(localized: "\(language) 코드, \(lines)줄") }

    static func label(_ kind: Block.Callout.Kind) -> String {
        switch kind {
        case .key: String(localized: "핵심")
        case .warn: String(localized: "주의")
        case .tip: String(localized: "팁")
        case .note: String(localized: "참고")
        }
    }
}
