import Foundation

/// 프로젝트 하나. 이름이 곧 번호다.
public struct Project: Readable, Identifiable {
    public var name: String
    public var about: String?
    /// 아직 내가 정하지 않은 것(plop 이 있을 법하다고 본 것).
    public var isMaybe: Bool
    public var isPinned: Bool
    /// 내가 설정 파일에 적어 둔 낱말로 고른 그림. 없으면 앱이 이름에서 고른다.
    public var symbol: String?
    public var updated: Date?
    /// 가장 최근 스레드 몇 개.
    public var threads: [Chat]
    public var id: String { name }

    public init?(_ json: JSON) {
        guard let name = json["name"].text else { return nil }
        self.name = name
        about = json["about"].line
        isMaybe = json["state"].text == "maybe"
        isPinned = json["pinned"].on
        symbol = json["symbol"].text
        updated = json["updated"].date
        threads = json["threads"].all()
    }

    /// 이 프로젝트를 대표하는 점.
    public var mark: Mark { threads.map(\.mark).min { $0.order < $1.order } ?? .rest }
}

/// 프로젝트 방에 오간 것 하나.
public enum Room: Sendable, Equatable, Identifiable {
    case said(id: String, text: String, at: Date?, isHome: Bool)
    case reply(id: String, text: String, isWaiting: Bool, at: Date?)
    /// 스레드들에 나눠 맡겼다. entry 는 그 요청의 번호. 방에서 골라 맡긴 것이면 요청과 결과(`receipt`)도 있다.
    case sent(id: String, lines: [Line], entry: Int? = nil, receipt: Receipt? = nil, at: Date?)
    case started(id: String, line: Line, at: Date?)
    case step(id: String, line: Line, text: String, index: Int, count: Int, at: Date?)
    case ask(id: String, line: Line, text: String, isOpen: Bool, answer: String?, at: Date?)
    case done(id: String, line: Line, job: Int?, text: String, isGood: Bool, end: End = End(), at: Date?)

    /// 끝난 일에 딸린 작은 것들.
    public struct End: Sendable, Equatable {
        /// "한글 문서 1"
        public var files: String?
        /// 못 한 것이 있다.
        public var isShort: Bool
        /// 걸린 시간("12분").
        public var time: String?

        public init(files: String? = nil, isShort: Bool = false, time: String? = nil) {
            self.files = files
            self.isShort = isShort
            self.time = time
        }

        init(_ json: JSON) {
            let files = json["files"]
            self.init(
                files: files["kind"].line.map { "\($0) \(files["n"].int ?? 1)" } ?? files.line, isShort: json["missed"].on, time: json["time"].line)
        }
    }

    /// 방에서 가리키는 스레드.
    public struct Line: Sendable, Equatable, Identifiable {
        public var id: Int
        public var title: String
        public var phase: Bench.Phase
        public var isNew: Bool
    }

    public var id: String {
        switch self {
        case .said(let id, _, _, _), .reply(let id, _, _, _), .sent(let id, _, _, _, _), .started(let id, _, _), .step(let id, _, _, _, _, _),
            .ask(let id, _, _, _, _, _), .done(let id, _, _, _, _, _, _):
            id
        }
    }

    static func list(_ json: JSON) -> [Room] {
        var seen: [String: Int] = [:]
        return json.list.compactMap { item in
            let kind = item["k"].text ?? ""
            let own = item["id"].text ?? item["job"].text ?? item["entry"].text ?? item["talk"].text ?? item["at"].text ?? ""
            let key = "\(kind):\(own)"
            let n = seen[key, default: 0]
            seen[key] = n + 1
            return Room(item, kind: kind, id: n == 0 ? key : "\(key).\(n)")
        }
    }

    private init?(_ json: JSON, kind: String, id: String) {
        let at = json["at"].date
        let line = Line(
            id: json["line"].ref ?? 0, title: json["title"].line ?? say("스레드"), phase: Bench.Phase(json["phase"].text), isNew: false)
        switch kind {
        case "me":
            self = .said(id: id, text: json["text"].text ?? "", at: at, isHome: json["via"].text == "home")
        case "reply":
            self = .reply(id: id, text: json["text"].text ?? "", isWaiting: json["wait"].on, at: at)
        case "sent":
            let lines = json["lines"].list.compactMap { l in
                l.ref.map { Line(id: $0, title: l["title"].line ?? say("스레드"), phase: Bench.Phase(l["phase"].text), isNew: l["new"].on) }
            }
            guard !lines.isEmpty else { return nil }
            self = .sent(id: id, lines: lines, entry: json["entry"].ref, receipt: Receipt(json), at: at)
        case "start":
            self = .started(id: id, line: line, at: at)
        case "step":
            guard let text = json["text"].line else { return nil }
            self = .step(id: id, line: line, text: text, index: json["i"].int ?? 0, count: json["n"].int ?? 0, at: at)
        case "ask":
            guard let what = json["what"].line else { return nil }
            self = .ask(id: id, line: line, text: what, isOpen: json["state"].text == "pending", answer: json["note"].line, at: at)
        case "done":
            self = .done(
                id: id, line: line, job: json["job"].ref, text: json["text"].text.flatMap(Plain.text) ?? line.title, isGood: json["ok"].bool ?? true,
                end: End(json["meta"]), at: at)
        default: return nil
        }
    }
}

/// 프로젝트 방.
public struct RoomPage: Readable {
    public var name: String
    public var items: [Room]
    public var hasMore: Bool
    /// 한 번에 나눠 맡길 수 있는 스레드의 수.
    public var most: Int

    public init?(_ json: JSON) {
        guard let name = json["name"].text else { return nil }
        self.name = name
        items = Room.list(json["items"])
        hasMore = json["more"].on
        most = json["assignmentLimit"].int ?? 12
    }
}

/// 지운 것들. 날이 지나면 저절로 사라진다.
public struct Trash: Readable {
    public enum Kind: String, Sendable { case project, thread, memo, addon }

    public struct Row: Sendable, Equatable, Identifiable {
        public var kind: Kind
        public var key: String
        public var title: String
        public var note: String?
        public var daysLeft: Int
        public var id: String { "\(kind.rawValue):\(key)" }
    }

    public var rows: [Row]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        func rows(_ name: String, _ kind: Kind) -> [Row] {
            json[name].list.compactMap { row in
                guard let key = row["id"].text ?? row["name"].text else { return nil }
                let count = row["threads"].int.flatMap { $0 > 0 ? say("스레드 \($0)개") : nil }
                let blank = switch kind {
                case .project: key
                case .thread: say("이름 없는 스레드")
                case .memo: say("메모")
                case .addon: say("기능")
                }
                return Row(
                    kind: kind, key: key, title: row["title"].line ?? row["name"].line ?? blank, note: count ?? row["project"].text,
                    daysLeft: max(0, row["left_days"].int ?? 0))
            }
        }
        self.rows = rows("projects", .project) + rows("threads", .thread) + rows("memos", .memo) + rows("addons", .addon)
    }
}
