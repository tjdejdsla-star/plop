import Foundation
import PlopData

/// 이 Mac 에 띄울 알림 하나. 무엇을 어떻게 띄울지만 정하고, 띄우는 것은 앱이 한다(`Mac/Notice/`).
public nonisolated struct Chime: Sendable, Equatable {
    /// 알림에 달리는 단추 묶음. 폰으로 가는 것과 같은 이름을 쓴다.
    public enum Buttons: String, Sendable, CaseIterable {
        /// 거절, 이번만, 허용.
        case ask = "HUB_ASK"
        /// 거절, 이번만 허용. 기억할 수 없는 물음.
        case two = "HUB_ASK_TWO"
        case failed = "HUB_FAILED"
        case done = "HUB_DONE"
        /// 때가 된 것: 다 했어요, 10분 뒤.
        case remind = "HUB_REMIND"
        /// 알림의 칸에 써서 답한다. 고를 것이 있으면 `picks` 가 단추로 앞에 놓인다.
        case reply = "HUB_MSG_TEXT_ONLY"
    }

    /// 같은 이름이면 앞의 것을 바꾼다.
    public var name: String
    public var title: String
    /// 제목 아래의 굵은 한 줄. 무엇에 관한 것인지.
    public var under: String
    public var text: String
    public var buttons: Buttons?
    /// 물음에 달린 고를 것.
    public var picks: [String] = []
    /// 화면 위에 띄운다. 아니면 알림 센터에만 쌓는다.
    public var pops: Bool
    public var sound: String?
    /// 알림 센터에서 함께 쌓이는 묶음.
    public var pile: String
    /// 누르면 갈 데와 답할 것. `Knock(notice:)` 이 읽는 이름들이다.
    public var info: [String: String]

    public init(name: String, title: String, under: String = "", text: String, buttons: Buttons? = nil, pops: Bool = true, sound: String? = nil, pile: String, info: [String: String]) {
        self.name = name
        self.title = title
        self.under = under
        self.text = text
        self.buttons = buttons
        self.pops = pops
        self.sound = sound
        self.pile = pile
        self.info = info
    }
}

