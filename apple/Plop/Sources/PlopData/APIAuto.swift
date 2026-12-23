import Foundation

// MARK: - 메모

extension API {
    public struct MemoFilter: Sendable, Hashable {
        public var text: String?
        public var state: Memo.State?
        public var isArchived: Bool

        public init(text: String? = nil, state: Memo.State? = nil, isArchived: Bool = false) {
            self.text = text
            self.state = state
            self.isArchived = isArchived
        }
    }

    public static func memos(_ filter: MemoFilter = .init()) -> Query<MemoPage> {
        Query(get("/memos", ["q": filter.text, "state": filter.state?.rawValue, "archived": filter.isArchived ? "1" : nil]))
    }

    public static func memo(_ id: Int) -> Query<Memo> { Query(get("/memos/\(id)"), at: "item") }

    public static func add(memo text: String, url: URL? = nil, files: [Line.Attachment] = []) -> Query<Memo> {
        Query(
            post(
                "/memos",
                [
                    "text": .string(text), "url": JSON(url?.absoluteString),
                    "files": .array(files.map { ["name": .string($0.name), "type": .string($0.type), "data": .string($0.data.base64EncodedString())] }),
                ], patience: files.isEmpty ? 30 : 300), at: "item")
    }

    /// 메모로 일을 시작한다.
    public static func apply(memo: Int, idea: Int? = nil, words: String? = nil, place: String? = nil) -> Query<Memo> {
        Query(
            post("/memos/\(memo)/apply", ["to": "task", "proposal_index": JSON(idea), "line": JSON(words), "program": JSON(place)], patience: 40),
            at: "item")
    }

    /// 때가 되면 다시 보여 주기("내일 아침에").
    public static func remind(memo: Int, _ words: String) -> Query<Memo> {
        Query(post("/memos/\(memo)/apply", ["to": "remind", "line": .string(words)], patience: 40), at: "item")
    }

    public static func say(memo: Int, _ text: String) -> Query<Memo> { Query(post("/memos/\(memo)/note", ["text": .string(text)]), at: "item") }

    public enum MemoAct: String, Sendable {
        case later, fold, unfold, seen, relook, unapply, unremind, delete, undelete
    }
    public static func memo(_ id: Int, _ act: MemoAct) -> Call { post("/memos/\(id)/\(act.rawValue)") }

    public static func pin(memo: Int, _ on: Bool) -> Call { post("/memos/\(memo)", ["pinned": .bool(on)]) }
    public static func archive(memo: Int, _ on: Bool) -> Call { post("/memos/\(memo)", ["archived": .bool(on)]) }
    public static func rename(memo: Int, _ title: String) -> Call { post("/memos/\(memo)", ["title": .string(title)]) }
    public static func write(memo: Int, _ text: String) -> Call { post("/memos/\(memo)/edit", ["text": .string(text)]) }
}

// MARK: - 먼저 꺼낸 생각

extension API {
    public static let tips = Query<TipPage>(get("/suggest"))
    public enum TipAct: String, Sendable { case open, keep, unkeep, hide, unhide, more, later }
    public static func tip(_ id: Int, _ act: TipAct) -> Call { post("/suggest/\(id)/\(act.rawValue)") }
    public static func apply(tip: Int, words: String? = nil) -> Call { post("/suggest/\(tip)/apply", ["line": JSON(words)], patience: 40) }
    public static let moreTips = post("/suggest/run", patience: 60)
}

public struct TipPage: Readable {
    public var isOn: Bool
    public var isBusy: Bool
    public var fresh: [Tip]
    public var kept: [Tip]
    public var hidden: [Tip]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        isOn = json["on"].bool ?? true
        isBusy = json["busy"].on || json["more_busy"].on
        fresh = json["new"].all()
        kept = json["kept"].all()
        hidden = json["hidden"].all()
    }
}

// MARK: - 자동화

