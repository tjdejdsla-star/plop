import Foundation

/// 본체의 주소표. 다른 어디에도 주소를 적지 않는다.
///
///     let detail = try await plop.ask(API.thread(12))     // 읽는 것은 답의 꼴이 정해져 있다
///     try await plop.tell(API.pin(thread: 12, true))      // 시키는 것은 됐는지만 안다
public enum API {
    static func get(_ path: String, _ query: [String: String?] = [:], patience: TimeInterval = 20) -> Call {
        // 차례를 정해 두어야 같은 물음이 같은 글이 된다
        let pairs = query.compactMap { key, value in value.map { "\(key)=\(escape($0))" } }.sorted()
        return Call(.get, pairs.isEmpty ? path : "\(path)?\(pairs.joined(separator: "&"))", patience: patience)
    }

    static func post(_ path: String, _ body: JSON = [:], patience: TimeInterval = 20) -> Call {
        Call(.post, path, body: body.data, headers: ["content-type": "application/json"], patience: patience)
    }

    /// 이름이 주소의 한 도막이 될 때. 빗금과 물음표까지 바꾼다.
    static func escape(_ text: String) -> String {
        text.addingPercentEncoding(withAllowedCharacters: plain) ?? ""
    }

    private static let plain = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")

    /// 답에 든 단추처럼 본체가 적어 준 주소. 답하는 곳으로 정해진 자리만 받는다.
    static func given(path: String?, body: JSON) -> Call? {
        guard let path, !path.contains(".."), !path.contains("//"), !path.contains(where: { $0.isWhitespace || $0 == "\\" }),
            doors.contains(where: path.hasPrefix)
        else { return nil }
        return post(path, body.isNull ? [:] : body)
    }

    private static let doors = [
        "/ask/", "/mine/", "/msg/", "/jobs/", "/addons/", "/signals/", "/memos/", "/threads/", "/site/", "/schedule/", "/phone/", "/guard/skip",
    ]
}

/// 읽는 물음 하나와 그 답의 꼴.
public struct Query<Answer: Sendable>: Sendable {
    public var call: Call
    public var read: @Sendable (JSON) -> Answer?

    public init(_ call: Call, read: @escaping @Sendable (JSON) -> Answer?) {
        self.call = call
        self.read = read
    }

    init(_ call: Call) where Answer: Readable {
        self.init(call) { Answer($0) }
    }

    /// 답의 한 칸만 볼 때.
    init(_ call: Call, at key: String) where Answer: Readable {
        self.init(call) { Answer($0[key]) }
    }

    /// 목록이 든 칸을 볼 때.
    static func list<T: Readable>(_ call: Call, at key: String) -> Query<[T]> where Answer == [T] {
        Query<[T]>(call) { json in
            if case .array = json[key] { return json[key].all() }
            return nil
        }
    }
}

// MARK: - 소식

extension API {
    /// 열어 두면 바뀐 것만 흘러온다.
    public static let events = Call(.get, "/events?part=1", headers: ["accept": "text/event-stream"], patience: 15)
    /// 지금의 모든 것 한 번.
    public static let state = Query<JSON>(get("/state")) { json in
        if case .object = json { return json }
        return nil
    }
}

// MARK: - 내 답

extension API {
    public static func answer(ask: Int, _ answer: Ask.Answer, note: String? = nil, fix: String? = nil) -> Call {
        var body: [String: JSON] = [:]
        switch answer {
        case .deny: body["allow"] = false
        case .allow(let span):
            body["allow"] = true
            switch span {
            case .once: body["scope"] = "once"
            case .job: body["scope"] = "job"
            case .always: body["scope"] = "always"
            case .asTold: break
            }
        case .pick(let n): body["pick"] = .int(n)
        case .words(let text): body["text"] = .string(text)
        }
        if let note { body["note"] = .string(note) }
        if let fix { body["fix"] = .string(fix) }
        return post("/ask/\(ask)", .object(body))
    }

    /// 여럿을 한 번에. 중요한 것은 본체가 남겨 둔다.
    public static func answer(asks: [Int], allow: Bool) -> Call {
        post("/asks/selected", ["ids": .array(asks.map(JSON.int)), "allow": .bool(allow)])
    }

    public static func check(todo: Int, done: Bool) -> Call { post("/mine/m\(todo)", ["done": .bool(done)]) }
    public static func rename(todo: Int, _ title: String) -> Call { post("/mine/m\(todo)", ["title": .string(title)]) }
    public static func drop(todo: Int) -> Call { post("/mine/m\(todo)/drop") }

    public static func reply(message: Int, _ text: String) -> Call { post("/msg/\(message)/reply", ["text": .string(text)]) }
    public static func reply(message: Int, option: Int) -> Call { post("/msg/\(message)/reply", ["option": .int(option)]) }
    public static func read(message: Int) -> Call { post("/msg/\(message)/read") }
    public static let readAllMessages = post("/msg/read")
    /// 답하지 않고 내 차례에서 뺀다.
    public static func close(message: Int, undo: Bool = false) -> Call { post("/msg/\(message)/close", undo ? ["undo": true] : [:]) }
    /// 몇 초 뒤에 하기로 한 허용을 거둔다.
    public static func takeBack(ask: Int) -> Call { post("/ask/\(ask)/undo") }
}