/// 알림을 거르고 다듬는 차례. 조금 앞에 끝난 일들을 기억해서 한꺼번에 끝나면 한 장으로 묶는다.
public nonisolated struct Bell: Sendable {
    /// 알릴 때의 형편.
    public struct Around: Sendable {
        public var now: Date
        /// plop 의 창이 앞에 있다.
        public var isWatching: Bool
        /// 창에 펼쳐 둔 스레드.
        public var thread: Int?
        public var isLocked: Bool
        /// 그 스레드가 든 프로젝트.
        public var project: String?

        public init(now: Date = .now, isWatching: Bool = false, thread: Int? = nil, isLocked: Bool = false, project: String? = nil) {
            self.now = now
            self.isWatching = isWatching
            self.thread = thread
            self.isLocked = isLocked
            self.project = project
        }
    }

    private struct Ended: Sendable { let at: Date, name: String, title: String }
    private var ended: [Ended] = []
    /// 이 시간 안에 이만큼 끝나면 묶는다.
    private static let batch = (time: 120.0, count: 3)
    public static let batchName = "done-batch"

    public init() {}

    /// 띄울 것. 알릴 까닭이 없으면 nil. `also` 는 이것이 대신하므로 거둘 것들.
    public mutating func ring(_ ring: Ring, _ notice: Notice?, _ around: Around) -> (chime: Chime, also: [String])? {
        guard ring.kind != .clear, !ring.isQuick, ring.level != 5 else { return nil }
        // 보고 있는 스레드에서 일어난 일은 눈앞에 이미 보인다
        if around.isWatching, let thread = ring.thread, thread == around.thread { return nil }
        let isMine = ring.level <= 2
        let isHushed = !isMine && (notice?.isQuiet == true || when(ring, notice) == .off || isMuted(ring, notice, around))
        var chime = write(ring, hides: notice?.hides == true && around.isLocked)
        chime.pops = isMine ? !around.isWatching : !isHushed && (!around.isWatching || when(ring, notice) == .always)
        // 소식은 늘 받기로 했을 때만 띄운다. 폰에도 소식은 울리지 않는다
        if ring.level == 6, notice?.news != .always { chime.pops = false }
        let sounds = switch notice?.sound ?? .all { case .off: false; case .ask: isMine; case .all: true }
        if chime.pops, sounds { chime.sound = Self.sound(ring.level) }
        let also = ring.kind == .done ? gather(&chime, ring, around) : []
        return (chime, also)
    }

    /// 짧은 사이에 여럿이 끝나면 한 장으로 고쳐 쓰고, 앞에 띄운 낱장들의 이름을 준다.
    private mutating func gather(_ chime: inout Chime, _ ring: Ring, _ around: Around) -> [String] {
        ended.removeAll { around.now.timeIntervalSince($0.at) >= Self.batch.time || $0.name == chime.name }
        ended.append(Ended(at: around.now, name: chime.name, title: ring.title))
        guard ended.count >= Self.batch.count else { return [] }
        chime.title = say("끝난 일 \(ended.count)개")
        if !chime.text.isEmpty { chime.text = ended.suffix(3).map(\.title).joined(separator: " · ") }
        chime.under = ""
        chime.name = Self.batchName
        chime.buttons = nil
        chime.info["open"] = "record"
        return ended.map(\.name)
    }

    private func when(_ ring: Ring, _ notice: Notice?) -> Notice.When? {
        switch ring.level {
        case 3: notice?.problem
        case 4: notice?.done
        case 6: notice?.news
        default: nil
        }
    }

    private func isMuted(_ ring: Ring, _ notice: Notice?, _ around: Around) -> Bool {
        guard let notice else { return false }
        return ring.thread.map(notice.mutedThreads.contains) ?? false || around.project.map(notice.mutedProjects.contains) ?? false
    }

    // MARK: 글

    /// 명령 원문과 경로는 쓰지 않는다. 알림은 다른 사람도 볼 수 있다.
    private func write(_ ring: Ring, hides: Bool) -> Chime {
        let (title, under, text) = hides ? Self.hidden(ring) : Self.words(ring)
        var info = ["open": ring.open ?? "", "level": String(ring.level)]
        for (key, id) in [("threadID", ring.thread), ("jobID", ring.job), ("askID", ring.ask), ("msgID", ring.message)] { info[key] = id.map(String.init) }
        return Chime(
            name: ring.names.first ?? UUID().uuidString, title: title, under: under, text: text,
            // 무엇을 묻는지 안 보이는 채로 허용할 수는 없다
            buttons: hides ? nil : Self.buttons(ring), pops: true, sound: nil, pile: Self.pile(ring), info: info)
    }

    private static func words(_ ring: Ring) -> (String, String, String) {
        switch ring.kind {
        case .ask:
            let here = ring.isHere ? say("Mac 앞에서 직접 해야 하는 일이에요.") : nil
            let plain = [ring.plain.map { line($0, 160) }, here].compactMap(\.self).joined(separator: "\n")
            return (ring.isClosing ? say("5분 뒤 닫혀요") : say("내 차례예요"), line(ring.title, 60), plain.isEmpty ? say("허용하거나 거절해 주세요") : plain)
        case .done: return (say("끝났어요"), "", [line(ring.title, 60), line(ring.text, 100)].filter { !$0.isEmpty }.joined(separator: "\n"))
        case .failed: return (say("멈춘 일이 있어요"), "", line(ring.title, 120))
        case .news: return (line(ring.title, 40), about(ring), String(ring.text.trimmingCharacters(in: .whitespacesAndNewlines).prefix(400)))
        default: return (line(ring.title, 60), "", line(ring.text, 180))
        }
    }

    private static func about(_ ring: Ring) -> String {
        switch ring.said {
        case _ where ring.isWaiting: say("내 차례예요")
        case "alert": say("주의")
        case "report": say("보고")
        case "ask": say("물음")
        case nil: ""
        default: say("알림")
        }
    }

    private static func hidden(_ ring: Ring) -> (String, String, String) {
        switch ring.kind {
        case .ask, .turn: (say("내 차례예요"), "", say("plop 에서 확인해 주세요"))
        case .done: (say("끝났어요"), "", "")
        case .failed: (say("멈춘 일이 있어요"), "", "")
        default: ("plop", "", say("새 소식이 있어요"))
        }
    }

    private static func buttons(_ ring: Ring) -> Chime.Buttons? {
        switch ring.kind {
        case .ask where !ring.isHere && !ring.needsLook && ring.ask != nil: ring.isTwo ? .two : .ask
        case .failed where ring.job != nil: .failed
        case .done where ring.job != nil: .done
        case .news where ring.isWaiting && ring.message != nil: .reply
        case .news where ring.level == 2: .remind
        default: nil
        }
    }

    /// 이름은 PlopWater 의 `Bells` 가 떼어 두는 것과 같다. 소식은 macOS 의 소리로 울린다.
    private static func sound(_ level: Int) -> String? { (1...4).contains(level) ? "plop-bell-\(level).caf" : level == 6 ? "default" : nil }

    private static func pile(_ ring: Ring) -> String {
        switch ring.level {
        // 같은 데서 온 말끼리 쌓는다
        case 1 where ring.kind == .news, 4 where ring.kind == .news, 6 where ring.kind == .news: "agent-\(line(ring.title, 40))"
        case 1: "ask"
        case 2: "remind"
        case 3: "trouble"
        case 6: "news"
        default: "done"
        }
    }

    private static func line(_ text: String, _ most: Int) -> String {
        let first = text.split(whereSeparator: \.isNewline).first.map { $0.split(whereSeparator: \.isWhitespace).joined(separator: " ") } ?? ""
        return first.count > most ? first.prefix(most - 1) + "…" : first
    }
}

