import Foundation

/// 내 차례의 것 하나. 카드 한 장이 하나다. 배지, 왼쪽 메뉴, 위젯이 모두 이 목록의 길이를 센다.
public struct Turn: Sendable, Equatable, Identifiable {
    public var need: Need
    /// 이 카드가 걸린 스레드.
    public var thread: Int?
    /// 스레드 이름. 스레드가 없으면 누가 물었는지.
    public var title: String
    public var project: String?
    public var at: Date?
    /// 일을 맡은 AI. 이름 앞의 점으로만 보인다.
    public var ai: AI?

    public var id: String { need.ref }

    public init(_ need: Need, in thread: Int?, title: String, project: String? = nil, at: Date? = nil, ai: AI? = nil) {
        self.need = need
        self.thread = thread
        self.title = title
        self.project = project
        self.at = at
        self.ai = ai
    }
}

extension Turn {
    /// 스레드에 걸린 카드. 걸린 것이 없으면 nil.
    public init?(_ chat: Chat) {
        guard let need = chat.need else { return nil }
        self.init(need, in: chat.id, title: chat.title, project: chat.project, at: chat.updated, ai: chat.worker ?? chat.ais.first)
    }

    init(_ ask: Ask, in chat: Chat?) {
        let asker = ask.origin.map { [$0.name ?? $0.app, $0.place].compactMap(\.self).joined(separator: " · ") }
        self.init(
            ask.need, in: chat?.id ?? ask.thread, title: chat?.title ?? asker ?? ask.jobTitle ?? "plop", project: chat?.project, at: chat?.updated,
            ai: chat?.worker ?? chat?.ais.first)
    }

    init(_ news: News) {
        self.init(Need(news), in: nil, title: news.who ?? "plop", at: news.at)
    }

    /// 지금 답할 것 모두. 같은 카드는 한 번만 나온다. AI 가 멈춰 서서 묻는 것이 먼저, 그다음 스레드에 걸린 것, 소식은 새것부터 맨 뒤다.
    public static func all(mine: [Chat], others: [Chat] = [], asks: [Ask], news: [News], now: Date = .now) -> [Turn] {
        let whole = Dictionary(asks.map { ($0.need.ref, $0.need) }) { first, _ in first }
        let chats = Dictionary((mine + others).map { ($0.id, $0) }) { first, _ in first }
        var seen = Set<String>()
        var all: [Turn] = []
        func add(_ turn: Turn) {
            if seen.insert(turn.id).inserted { all.append(turn) }
        }
        for chat in mine {
            if var turn = Turn(chat) {
                if let same = whole[turn.id] { turn.need.fill(from: same) }
                add(turn)
            } else if chat.mark == .mine {
                let need = Need(ref: "thread:\(chat.id)", kind: .check, text: chat.line ?? say("확인해 주세요"))
                add(Turn(need, in: chat.id, title: chat.title, project: chat.project, at: chat.updated, ai: chat.worker ?? chat.ais.first))
            }
            for ask in asks where ask.thread == chat.id { add(Turn(ask, in: chat)) }
        }
        for ask in asks { add(Turn(ask, in: ask.thread.flatMap { chats[$0] })) }
        let place = Dictionary(asks.enumerated().map { ($1.need.ref, $0) }) { first, _ in first }
        let asked = all.filter { place[$0.id] != nil }.sorted { place[$0.id, default: 0] < place[$1.id, default: 0] }
        all = asked + all.filter { place[$0.id] == nil }
        for message in news.filter(\.isWaiting).sorted(by: { ($0.at ?? .distantPast) > ($1.at ?? .distantPast) }) { add(Turn(message)) }
        // 거둘 수 있던 몇 초가 지난 것은 이미 한 것이다. 본체의 소식이 닿기 전에 먼저 거둔다
        return all.filter { turn in turn.need.hold.map { $0.ends > now } ?? true }
    }
}
