import Foundation
import PlopDesign

/// 설정에서 찾을 수 있는 것 하나. 쪽마다 제 파일에 적어 두고 여기서 모두 모은다.
///
///     extension SettingItem {
///         static var look: [SettingItem] {
///             [SettingItem(.look, at: "size", say("글자 크기"), say("큰 글씨 글씨 폰트"))]
///         }
///     }
///
/// 이름이 떠오르지 않아도 찾게, 흔히 부르는 다른 말을 함께 적는다.
nonisolated struct SettingItem: Identifiable, Hashable, Sendable {
    let place: Place
    let title: String
    let words: String
    var id: Place { place }

    init(_ place: Place, _ title: String, _ words: String) {
        self.place = place
        self.title = title
        self.words = words
    }

    /// `at` 은 그 쪽의 구획이나 줄. 줄에는 같은 이름으로 `.here("…")` 를 붙인다.
    init(_ page: Place.Setting, at: String? = nil, _ title: String, _ words: String) {
        self.init(.settings(page, at: at), title, words)
    }

    static var all: [SettingItem] {
        let front = ai + permission + usage + notice + look + me
        return front + tools + keys + phones + mac + storage + trash + report + update + about + help
    }

    /// 적은 낱말이 모두 들어 있는 것. 이름이 그 말로 시작하는 것부터.
    static func find(_ text: String, in items: [SettingItem]) -> [SettingItem] {
        let asked = text.split(whereSeparator: \.isWhitespace).map(String.init)
        guard let first = asked.first else { return [] }
        let found = items.filter { item in
            asked.allSatisfy { "\(item.title) \(item.words) \(item.place.settingTitle)".localizedStandardContains($0) }
        }
        let rank = { (item: SettingItem) in
            item.title.lowercased().hasPrefix(first.lowercased()) ? 0 : item.title.localizedStandardContains(first) ? 1 : 2
        }
        // 정렬이 앞뒤를 바꾸지 않게 차례를 함께 견준다
        return found.enumerated().sorted { (rank($0.element), $0.offset) < (rank($1.element), $1.offset) }.map(\.element)
    }
}

// MARK: 목록의 줄

nonisolated extension Place {
    /// 설정의 목록에 놓이는 것들. 말과 차례는 iOS 설정을 따른다.
    static let settingGroups: [[Place]] = [
        [.settings(.notice), .settings(.look)],
        [.settings(.ai), .settings(.permission), .settings(.usage)],
        [.settings(.tools), .settings(.keys), .settings(.phones)],
        [.settings(.mac), .settings(.storage), .trash],
        [.settings(.update), .settings(.report), .help, .settings(.about)],
    ]

    var settingTitle: String {
        switch self {
        case .settings(let page, _): page?.title ?? say("설정")
        case .trash: say("최근 삭제된 항목")
        case .help: say("도움말")
        default: ""
        }
    }

    var settingIcon: Icon {
        switch self {
        case .settings(let page, _): page?.icon ?? .settings
        case .trash: .trash
        default: .help
        }
    }
}

nonisolated extension Place.Setting {
    var title: String {
        switch self {
        case .ai: say("AI")
        case .permission: say("권한")
        case .notice: say("알림")
        case .look: say("화면 및 소리")
        case .usage: say("사용량")
        case .me: say("나")
        case .tools: say("도구와 연결")
        case .keys: say("키 보관소")
        case .phones: say("기기")
        case .mac: say("이 컴퓨터")
        case .storage: say("저장 공간")
        case .report: say("문제 알리기")
        case .update: say("업데이트")
        case .about: say("plop 에 대해")
        }
    }

    var icon: Icon {
        switch self {
        case .ai: .spark
        case .permission: .shield
        case .notice: .bell
        case .look: .sun
        case .usage: .gauge
        case .me: .person
        case .tools: .puzzle
        case .keys: .key
        case .phones: .phone
        case .mac: .mac
        case .storage: .disk
        case .report: .report
        case .update: .update
        case .about: .info
        }
    }
}