extension API {
    public struct BookingForm: Sendable, Hashable {
        public var text: String
        /// "매일 아침 8시"
        public var when: String?
        public var thread: Int?
        public var project: String?
        public var engine: String?
        public var isQuiet: Bool?
        public var most: Int?
        public var until: String?
        public var file: String?
        public var web: String?
        public var mail: String?

        public init(_ text: String, when: String? = nil) {
            self.text = text
            self.when = when
        }

        var body: JSON {
            var out: [String: JSON] = ["text": .string(text)]
            if let when { out["when"] = .string(when) }
            if let thread { out["thread"] = .int(thread) }
            if let project { out["project"] = .string(project) }
            if let engine { out["engine"] = .string(engine) }
            if let isQuiet { out["quiet"] = .bool(isQuiet) }
            if let most { out["max_runs"] = .int(most) }
            if let until { out["until"] = .string(until) }
            let checks = [("file", file), ("url", web), ("mail", mail)].compactMap { key, value in value.map { (key, JSON.string($0)) } }
            if !checks.isEmpty { out["checks"] = .object(Dictionary(checks) { $1 }) }
            return .object(out)
        }
    }

    public static let bookings = Query<[Booking]>.list(get("/schedule"), at: "schedule")
    public static func add(booking: BookingForm) -> Query<Booking> { Query(post("/schedule", booking.body, patience: 60), at: "item") }
    public static func edit(booking id: Int, _ form: BookingForm) -> Query<Booking> {
        Query(post("/schedule/\(id)", form.body, patience: 60), at: "item")
    }
    /// 적은 말을 어떻게 알아들었는지 미리 본다.
    public static func preview(booking: BookingForm) -> Query<BookingDraft> { Query(post("/schedule/preview", booking.body, patience: 60)) }

    public enum BookingAct: String, Sendable { case pause, resume, cancel, run }
    public static func booking(_ id: Int, _ act: BookingAct) -> Call { post("/schedule/\(id)/\(act.rawValue)") }

    public static func days(from: String, to: String) -> Query<[Day]> { .list(get("/days", ["from": from, "to": to]), at: "days") }
}

// MARK: - 신호와 더한 기능

extension API {
    public static let signals = Query<[Signal]>.list(get("/signals"), at: "sources")
    public static func set(signal id: String, on: Bool? = nil, move: Signal.Move? = nil) -> Call {
        var body: [String: JSON] = [:]
        if let on { body["on"] = .bool(on) }
        if let move { body["do"] = .string(move.rawValue) }
        return post("/signals/source/\(escape(id))", .object(body))
    }
    public enum SignalAct: String, Sendable { case go, skip, trust }
    public static func signal(_ id: Int, _ act: SignalAct) -> Call { post("/signals/\(id)/\(act.rawValue)") }

    public static let addons = Query<[Addon]>.list(get("/addons"), at: "addons")
    public static func set(addon id: String, on: Bool) -> Call { post("/addons/\(escape(id))", ["on": .bool(on)]) }
    public enum AddonAct: String, Sendable { case run, delete, restore }
    public static func addon(_ id: String, _ act: AddonAct) -> Call { post("/addons/\(escape(id))/\(act.rawValue)", patience: 60) }
    public static func edit(addon id: String, _ text: String) -> Call { post("/addons/\(escape(id))/edit", ["text": .string(text)], patience: 60) }

    /// 말로 적으면 어떤 기능이 될지 계획을 만든다.
    public static func plan(addon text: String) -> Query<AddonPlan> { Query(post("/addons/plan", ["text": .string(text)], patience: 60), at: "plan") }
    public static func plan(_ id: Int) -> Query<AddonPlan> { Query(get("/addons/plan/\(id)"), at: "plan") }
    public static func revise(plan id: Int, _ text: String) -> Query<AddonPlan> {
        Query(post("/addons/plan/\(id)/revise", ["text": .string(text)], patience: 60), at: "plan")
    }
    public static func attach(plan id: Int) -> Call { post("/addons/plan/\(id)/attach", patience: 60) }
    public static func drop(plan id: Int) -> Call { post("/addons/plan/\(id)/drop") }
}