// MARK: - 일

extension API {
    public static func job(_ id: Int) -> Query<JobPage> { Query(get("/jobs/\(id)", ["desktop": "1", "cards": "3"]), at: "job") }
    public static func retry(job: Int) -> Call { post("/jobs/\(job)/retry") }
    public static func cancel(job: Int) -> Call { post("/jobs/\(job)/cancel") }
    public static func pause(job: Int) -> Call { post("/jobs/\(job)/pause") }
    public static func resume(job: Int) -> Call { post("/jobs/\(job)/resume") }
    public static func seen(job: Int) -> Call { post("/jobs/\(job)/seen") }
    public static func follow(job: Int, _ text: String) -> Call { post("/jobs/\(job)/followup", ["text": .string(text)]) }
    /// 1 좋음, -1 아쉬움, 0 없던 것으로.
    public static func rate(job: Int, _ rate: Int) -> Call { post("/jobs/\(job)/rate", ["rate": .int(rate)]) }
    public static func pick(job: Int, draft: String, note: String? = nil) -> Call {
        post("/jobs/\(job)/pick", ["key": .string(draft), "note": JSON(note)])
    }
    public static func moreDrafts(job: Int, note: String? = nil) -> Call { post("/jobs/\(job)/pick", ["again": true, "note": JSON(note)]) }

    /// 다른 AI 에게 맡긴다. `again` 이면 처음부터 다시 한다.
    public static func assign(job: Int, engine: String, model: String?, effort: Effort?, again: Bool) -> Call {
        post(
            "/jobs/\(job)/config",
            ["engine": .string(engine), "model": JSON(model), "effort": JSON(effort?.rawValue), "rerun": .bool(again)])
    }

    public static func explain(job: Int) -> Query<String> {
        Query(post("/jobs/\(job)/explain", patience: 120)) { $0["text"].text }
    }
    public static func changes(job: Int) -> Query<Changes> { Query(get("/jobs/\(job)/diff")) }
    public static func order(jobs: [Int]) -> Call { post("/order", ["ids": .array(jobs.map(JSON.int))]) }
    /// 새 일을 시작하지 않게 멈추거나 다시 시작한다.
    public static func hold(_ on: Bool) -> Call { post("/worker", ["action": on ? "pause" : "resume"]) }
    /// 하던 일과 기다리던 일을 모두 그만두고 새 일도 시작하지 않는다.
    public static let stopAll = post("/worker", ["action": "stop_all"])
}

/// 일 하나를 펼친 것.
public struct JobPage: Readable {
    public struct Note: Sendable, Equatable, Identifiable {
        public var id: Int
        public var text: String
        public var at: Date?
        /// 몇째 단계를 하다 남긴 말인지(0부터).
        public var step: Int?
        /// 물어보지 않고 허용한 것이다. 글은 그 까닭이다.
        public var isAllowed = false
    }

    /// 이 일을 맡았던 AI. 끝났으면 `end` 가 있다(잘 끝났으면 true).
    public struct Run: Sendable, Equatable {
        public var ai: AI
        public var end: Bool?
    }

    public var job: Job
    public var thread: Int?
    /// AI 마다 마지막 것 하나씩.
    public var runs: [Run]
    public var need: Need?
    /// 맡긴 말 전부.
    public var asked: String?
    /// 결과 글 그대로(마크다운).
    public var result: String?
    public var notes: [Note]
    public var logs: [StepLog]
    /// 쓴 양을 적은 줄들. 끝난 일에만 있다.
    public var spent: [String]
    public var process: Process?
    public var shows: [Show]
    public var next: [Next]
    /// 끝난 일이면 결과 카드. 대화 속의 것과 같다.
    public var finish: Finish?

    /// 지금 읽을 수 있는 글. 결과가 아직 없으면 멈춘 까닭이나 지금 하는 것.
    public var words: String? {
        if let result { return result }
        return switch job.phase {
        case .waiting(let why), .failed(let why): why
        // 걸음의 이름뿐이면 읽을 글이 아니다
        case .working(let now): job.steps.contains { $0.title == now } ? nil : now
        case .sorting, .asking, .done, .canceled: nil
        }
    }

    public init?(_ json: JSON) {
        guard let job = Job(json) else { return nil }
        self.job = job
        thread = json["thread"].ref
        runs = json["runs"].list.reduce(into: []) { all, run in
            guard let ai = AI(engine: run["engine"].text, model: run["model"].text) else { return }
            all.removeAll { $0.ai == ai }
            all.append(Run(ai: ai, end: run["finished"].date == nil ? nil : run["ok"].on))
        }
        need = json["need"].one()
        asked = json["body"].text ?? job.asked
        result = json["result_text"].text ?? job.report?.said
        notes = Note.list(json["notes"])
        logs = json["step_details"].all()
        spent = json["meter"]["lines"].list.compactMap(\.line)
        process = json["process"].one()
        shows = json["show"].all()
        next = json["next"].all()
        finish = Finish(json["card"], job: job.id)
    }
}
