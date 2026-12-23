import Foundation
import Observation
import PlopData

/// Mac 앱의 새 판: 보고, 받고, 바꾸고, 되돌린다. 윈도우와 달리 본체는 앱 안에 들어 있어 앱이 통째로 바뀐다.
/// 설정의 업데이트 쪽은 이것을 보고 그린다: `@Environment(Updater.self) private var updater: Updater?`
@Observable public final class Updater {
    public enum State: Equatable, Sendable {
        case idle, looking
        /// 받을 수 있는 새 판.
        case found(Release)
        /// 받은 만큼(0~1).
        case taking(Release, Double)
        /// 서명을 살피고 바꾸는 중. 곧 다시 켜진다.
        case swapping(Release)
        case failed(String)
    }

    /// 왜 안 됐는지. 화면에 그대로 보인다.
    public struct Trouble: Error, Equatable {
        public let line: String
        public init(_ line: String) { self.line = line }
    }

    public struct Hands {
        /// 배포한 앱인가. 직접 지은 것은 서명한 이가 달라 바꿀 수 없다.
        public var canSwap: Bool
        /// 올려 둔 판들.
        public var posted: () async throws -> JSON
        /// 받아서 표까지 견준 파일.
        public var fetch: (Release, @escaping @MainActor (Double) -> Void) async throws -> URL
        /// 그 안의 앱을 꺼내 서명을 살핀 것.
        public var unpack: (URL, Version) async throws -> URL
        /// 바꾸기 전에 본체의 자료를 한 벌 남긴다.
        public var backup: () async -> Void
        /// 지금 앱의 자리에 놓는다. 지금 것은 `last` 로 남는다.
        public var swap: (URL) throws -> Void
        /// 남겨 둔 앞 판.
        public var last: () -> (version: Version, app: URL)?
        /// 앱을 끄고 새것을 켠다.
        public var reopen: () -> Void

        public init(
            canSwap: Bool, posted: @escaping () async throws -> JSON, fetch: @escaping (Release, @escaping @MainActor (Double) -> Void) async throws -> URL,
            unpack: @escaping (URL, Version) async throws -> URL, backup: @escaping () async -> Void, swap: @escaping (URL) throws -> Void,
            last: @escaping () -> (version: Version, app: URL)?, reopen: @escaping () -> Void
        ) {
            self.canSwap = canSwap
            self.posted = posted
            self.fetch = fetch
            self.unpack = unpack
            self.backup = backup
            self.swap = swap
            self.last = last
            self.reopen = reopen
        }
    }

    public private(set) var state = State.idle
    public let current: Version
    /// 마지막으로 살펴본 때.
    public private(set) var looked: Date?
    /// 되돌아갈 앞 판.
    public private(set) var last: Version?
    public var canSwap: Bool { hands.canSwap }

    @ObservationIgnored private let hands: Hands
    @ObservationIgnored private let kept: UserDefaults

    private enum Key {
        static let looked = "update.looked", shunned = "update.shunned", trying = "update.trying"
    }

    public init(_ current: Version, _ hands: Hands, kept: UserDefaults) {
        self.current = current
        self.hands = hands
        self.kept = kept
        looked = kept.object(forKey: Key.looked) as? Date
        last = hands.last().map(\.version).flatMap { $0 < current ? $0 : nil }
    }

    public var isBusy: Bool {
        switch state {
        case .looking, .taking, .swapping: true
        default: false
        }
    }

    // MARK: 누르기

    /// 새 판이 있는지 본다.
    @discardableResult public func look(takesPreview: Bool) async -> Release? {
        guard !isBusy else { return nil }
        state = .looking
        do {
            // 미리 보기 판을 쓰는 사람에게는 갈래와 상관없이 다음 미리 보기도 알린다
            let new = Release.newest(in: try await hands.posted(), takesPreview: takesPreview || current.isPreview)
            looked = .now
            kept.set(looked, forKey: Key.looked)
            guard let new, new.version > current else { state = .idle; return nil }
            state = .found(new)
            return new
        } catch {
            state = .failed(Self.line(error, say("새 판이 있는지 보지 못했어요. 인터넷이 이어지면 다시 해 볼게요.")))
            return nil
        }
    }

    /// 받아서 바꾸고 다시 켠다.
    public func take() async {
        guard hands.canSwap, case .found(let new) = state else { return }
        state = .taking(new, 0)
        do {
            let file = try await hands.fetch(new) { [weak self] part in if case .taking = self?.state { self?.state = .taking(new, part) } }
            state = .swapping(new)
            let app = try await hands.unpack(file, new.version)
            await hands.backup()
            try hands.swap(app)
            kept.set(new.version.description, forKey: Key.trying)
            hands.reopen()
        } catch {
            // 받다가 끊긴 것은 다음에 다시 받는다. 바꾸다 안 된 판은 저절로 또 하지 않는다
            if case .swapping = state { shun(new.version) }
            state = .failed(Self.line(error, say("새 판으로 바꾸지 못했어요. 지금 쓰던 것은 그대로예요.")))
        }
    }

    /// 앞 판으로 되돌린다. 이 판은 다시 저절로 올리지 않는다.
    public func undo() {
        guard hands.canSwap, !isBusy, let last = hands.last(), last.version < current else { return }
        shun(current)
        do {
            try hands.swap(last.app)
            kept.removeObject(forKey: Key.trying)
            hands.reopen()
        } catch {
            state = .failed(Self.line(error, say("앞 판으로 되돌리지 못했어요.")))
        }
    }

    // MARK: 저절로

    /// 가끔 불린다. 하루에 한 번 살피고, 밤이고 하는 일이 없으면 바꾼다.
    public func tend(_ plan: UpdatePlan, isBusy: Bool, now: Date = .now) async {
        guard hands.canSwap else { return }
        var new: Release?
        if case .found(let known) = state { new = known }
        if new == nil, looked.map({ now.timeIntervalSince($0) >= 20 * 3600 }) ?? true { new = await look(takesPreview: plan.takesPreview) }
        guard let new, plan.isDue(new, now: now, isBusy: isBusy, shunned: shunned) else { return }
        await take()
    }

    /// 새 판으로 처음 켜졌다. 본체까지 켜졌으면 끝이고, 켜지지 않으면 앞 판으로 돌아간다.
    public func confirm(isUp: Bool) {
        guard let trying = kept.string(forKey: Key.trying), trying == current.description else { return }
        if isUp { kept.removeObject(forKey: Key.trying) } else { undo() }
    }

    private var shunned: Set<String> { Set(kept.stringArray(forKey: Key.shunned) ?? []) }
    private func shun(_ version: Version) { kept.set(Array(shunned.union([version.description]).sorted().suffix(20)), forKey: Key.shunned) }
    private static func line(_ error: any Error, _ usual: String) -> String { (error as? Trouble)?.line ?? usual }
}
