import Foundation
import PlopData
import PlopStore

/// 앱과 위젯이 나눠 보는 작은 쪽지. 앱 그룹의 `glance` 폴더에 산다.
public nonisolated struct Kept: Codable, Sendable, Equatable {
    /// 위젯이 말해야 할 특별한 사정.
    public enum Trouble: String, Codable, Sendable {
        /// 이어 둔 컴퓨터가 없다.
        case alone
        /// 닿지 않아 조금 전 것을 보인다.
        case away
    }

    public var glance = Glance()
    public var trouble: Trouble?
    /// 위젯에서 누른 답이 가지 못한 까닭과 그때.
    public var slip: Slip?

    public struct Slip: Codable, Sendable, Equatable {
        public var ask: String
        public var line: String
        public var at: Date
    }

    public init(_ glance: Glance = Glance(), trouble: Trouble? = nil) { (self.glance, self.trouble) = (glance, trouble) }

    // MARK: 디스크

    public static func folder(in root: URL = .plop) -> URL { root.appending(path: "glance") }

    public static func read(in root: URL = .plop) -> Kept? {
        (try? Data(contentsOf: folder(in: root).appending(path: file))).flatMap { try? JSONDecoder().decode(Kept.self, from: $0) }
    }

    public func write(in root: URL = .plop) {
        let folder = Self.folder(in: root)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try? JSONEncoder().encode(self).write(to: folder.appending(path: Self.file), options: Self.options)
    }

    /// 다른 데서 답한 물음을 뺀다.
    static func settle(_ ask: String, in root: URL) {
        guard var kept = read(in: root), kept.glance.asks.contains(where: { $0.id == ask }) else { return }
        kept.glance.asks.removeAll { $0.id == ask }
        kept.write(in: root)
    }

    public static func erase(in root: URL = .plop) { try? FileManager.default.removeItem(at: folder(in: root)) }

    private static let file = "now.json"

    /// 잠금 화면의 위젯도 읽는다. 켜고 한 번이라도 잠금을 푼 뒤면 된다.
    static var options: Data.WritingOptions {
        #if os(iOS)
        [.atomic, .completeFileProtectionUntilFirstUserAuthentication]
        #else
        .atomic
        #endif
    }

    // MARK: 새로 보기

    /// 이만큼 새것이면 다시 묻지 않는다. 앱이 막 적어 두고 위젯을 깨운 것이다.
    private static let young: TimeInterval = 60

    /// 지금 보일 것. 묵었으면 컴퓨터에 잠깐 물어보고, 닿지 않으면 조금 전 것을 준다.
    public static func fresh(in root: URL = .plop, by errand: () throws(Errand.Trouble) -> Errand = { () throws(Errand.Trouble) in try Errand() }) async -> Kept {
        let old = read(in: root)
        if let old, old.trouble == nil, Date.now.timeIntervalSince(old.glance.at) < young { return old }
        let hand: Errand
        do throws(Errand.Trouble) { hand = try errand() } catch {
            // 켜고 잠금을 안 푼 때는 짝이 없는 것이 아니다
            return error == .alone ? Kept(trouble: .alone) : old ?? Kept(trouble: .away)
        }
        do {
            let world = try await within(.seconds(9)) { try await hand.world() }
            var new = Kept(Glance(world))
            new.slip = old?.slip
            new.write(in: root)
            return new
        } catch {
            var last = old ?? Kept(Glance(hand.seen, at: .distantPast))
            last.trouble = .away
            return last
        }
    }
}

/// 정한 시간 안에 못 하면 그만둔다. 위젯은 기다려 주지 않는다.
nonisolated func within<Value: Sendable>(_ time: Duration, _ work: @escaping @Sendable () async throws -> Value) async throws -> Value {
    try await withThrowingTaskGroup(of: Value.self) { group in
        group.addTask { try await work() }
        group.addTask {
            try await Task.sleep(for: time)
            throw Fault.slow
        }
        defer { group.cancelAll() }
        guard let first = try await group.next() else { throw Fault.slow }
        return first
    }
}
