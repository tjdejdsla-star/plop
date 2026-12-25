import Foundation

/// 맡긴 일 하나.
public struct Job: Readable, Identifiable {
    /// 지금 어디쯤인가. 본체는 여러 칸에 나눠 적는다. 여기서 한 번만 정하고 어디서도 다시 따지지 않는다.
    public enum Phase: Sendable, Hashable {
        /// 누가 할지 나누는 중.
        case sorting
        /// 차례를 기다린다. 왜 아직인지.
        case waiting(why: String?)
        /// 하는 중. 지금 하는 것.
        case working(now: String?)
        /// 내 답을 기다린다.
        case asking
        case failed(why: String?)
        case done
        case canceled

        /// 끝나서 더 움직이지 않는다.
        public var isOver: Bool {
            switch self {
            case .failed, .done, .canceled: true
            default: false
            }
        }
    }

    public let id: Int
    public var title: String
    /// 내가 적은 말 그대로.
    public var asked: String?
    public var phase: Phase
    public var project: String?
    public var worker: Worker?
    /// 왜 이 AI 인지.
    public var pick: Pick?
    public var steps: [Step]
    public var handoff: Handoff?
    public var basis: Basis?
    public var review: Review?
    /// 쓴 시간과 양. `usedSoFar` 면 아직 늘고 있다.
    public var used: String?
    public var usedSoFar: Bool
    public var estimate: String?
    public var report: Report?
    public var summary: String?
    public var rate: Int
    /// 여러 일로 나눠 하는 큰 일.
    public var isLarge: Bool
    public var canRetry: Bool

    public init?(_ json: JSON) {
        guard let id = json.ref else { return nil }
        self.id = id
        title = json["title"].line ?? json["raw"].line ?? say("이름 없는 일")
        asked = json["raw"].text
        project = json["topic"].text
        pick = json["pick"].one()
        worker = pick?.worker ?? Worker(json)
        isLarge = json["kind"].text == "project"
        steps = Step.list(isLarge ? json["missions"] : json["plan"])
        phase = Self.phase(json, steps: steps)
        handoff = json["handoff"].one()
        basis = json["requestContext"].one()
        review = json["council"]["review"].one()
        used = json["used"]["text"].text
        usedSoFar = json["used"]["so_far"].on
        estimate = json["estimate"]["text"].text ?? json["estimate"].text
        report = json["report"].one()
        summary = json["result"]["summary"].line
        rate = json["rate"].int ?? 0
        canRetry = json["execution"]["can_retry"].bool ?? (json["status"].text == "failed")
    }

    private static func phase(_ json: JSON, steps: [Step]) -> Phase {
        let status = json["status"].text ?? ""
        let why = json["wait_why"].line
        let now = json["now"].line
        if status == "done" { return .done }
        if status == "canceled" { return .canceled }
        if status == "failed" || json["failed"].on {
            return .failed(why: json["execution"]["reason"].line ?? json["error"].line ?? json["failed"].line)
        }
        if json["waiting"].on { return .asking }
        // 차례를 기다리는 까닭이 있으면, 앞서 하던 걸음이 남아 있어도 지금은 멈춰 있는 것이다
        if let why { return .waiting(why: why) }
        if status == "running" || now != nil || steps.contains(where: { $0.state == .now }) {
            return .working(now: now ?? steps.first { $0.state == .now }?.title)
        }
        return status == "planning" ? .sorting : .waiting(why: nil)
    }

    /// 지금 하는 걸음의 차례(0부터).
    public var at: Int? { steps.firstIndex { $0.state == .now } }
}

/// 일을 나눈 걸음.
public struct Step: Sendable, Equatable, Identifiable {
    public enum State: Sendable, Hashable {
        case ahead, now, mine, done, failed

        /// 본체는 한 글자로 적는다: d 끝남, c·r 하는 중, m 내 차례, f 막힘, w 아직.
        init(_ mark: String?) {
            self =
                switch mark {
                case "d": .done
                case "c", "r": .now
                case "m": .mine
                case "f": .failed
                default: .ahead
                }
        }
    }

