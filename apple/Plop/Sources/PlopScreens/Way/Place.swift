import Foundation
import PlopData
import PlopDesign
import PlopStore

/// 화면 하나의 자리. 어느 화면에서든 이것으로 다른 화면을 연다.
/// 밀어 넣을지, 탭을 바꿀지, 옆 칸에 펼칠지는 앱의 틀(`Mac/`, `iPhone/`)이 정한다.
///
///     @Environment(\.go) private var go
///     go(.thread(chat.id))
public nonisolated enum Place: Hashable, Sendable {
    /// 물방울이 있는 첫 화면.
    case home
    /// 답을 기다리는 것 모두.
    case turns
    /// 확인할 것 하나.
    case todo(Int)
    /// 지난 대화.
    case record
    /// 스레드가 모두 있는 작업실.
    case bench
    /// `at` 은 그 말이나 일이 있는 데까지 내려가서 연다(`Item.id`).
    case thread(Int, at: String? = nil)
    case newThread(project: String? = nil)
    /// 일 하나를 펼친 것: 단계, 과정, 쓴 양, 기록.
    case job(Int)
    /// 그 일을 누가, 얼마나 공들여 할지. `again` 이면 처음부터 다시 맡긴다.
    case seat(Int, again: Bool = false)
    /// 그 일의 결과 한 장.
    case result(Int)
    /// 그 일이 바꾼 것과 합치기, 올리기.
    case changes(Int)
    /// 원본과 겹친 자리.
    case clash(Int)
    /// 그 일의 PR.
    case pull(Int)
    /// 그 일의 가지와 커밋.
    case branch(Int)
    /// 고르고 있는 시안을 화면 가득.
    case drafts(Int)
    /// 결과 파일 하나를 크게.
    case show(Show)
    /// 말 하나의 글자를 짚어 고르기.
    case words(String)
    case projects
    /// 프로젝트 방. 둘째 값이 있으면 그 방의 그 자리부터.
    case room(String, Part? = nil)
    /// 방에서 골라 맡긴 요청 하나와 그 결과들.
    case receipt(Int, in: String)
    /// `in` 은 프로젝트 이름이나 스레드의 작업 폴더.
    case folder(String, in: String)
    case page(String, in: String)
    case terminal(String)
    case memos
    case memo(Int)
    case tips
    /// plop 이 찾아 온 것 하나.
    case tip(Int)
    /// 만든 것. `in` 이 있으면 그 프로젝트의 것만.
    case made(in: String? = nil)
    case auto(Auto)
    /// nil 이면 새 예약.
    case booking(Int?)
    /// 예약을 달력에서.
    case calendar
    /// 붙여 둔 내 기능 하나.
    case addon(String)
    /// 만들고 있는 기능의 계획.
    case plan(String)
    /// 밖에서 생긴 일을 지켜보는 자리 하나(`Signal.id`).
    case watch(String)
    /// 나를 기억하기. 값이 있으면 그 장부터.
    case memory(String? = nil)
    /// plop 의 AI 를 빌려 쓰는 다른 프로그램들.
    case brains
    /// `at` 은 그 쪽에서 눈앞에 둘 구획이나 줄(`SettingItem` 의 `at`).
    case settings(Setting?, at: String? = nil)
    case trash
    case archive
    case search
    /// 쓰던 말을 넓은 창에서(Mac).
    case wide(Target)
    /// 쓰던 말이 어디로 어떻게 가는지, 보내기 전에(Mac).
    case look(Target)
    /// 파일 하나를 하던 일 위에서 고치기(Mac).
    case edit(String, in: String)
    /// 폰에서 Mac 화면 보기.
    case screen
    /// 컴퓨터 잇기.
    case pair
    case help

    public enum Auto: String, Sendable, CaseIterable { case bookings, signals, addons }

    /// 방 안의 자리: 스레드, 파일, 알아 둘 것, 설정, 보낼 곳 고르기, 새 스레드를 적어 맡기기, 메모.
    /// Mac 에서는 뒤의 셋이 하던 일 위에 뜨는 창이다.
    public enum Part: String, Sendable, CaseIterable { case threads, files, know, setup, hand, fresh, note }

    /// 프로젝트를 가리지 않은 만든 것 모두.
    public static var made: Place { .made(in: nil) }

    /// 설정의 쪽.
    public enum Setting: String, Sendable, CaseIterable {
        case ai, permission, notice, look, usage, me, tools, keys, phones, mac, storage, report, update, about
    }
}

// MARK: 주소

