import Foundation

/// 화면에 보이는 말. 앱의 사전(String Catalog)에서 찾고, 없으면 여기 적힌 한국어가 보인다.
nonisolated enum Words {
    static var more: String { String(localized: "더 보기") }
    static var folded: String { String(localized: "접혀 있어요") }
    static var opened: String { String(localized: "펼쳐져 있어요") }
    static var copy: String { String(localized: "복사") }
    static var copied: String { String(localized: "복사했어요") }
    static var done: String { String(localized: "끝낸 일") }
    static var undone: String { String(localized: "남은 일") }
    static var drawing: String { String(localized: "그림을 그리고 있어요") }
    static var lostPicture: String { String(localized: "그림을 불러오지 못했어요") }
    static var bottom: String { String(localized: "맨 아래로") }
    static var quote: String { String(localized: "인용") }
    static var chart: String { String(localized: "흐름 그림") }

    static func all(_ lines: Int) -> String { String(localized: "\(lines)줄 모두 보기") }
    static func rows(_ rows: Int, _ columns: Int) -> String { String(localized: "표, \(rows)줄 \(columns)칸") }
    static func code(_ language: String, _ lines: Int) -> String { String(localized: "\(language) 코드, \(lines)줄") }

    // MARK: 바뀐 줄

    static var before: String { String(localized: "전") }
    static var after: String { String(localized: "후") }
    static var cancel: String { String(localized: "취소") }
    static var binaryFile: String { String(localized: "글이 아닌 파일이라 바뀐 줄을 보여 줄 수 없어요.") }
    static var emptyChange: String { String(localized: "글은 그대로이고 이름이나 권한만 바뀌었어요.") }
    static var cutFile: String { String(localized: "바뀐 줄이 너무 많아 앞부분만 보여요.") }
    static var lostLines: String { String(localized: "바뀐 줄이 너무 많아 여기서는 볼 수 없어요. 파일을 열어서 봐 주세요.") }
    static var newFile: String { String(localized: "새 파일") }
    static var goneFile: String { String(localized: "지운 파일") }
    static var noChange: String { String(localized: "바뀐 파일이 없어요.") }

    static func renamed(_ old: String) -> String { String(localized: "이름이 바뀌었어요. 전에는 \(old)") }
    static func same(_ lines: Int) -> String { String(localized: "\(lines)줄은 그대로예요") }
    static func counts(_ added: Int, _ removed: Int) -> String { String(localized: "더한 줄 \(added), 뺀 줄 \(removed)") }
    static func ask(_ from: Int, _ to: Int) -> String { from == to ? String(localized: "\(from)줄에 대해 말하기") : String(localized: "\(from)~\(to)줄에 대해 말하기") }

    static func line(_ kind: Patch.Line.Kind, _ number: Int) -> String {
        switch kind {
        case .same: String(localized: "\(number)줄")
        case .added: String(localized: "더한 \(number)줄")
        case .removed: String(localized: "뺀 \(number)줄")
        }
    }

    static func label(_ kind: Block.Callout.Kind) -> String {
        switch kind {
        case .key: String(localized: "핵심")
        case .warn: String(localized: "주의")
        case .tip: String(localized: "팁")
        case .note: String(localized: "참고")
        }
    }
}