    public let id: String
    public var title: String
    public var state: State
    public var worker: Worker?
    public var why: String?
    public var error: String?
    /// 이어서 시킨 차례면 몇 번째인지. 처음 맡긴 것은 0.
    public var round: Int
    public var canEdit: Bool
    /// 따로 도는 일이면 그 번호. 이 걸음만 AI 를 바꾸거나 다시 할 수 있다.
    public var job: Int?
    /// 이 걸음 안의 작은 걸음.
    public var inner: [Step]

    static func list(_ json: JSON) -> [Step] {
        json.list.enumerated().compactMap { Step($1, at: $0) }
    }

    init?(_ json: JSON, at index: Int) {
        guard let title = json["t"].line ?? json["title"].line ?? json["what"].line else { return nil }
        self.title = title
        let own = json["job_id"].int ?? json["job"].int ?? json["id"].int
        job = own
        // 같은 일이 여러 걸음을 맡기도 해서 차례를 함께 적는다
        id = own.map { "\($0).\(index)" } ?? String(index)
        state = json["error"].on ? .failed : State(json["s"].text)
        worker = Worker(json)
        why = json["why"].line
        error = json["error"].line
        round = json["followup"].int ?? (json["followup"].on ? 1 : 0)
        canEdit = json["editable"].on
        inner = Step.list(json["plan"])
    }
}

/// 맡길 때 고른 폴더와 권한. 지나간 것이라 보이기만 하고, 보인다고 그 폴더가 열리는 것도 아니다.
public struct Basis: Readable, Hashable {
    public var folder: String?
    public var refs: [String]
    public var level: Level?

    public init?(_ json: JSON) {
        folder = json["path"].text
        refs = json["refs"].list.compactMap(\.text)
        level = json["permission"].text.flatMap(Level.init)
        if folder == nil, refs.isEmpty, level == nil { return nil }
    }
}

/// 왜 이 AI 를 골랐나.
public struct Pick: Readable {
    public var worker: Worker?
    public var why: String?
    /// 내가 직접 골랐다.
    public var isMine: Bool

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        worker = Worker(json)
        why = json["why"].line
        isMine = json["by"].text == "you"
    }
}

/// 막혀서 다른 AI 가 이어받은 것.
public struct Handoff: Readable {
    public enum Cause: String, Sendable { case limit, empty, timeout, down, login, orphan }

    public var count: Int
    public var from: AI?
    public var to: AI?
    public var cause: Cause?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        count = json["n"].int ?? 1
        from = AI(engine: json["from"].text)
        to = AI(engine: json["to"].text)
        cause = json["fail"].text.flatMap(Cause.init)
    }

    /// 끊긴 까닭. 이어지는 말의 앞에 온다.
    private var why: String {
        switch cause {
        case .limit: say("한도로 끊겨")
        case .empty: say("빈 결과로 끝나")
        case .timeout: say("시간이 다 돼 끊겨")
        case .down: say("답 없이 멈춰")
        case .login: say("로그인이 풀려")
        case .orphan: say("plop 이 다시 켜지는 사이 끊겨")
        case nil: say("멈춰")
        }
    }

    /// 화면의 한 줄. 어느 AI 인지는 앞의 점이 말한다.
    public var line: String { to == nil ? say("\(why) 다른 AI 가 이어받을 차례예요") : say("\(why) 다른 AI 가 이어받았어요") }

    /// 화면을 읽어 줄 때. 점을 볼 수 없어 이름을 말한다.
    public var spoken: String {
        let old = from?.name ?? say("앞 AI")
        guard let to else { return say("\(old) \(why) 인계 대기") }
        return say("\(old) \(why) \(to.name)가 인계 완료")
    }
}

/// 다른 AI 가 결과를 한 번 더 본 것.
public struct Review: Readable {
    public var by: AI?
    public var isGood: Bool
    /// 보고 나서 고쳤다.
    public var isFixed: Bool

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        by = AI(engine: json["by"].text)
        isGood = json["ok"].bool ?? true
        isFixed = json["fixed"].on || json["fix"].on
    }
}