// MARK: 알림에서 답하기

/// 알림의 단추로 답한 끝.
public nonisolated enum Answered: Sendable, Equatable {
    case done
    /// 다른 데서 먼저 답했거나 시간이 지났다.
    case late
    case failed(String)
}

extension Plop {
    /// 카드를 거치지 않고 물음 번호로 답한다. 이어져 있지 않아도 한 번은 해 본다.
    public func answer(ask: Int, _ answer: Ask.Answer) async -> Answered {
        await answered(API.answer(ask: ask, answer), guess { $0.close(ask: ask) })
    }

    public func answer(message: Int, _ text: String) async -> Answered {
        await answered(API.reply(message: message, text), guess { $0.answered(message) })
    }

    public func answer(message: Int, option: Int) async -> Answered {
        await answered(API.reply(message: message, option: option), guess { $0.answered(message) })
    }

    /// 알림에서 "다 했어요".
    public func finish(todo: Int) async -> Answered {
        await answered(API.check(todo: todo, done: true), guess { world in if let i = world.todos.firstIndex(where: { $0.id == todo }) { world.todos[i].isDone = true } })
    }

    /// 알림에서 "다시 하기".
    public func again(job: Int) async -> Answered { await answered(API.retry(job: job), guess { _ in }) }

    /// 알림으로 이미 읽은 말. 닿지 않아도 사람에게 알릴 일은 아니다.
    public func seen(message: Int) async { _ = try? await wire.tell(API.read(message: message)) }

    /// 그 물음에 달린 고를 것. 소리가 먼저 오고 목록이 조금 뒤에 올 수 있어 잠깐 기다려 본다.
    public func picks(message: Int) async -> [String] {
        for _ in 0..<10 {
            if let news = work.news.first(where: { $0.id == message }) { return news.options }
            try? await Task.sleep(for: .milliseconds(200))
        }
        return []
    }

    private func answered(_ call: Call, _ cover: Cover) async -> Answered {
        do throws(Fault) {
            try await wire.tell(call)
            cover(true)
            return .done
        } catch {
            cover(false)
            if case .refused(let status, _) = error, [404, 409, 410].contains(status) { return .late }
            return .failed(error.line)
        }
    }

    /// 이 컴퓨터에서 plop 을 보고 있다고 알린다. 그동안 폰은 울리지 않는다.
    public func looking(isVisible: Bool, thread: Int?) async { _ = try? await wire.tell(API.looking(from: "mac-app", isVisible: isVisible, thread: thread)) }
}
