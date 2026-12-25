import Foundation
import PlopDesign
import PlopLink

/// 밖에서 앱을 부른 것: 주소, 알림, 위젯, 아이콘을 길게 눌러 고른 것. 무엇을 할지는 앱의 틀이 정한다.
public nonisolated enum Knock: Hashable, Sendable {
    case place(Place)
    /// 첫 화면의 쓰는 칸을 연다. 글이 있으면 담아 둔다.
    case write(String)
    /// 컴퓨터가 보여 준 QR. 밖에서 온 것이라 묻지 않고 잇지 않는다.
    case pair(Ticket)
    /// 읽을 수 없는 QR 과 그 까닭.
    case torn(String)

    public init?(_ url: URL) {
        guard url.scheme?.lowercased() == Place.scheme else { return nil }
        let asked = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems
        switch url.host()?.lowercased() {
        case "pair" where url.absoluteString.contains("#") || url.absoluteString.contains("%23"):
            do throws(Ticket.Wrong) { self = .pair(try Ticket(url)) } catch { self = .torn(error.say) }
        case "write", "quick":
            // 다른 앱이나 웹도 부를 수 있다. 담아 두기만 하고, 보내는 것은 사람이 누른다
            self = .write(Self.clean(asked?.first { $0.name == "text" }?.value ?? ""))
        case "open":
            self = .place(Self.old[asked?.first { $0.name == "tab" }?.value ?? ""] ?? .home)
        default:
            guard let place = Place(url) else { return nil }
            self = .place(place)
        }
    }
}

private nonisolated extension Knock {
    /// 전에 만든 단축어와 위젯이 부르는 이름.
    static let old: [String: Place] = ["ask": .turns, "projects": .projects, "agenda": .projects, "memo": .memos, "work": .bench, "settings": .settings(nil)]

    static func clean(_ text: String) -> String {
        String(String.UnicodeScalarView(text.unicodeScalars.filter { $0 == "\n" || $0 == "\t" || !CharacterSet.controlCharacters.contains($0) }.prefix(20_000)))
    }
}

// MARK: 알림

public nonisolated extension Knock {
    /// 누른 알림에 실려 온 것(`open`, `threadID`, `jobID`). 그 일이 있는 데까지 바로 간다.
    init?(notice info: [AnyHashable: Any]) {
        let open = (info["open"] as? String ?? "").split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
        let (thread, job) = (Self.number(info["threadID"]), Self.number(info["jobID"]))
        let rest = open.count > 1 ? open[1] : ""
        switch open.first ?? "" {
        case "plop": guard let url = URL(string: "plop:" + rest), let knock = Knock(url) else { return nil }; self = knock
        // 아이폰은 묻고 있는 그 스레드로, Mac 은 모두 모인 데로 간다
        case "ask", "card": self = .place(pick(.turns, thread.map { .thread($0) } ?? .turns))
        case "mine":
            let todo = Int(rest.drop { !$0.isNumber })
            self = .place(pick(.turns, thread.map { .thread($0) } ?? todo.map { .todo($0) } ?? .turns))
        case "thread": guard let id = Int(rest) ?? thread else { return nil }; self = .place(.thread(id))
        case "job": guard let id = Int(rest) ?? job else { return nil }; self = .place(.job(id))
        // 끝난 일의 번호는 일의 번호와 다르다. 함께 온 것으로 찾아간다
        case "done": self = .place(job.map { .result($0) } ?? thread.map { .thread($0) } ?? .record)
        case "memo": self = .place(Int(rest).map { .memo($0) } ?? .memos)
        case "room": guard !rest.isEmpty else { return nil }; self = .place(.room(rest))
        case "set", "settings": self = .place(.settings(Place.Setting(rawValue: rest)))
        case "keys": self = .place(.settings(.keys))
        case "use": self = .place(.settings(.usage))
        case "account": self = .place(.settings(.ai))
        case "helpNew": self = .place(.help)
        case "projects", "agenda": self = .place(.projects)
        case "notif": self = .place(.turns)
        case "compose", "drafts": self = .write("")
        case "talk", "msg": self = .place(thread.map { .thread($0) } ?? .home)
        default:
            guard let place = thread.map({ Place.thread($0) }) ?? job.map({ .result($0) }) else { return nil }
            self = .place(place)
        }
    }

    private static func number(_ value: Any?) -> Int? { value as? Int ?? (value as? String).flatMap { Int($0) } }
}
