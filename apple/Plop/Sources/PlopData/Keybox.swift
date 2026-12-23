import Foundation

/// 키 보관소. 값은 이 컴퓨터의 열쇠고리에만 있고 여기에는 오지 않는다.
public struct Keybox: Readable {
    /// 일이 이 키를 쓰려 할 때 언제 묻나.
    public enum Ask: String, Sendable, CaseIterable {
        case once, job, always

        public var name: String {
            switch self {
            case .once: say("쓸 때마다")
            case .job: say("일마다 한 번")
            case .always: say("묻지 않기")
            }
        }
    }

    /// 이 키를 빌려 쓴 일 하나.
    public struct Loan: Sendable, Equatable, Identifiable {
        public let id: Int
        public var title: String
        public var last: Date?
        public var count: Int
    }

    public struct Key: Readable, Identifiable {
        public var id: String { name }
        public let name: String
        /// 마지막 네 글자. 어느 키인지 알아볼 만큼만.
        public var tail: String?
        /// 이 키를 붙여 보내도 되는 곳.
        public var hosts: [String]
        public var ask: Ask
        /// 한 달에 쓸 수 있는 횟수. 0 이면 끝이 없다.
        public var limit: Int
        /// 이번 달에 쓴 횟수.
        public var used: Int
        public var tokens: Int
        public var added: Date?
        public var line: String?
        public var loans: [Loan]
        /// 잔액이 떨어져 이때까지 빌려주지 않는다.
        public var restsUntil: Date?
        public var test: String?
        public var isTestGood: Bool?

        public init?(_ json: JSON) {
            guard let name = json["name"].text else { return nil }
            self.name = name
            tail = json["last4"].text
            hosts = json["hosts"].texts
            ask = json["ask"].text.flatMap(Ask.init) ?? .job
            limit = json["limit"].int ?? 0
            used = json["month"]["n"].int ?? 0
            tokens = (json["month"]["tin"].int ?? 0) + (json["month"]["tout"].int ?? 0)
            added = json["added"].date
            line = json["last"]["say"].line
            loans = json["recent"].list.compactMap { r in
                r["job"].int.map { Loan(id: $0, title: r["title"].line ?? say("지난 일"), last: r["at"].date, count: r["n"].int ?? 1) }
            }
            restsUntil = json["paused_until"].date
            test = json["tested"]["say"].line
            isTestGood = json["tested"]["ok"].bool
        }
    }

    public var keys: [Key]
    /// 이 화면에서 더하고 뺄 수 있다. 폰에서는 못 한다.
    public var canWrite: Bool
    /// 열쇠고리가 잠겨 있다.
    public var isLocked: Bool

    public init?(_ json: JSON) {
        guard case .array = json["keys"] else { return nil }
        keys = json["keys"].all()
        canWrite = json["can_write"].on
        isLocked = json["locked"].on
    }
}
