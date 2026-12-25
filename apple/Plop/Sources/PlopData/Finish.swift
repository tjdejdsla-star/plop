import Foundation

/// 결과 카드 한 장. 대화 속에서도 결과 화면에서도 같은 것을 그린다.
public struct Finish: Sendable, Equatable {
    /// 결과 아래 한 줄: 원본에 들어갔는지, 답이 없어 건너뛴 일, PR.
    public struct Line: Sendable, Equatable, Identifiable {
        public enum State: String, Sendable {
            case landed = "in"
            /// 안 됐다. 내가 정할 것이 있다.
            case held
            case run
            /// 되돌렸거나 버렸다.
            case off
        }

        public let id: String
        public var state: State
        public var text: String
        public var line: String?
        /// 비어 있으면 글만 그린다. 같은 카드가 내 차례에 이미 떠 있을 때 그렇다.
        public var acts: [Need.Act]
    }

    public var job: Int
    public var round: Int
    public var done: Int?
    /// 이 스레드의 마지막 결과. 단추는 여기에만 붙는다.
    public var isLatest: Bool
    public var title: String?
    /// 무엇을 했는지. 끝내지 못했으면 그 까닭.
    public var head: String?
    public var missed: String?
    public var shows: [Show]
    public var files: [Made]
    public var lines: [Line]
    public var next: [Next]
    /// "…" 안에 둘 것.
    public var more: [Next]
    /// "4분 · Claude"
    public var foot: String?
    /// 아직 마지막 확인을 하고 있으면 그 말.
    public var checking: String?
    public var hasFailed: Bool
    public var changes: [Report.Pair]
    public var process: Process?
    public var worker: Worker?
    public var at: Date?
}

extension Finish {
    /// 먼저 보여 줄 하나. 만든 파일이 있으면 그것이 으뜸이고, 곁들인 그림은 그다음이다.
    public var lead: Show? { files.first.flatMap(Show.init) ?? shows.first }

    /// 결과 화면의 답에는 일 번호가 들어 있지 않아 따로 받는다.
    init?(_ json: JSON, job known: Int? = nil) {
        guard case .object = json, let job = json["job"].ref ?? known else { return nil }
        let (next, more) = Self.acts(json)
        let worker = Worker(json)
        self.init(
            job: job, round: json["round"].int ?? 0, done: json["done"].int, isLatest: json["latest"].bool ?? (known != nil),
            title: json["t"].line, head: json["head"].line, missed: json["missed"].line, shows: json["show"].all(), files: json["files"].all(),
            lines: Line.list(json["lines"]), next: next, more: more,
            foot: json["foot"].line ?? Self.foot(took: json["took"].int, worker), checking: json["checking"].line, hasFailed: json["failed"].on,
            changes: Report.pairs(json["changes"]), process: json["process"].one(), worker: worker, at: json["at"].date)
    }

    /// 새 본체는 바로 누를 것과 "…" 안에 둘 것을 나눠 준다. 옛 본체는 한 줄로 주고 자리만 적는다.
    private static func acts(_ json: JSON) -> (next: [Next], more: [Next]) {
        let next: [Next] = json["next"].all()
        if json["foot"].on || json["more"].on { return (next, json["more"].all()) }
        return (Array(next.filter(\.isUpFront).prefix(3)), next.filter { !$0.isUpFront })
    }

    private static func foot(took: Int?, _ worker: Worker?) -> String? {
        let parts = [took.map(Moment.span), worker?.ai.name].compactMap(\.self)
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }
}

extension Finish.Line {
    static func list(_ json: JSON) -> [Self] {
        json.list.enumerated().compactMap { index, row in
            guard let text = row["text"].line else { return nil }
            // 건너뛴 일이 둘이면 이름이 같다
            return Self(
                id: "\(row["id"].text ?? "").\(index)", state: row["state"].text.flatMap(State.init) ?? .off, text: text, line: row["line"].line,
                acts: row["acts"].all())
        }
    }
}

public extension Show {
    /// 결과물 하나를 손수 만든다. 소식의 "자세히", 작업 기록처럼 본체가 자리만 준 것.
    init(_ kind: Kind, _ media: Media, name: String? = nil) {
        self.kind = kind
        self.media = media
        self.name = name
    }

    /// 만든 파일을 크게 볼 때.
    init?(_ made: Made) {
        guard let media = made.media else { return nil }
        self.init(made.kind, media, name: made.name)
    }
}

/// 어떻게 했는지. 결과 아래에 접혀 있다.
public struct Process: Readable {
    public struct Phase: Sendable, Equatable, Identifiable {
        public var id: Int
        public var name: String
        public var about: String?
        public var took: String?
        public var steps: Int
        /// 일을 시작하기 전에 짠 계획.
        public var isPlan: Bool
        public var isDone: Bool
        public var isNow: Bool
        public var notes: [Note]
    }

    public struct Note: Sendable, Equatable, Identifiable {
        public var id: Int
        public var at: String?
        public var text: String
    }

    public struct Who: Sendable, Equatable, Identifiable {
        public var id: Int
        public var worker: Worker
        public var role: String?
    }

    public var phases: [Phase]
    public var who: [Who]
    public var seconds: Int?
    public var tokens: Int?
    public var changes: [Report.Pair]
    /// 무엇을 보고 됐다고 했나.
    public var basis: [String]
    /// 처음부터 끝까지의 기록.
    public var log: Show?

    public init?(_ json: JSON) {
        phases = json["phases"].list.enumerated().compactMap { Phase($1, at: $0) }
        let used = json["used"]
        who = used["who"].list.enumerated().compactMap { index, w in
            let named: JSON = ["engine": w["name"], "model": w["model"], "effort": w["effort"]]
            return Worker(named).map { Who(id: index, worker: $0, role: w["role"].line) }
        }
        seconds = used["sec"].int
        tokens = used["tokens"].int
        changes = Report.pairs(json["changes"])
        basis = json["basis"].list.compactMap(\.line)
        log = Show(["kind": "page", "url": json["log"]["url"], "name": .string(json["log"]["title"].line ?? say("작업 기록"))])
        guard !phases.isEmpty || !who.isEmpty || tokens != nil || log != nil else { return nil }
    }
}

extension Process.Phase {
    init?(_ json: JSON, at index: Int) {
        guard let name = json["name"].line else { return nil }
        self.init(
            id: index, name: name, about: json["desc"].line, took: json["time"].line, steps: json["steps"].int ?? json["steps"].list.count,
            isPlan: json["kind"].text == "plan", isDone: json["done"].on, isNow: json["now"].on,
            notes: json["items"].list.enumerated().compactMap { i, item in
                (item["text"].line ?? item.line).map { Process.Note(id: i, at: item["at"].text, text: $0) }
            })
    }
}