/// `plop://thread/12` 처럼 밖에서 화면을 여는 주소. 알림, 위젯, 단축어, 터미널의 `plop` 이 쓴다.
nonisolated extension Place {
    public static let scheme = "plop"

    /// 밖에서 부를 수 없는 자리(결과 파일, 고르던 말)는 nil.
    public var url: URL? { path.flatMap { URL(string: "\(Self.scheme)://\($0)") } }

    public init?(_ url: URL) {
        guard url.scheme == Self.scheme else { return nil }
        self.init(String(url.absoluteString.dropFirst(Self.scheme.count + 3)))
    }

    /// `thread/12`, `room/여행`, `settings/ai`
    public init?(_ path: String) {
        let halves = path.split(separator: "?", maxSplits: 1).map(String.init)
        let parts = (halves.first ?? "").split(separator: "/").map { $0.removingPercentEncoding ?? String($0) }
        guard let name = parts.first else { return nil }
        let rest = parts.dropFirst().joined(separator: "/")
        let number = Int(rest)
        let asked = halves.dropFirst().first.flatMap { $0.split(separator: "&").first?.split(separator: "=", maxSplits: 1).dropFirst().first }
            .map { $0.removingPercentEncoding ?? String($0) }
        if let plain = Self.plain[name], rest.isEmpty {
            self = plain
            return
        }
        switch name {
        case "thread":
            if let number { self = .thread(number, at: asked) } else if rest == "new" { self = .newThread(project: asked) } else { return nil }
        case "todo": guard let number else { return nil }; self = .todo(number)
        case "job": guard let number else { return nil }; self = .job(number)
        case "seat": guard let number else { return nil }; self = .seat(number, again: asked == "1")
        case "result": guard let number else { return nil }; self = .result(number)
        case "drafts": guard let number else { return nil }; self = .drafts(number)
        case "changes": guard let number else { return nil }; self = .changes(number)
        case "clash": guard let number else { return nil }; self = .clash(number)
        case "pull": guard let number else { return nil }; self = .pull(number)
        case "branch": guard let number else { return nil }; self = .branch(number)
        case "room": guard isMac || !rest.isEmpty else { return nil }; self = .room(rest, asked.flatMap(Part.init))
        case "receipt": guard let number, let asked else { return nil }; self = .receipt(number, in: asked)
        case "folder": guard let asked else { return nil }; self = .folder(rest, in: asked)
        case "page": guard let asked else { return nil }; self = .page(rest, in: asked)
        case "terminal": guard !rest.isEmpty else { return nil }; self = .terminal(rest)
        case "memo": guard let number else { return nil }; self = .memo(number)
        case "tip": guard let number else { return nil }; self = .tip(number)
        case "auto": self = .auto(Auto(rawValue: rest) ?? .bookings)
        case "booking": self = .booking(number)
        case "made": self = .made(in: rest)
        case "addon": guard !rest.isEmpty else { return nil }; self = .addon(rest)
        case "plan": guard !rest.isEmpty else { return nil }; self = .plan(rest)
        case "watch": guard !rest.isEmpty else { return nil }; self = .watch(rest)
        case "memory": self = .memory(rest.isEmpty ? nil : rest)
        case "settings": self = .settings(Setting(rawValue: rest), at: asked)
        #if DEBUG
        case "show": guard let made = Trial.show(rest) else { return nil }; self = .show(made)
        #endif
        default: return nil
        }
    }

    private static let plain: [String: Place] = [
        "home": .home, "turns": .turns, "record": .record, "bench": .bench, "projects": .projects, "memos": .memos, "tips": .tips,
        "made": .made(), "trash": .trash, "archive": .archive, "search": .search, "screen": .screen, "pair": .pair, "help": .help,
        "calendar": .calendar, "brains": .brains,
    ]

    private var path: String? {
        switch self {
        case .thread(let id, let at): "thread/\(id)" + Self.asking("at", at)
        case .newThread(let project): "thread/new" + Self.asking("project", project)
        case .todo(let id): "todo/\(id)"
        case .job(let id): "job/\(id)"
        case .seat(let id, let again): "seat/\(id)" + (again ? "?again=1" : "")
        case .result(let id): "result/\(id)"
        case .drafts(let id): "drafts/\(id)"
        case .changes(let id): "changes/\(id)"
        case .clash(let id): "clash/\(id)"
        case .pull(let id): "pull/\(id)"
        case .branch(let id): "branch/\(id)"
        case .room(let name, let part): "room/" + Self.safe(name) + Self.asking("part", part?.rawValue)
        case .receipt(let id, let room): "receipt/\(id)" + Self.asking("in", room)
        case .folder(let path, let root): "folder/" + Self.safe(path) + Self.asking("in", root)
        case .page(let path, let root): "page/" + Self.safe(path) + Self.asking("in", root)
        case .terminal(let id): "terminal/" + Self.safe(id)
        case .memo(let id): "memo/\(id)"
        case .tip(let id): "tip/\(id)"
        case .made(let project): "made" + (project.map { "/" + Self.safe($0) } ?? "")
        case .auto(let part): "auto/\(part.rawValue)"
        case .booking(let id): id.map { "booking/\($0)" } ?? "booking/new"
        case .addon(let id): "addon/" + Self.safe(id)
        case .plan(let id): "plan/" + Self.safe(id)
        case .watch(let id): "watch/" + Self.safe(id)
        case .memory(let id): "memory" + (id.map { "/" + Self.safe($0) } ?? "")
        case .settings(let page, let at): (page.map { "settings/\($0.rawValue)" } ?? "settings") + Self.asking("at", at)
        case .show, .words: nil
        default: Self.plain.first { $0.value == self }?.key
        }
    }

    private static func asking(_ name: String, _ value: String?) -> String { value.map { "?\(name)=\(safe($0))" } ?? "" }
    private static func safe(_ text: String) -> String {
        text.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-_./"))) ?? ""
    }
}
