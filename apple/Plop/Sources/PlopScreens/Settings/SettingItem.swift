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
        let all = front + tools + keys + phones + mac + storage + trash + report + update + about + help
        return Novel.folds.isIn ? all : all.filter { !folded.contains($0.place) }
    }

    /// 접힌 "더 보기" 안에만 있는 것.
    private static let folded: Set<Place> = {
        let inside: [(Place.Setting, [String?])] = [
            (.phones, ["computers.add"]), (.usage, ["read", "/spent"]), (.me, ["/facts", "on", "learn"]), (.permission, ["wait", "/places", "/mac"]),
            (.storage, ["parts", "backup", "moving"]), (.keys, isMac ? [] : ["new"]), (.notice, ["fold", "view", "muted"]), (.tools, ["/tools", "/net"]),
            (.look, ["size", "language"]), (.report, ["problems", "send"]), (.about, [nil, "parts", "/fix"]),
        ]
        return Set(inside.flatMap { page, ats in ats.map { Place.settings(page, at: $0) } })
    }()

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

/// 설정 목록의 한 묶음. 여기에 없는 쪽은 어느 쪽 안에서 들어간다(`settingParent`).
nonisolated struct SettingShelf: Hashable {
    let name: String?
    let places: [Place]

    static var all: [SettingShelf] {
        let help = SettingShelf(name: nil, places: [.help])
        return pick(
            [SettingShelf(name: nil, places: [.permission, .ai, .usage, .look, .notice, .mac].map { .settings($0) }), help],
            [
                SettingShelf(name: say("앱 설정"), places: [.settings(.notice), .settings(.look)]),
                SettingShelf(name: say("AI 및 연결"), places: [.ai, .usage, .permission, .mac].map { .settings($0) }), help,
            ])
    }
}

nonisolated extension Place {
    /// 설정의 한 쪽 안에서 한 겹 더 들어간 화면. `at` 이 "/" 로 시작하면 그 이름이다.
    var settingInner: String? {
        if case .settings(_, let at?) = self, at.hasPrefix("/") { at } else { nil }
    }

    /// 이 쪽으로 들어온 쪽. 설정의 목록에 바로 놓인 것은 nil.
    var settingParent: Place? {
        switch self {
        case .settings(.phones, "/check"): return .settings(.mac)
        case .settings(.phones, "/mine"): return nil
        case .settings(let page?, _):
            // 정보의 안쪽 쪽들은 도움말의 줄에서 들어간다
            if page == .about, settingInner != nil { return .help }
            if let inner = settingInner {
                let over = inner.split(separator: "/").dropLast().joined(separator: "/")
                // 이것들은 묶는 이름일 뿐 제 쪽이 없다
                return .settings(page, at: ["", "role", "kind", "sheet", "key", "service"].contains(over) ? nil : "/" + over)
            }
            return switch page {
            case .phones, .keys, .tools, .storage, .update: .settings(.mac)
            case .report, .about: .help
            case .me: .auto(.addons)
            default: nil
            }
        case .trash: return .settings(.mac)
        default: return nil
        }
    }

    /// 목록에서 고른 것으로 보일 줄.
    var settingRoot: Place {
        if let settingParent { return settingParent.settingRoot }
        if case .settings(let page?, _) = self { return .settings(page) }
        return self
    }

    var settingTitle: String {
        switch self {
        case .settings(.ai, "/engines"): say("모델과 점검")
        case .settings(.phones, "/mine"): say("Mac 연결")
        case .settings(.ai, "/add"): say("계정 추가")
        case .settings(let page, _): page?.title ?? say("설정")
        case .auto: say("내 기능")
        case .trash: say("최근 삭제된 항목")
        case .help: say("도움말")
        default: ""
        }
    }

    /// 이 쪽의 뒤로 단추에 적을 이름. 긴 이름은 줄여 적는다.
    var settingBack: String? {
        switch self {
        case .settings(.look, "/packs"): pick(say("화면 및 소리"), say("화면·소리"))
        case .settings(.look, "/easier"): pick(say("화면 및 소리"), say("화면"))
        case .settings(.storage, nil), .settings(.tools, nil), .settings(.keys, nil), .trash: isMac || Novel.back.isIn ? settingParent?.settingTitle : nil
        default: settingParent?.settingTitle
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
        case .ai: pick(say("AI"), say("AI·계정"))
        case .permission: say("권한")
        case .notice: say("알림")
        case .look: say("화면 및 소리")
        case .usage: say("사용량")
        case .me: say("나를 기억하기")
        case .tools: say("서비스")
        case .keys: say("키 보관소")
        case .phones: say("기기")
        case .mac: "Mac"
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
