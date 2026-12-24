import Foundation
import Observation
import PlopData

/// 이 컴퓨터의 본체를 켜 두는 일. 무엇을 할지는 여기서 정하고, macOS 를 만지는 손은 앱이 준다(`Mac/Core/CoreHands.swift`).
///
///     let keeper = Keeper(.mac(app: .main, folder: core))
///     await keeper.start()          // 올리고, 문이 열릴 때까지 기다린다
///     await keeper.restart()        // 껐다 켠다. 다시 답하면 참
@Observable public final class Keeper {
    public enum State: Equatable, Sendable {
        case starting, on
        /// 시스템 설정의 로그인 항목에서 켜 주어야 한다.
        case needsConsent
        /// 디스크 이미지처럼 곧 사라질 자리에서 열었다. 여기 것을 올리면 다음에 켜지지 않는다.
        case misplaced
        /// 켜지 못했다. 까닭.
        case stuck(String)
    }

    /// 로그인 항목에 적힌 모습.
    public enum Listing: Sendable { case off, needsConsent, on }

    public struct Hands {
        /// 응용 프로그램 폴더처럼 오래 있을 자리에 있나.
        public var isSettled: Bool
        /// 앱에 든 본체의 표. 앱이 새 판이 되면 달라진다.
        public var mark: () -> String?
        /// 지금 답하는 본체의 표. 답이 없으면 nil, 표를 모르는 앞 판이면 빈 글.
        public var running: () async -> String?
        public var listing: () -> Listing
        public var list: () throws -> Void
        /// 도는 것을 끄고 앱에 든 것으로 다시 켠다.
        public var kick: () async -> Void
        /// 로그인 항목을 고치는 자리를 연다.
        public var openSettings: () -> Void

        public init(
            isSettled: Bool, mark: @escaping () -> String?, running: @escaping () async -> String?, listing: @escaping () -> Listing,
            list: @escaping () throws -> Void, kick: @escaping () async -> Void, openSettings: @escaping () -> Void
        ) {
            self.isSettled = isSettled
            self.mark = mark
            self.running = running
            self.listing = listing
            self.list = list
            self.kick = kick
            self.openSettings = openSettings
        }
    }

    public private(set) var state = State.starting
    /// 앱은 새 판인데 앞 판의 본체가 돌고 있다. 하던 일이 끝나면 `renew` 로 바꾼다.
    public private(set) var isOld = false

    @ObservationIgnored private let hands: Hands
    @ObservationIgnored private let patience: Duration
    @ObservationIgnored private let beat: Duration
    @ObservationIgnored private var run: Task<Void, Never>?
    /// 멎은 것을 다시 켠 때들.
    @ObservationIgnored private var kicks: [ContinuousClock.Instant] = []
    /// 이만큼 다시 켜도 멎으면 그만둔다.
    private static let most = 3
    /// 새것으로 바꾸려 한 횟수. 바뀌지 않는 것을 켤 때마다 껐다 켜지 않는다.
    @ObservationIgnored private var renewals = 0

    /// `patience` 는 켠 뒤 문이 열리기를 기다리는 시간. 처음 켤 때는 옛 기록을 읽느라 몇 초 걸린다.
    public init(_ hands: Hands, patience: Duration = .seconds(20), beat: Duration = .milliseconds(250)) {
        self.hands = hands
        self.patience = patience
        self.beat = beat
    }

    // MARK: 밖에서 부르는 것

    public func start() async { await alone { await self.open() } }

    /// 껐다 켠다. 가져온 자료를 읽게 하거나 멎은 것을 살릴 때.
    @discardableResult public func restart() async -> Bool {
        await alone {
            self.state = .starting
            guard self.hands.listing() == .on else { return await self.open() }
            await self.push()
        }
        return state == .on
    }

    /// 사람이 시스템 설정에서 켜고 돌아왔을 수 있다.
    public func look() async {
        switch state {
        case .needsConsent, .stuck: await start()
        default: break
        }
    }

    /// 이어져 있던 본체가 답하지 않는다. 죽은 것은 launchd 가 먼저 살리므로 잠깐 두고 보고, 그래도 없으면 다시 켠다.
    public func lost() async {
        guard state == .on else { return }
        await alone {
            if await self.waits(self.patience / 2) != nil { return }
            self.kicks = self.kicks.filter { ContinuousClock.now - $0 < .seconds(600) }
            guard self.kicks.count < Self.most else { return self.state = .stuck(say("plop 이 켜지자마자 멈춰요. 문제 알리기로 알려 주세요.")) }
            self.kicks.append(.now)
            self.state = .starting
            await self.push()
        }
    }

    /// 앞 판의 본체를 새것으로 바꾼다. 하는 일이 없을 때 부른다.
    public func renew() async {
        guard isOld, state == .on, renewals < Self.most else { return }
        renewals += 1
        await alone { await self.push() }
    }

    public func openSettings() { hands.openSettings() }

    // MARK: 안쪽

    private func open() async {
        guard hands.isSettled else { return state = .misplaced }
        if let now = await hands.running() {
            // 손으로 켠 것일 수도 있다. 다음 로그인에도 켜지게 적어 둔다
            if hands.listing() == .off { try? hands.list() }
            return settle(now)
        }
        if state != .starting { state = .starting }
        if hands.listing() == .off {
            // 허용이 필요하면 적고도 던진다. 어떻게 됐는지는 다시 물어 안다
            do { try hands.list() } catch {
                if hands.listing() == .off { return state = .stuck(say("plop 을 켜지 못했어요. 앱을 응용 프로그램 폴더에 두었는지 봐 주세요.")) }
            }
        }
        if hands.listing() == .needsConsent { return state = .needsConsent }
        if let now = await waits(patience) { return settle(now) }
        await push()
    }

    private func push() async {
        await hands.kick()
        // 막 끈 것이 아직 답할 수 있다. 앱에 든 것이 답할 때까지 기다린다
        try? await Task.sleep(for: beat)
        if let now = await waits(patience, for: hands.mark()) { settle(now) } else { state = .stuck(say("plop 이 켜지지 않아요. 다시 켜 보고, 그래도 안 되면 컴퓨터를 다시 켜 주세요.")) }
    }

    private func settle(_ now: String) {
        let ours = hands.mark()
        isOld = ours != nil && ours != now
        state = .on
    }

    /// 답하는 본체의 표. `mark` 를 주면 그것이 답할 때까지 기다리고, 끝내 다른 것이 답하면 그 표를 준다.
    private func waits(_ time: Duration, for mark: String? = nil) async -> String? {
        let end = ContinuousClock.now + time
        var now: String?
        repeat {
            now = await hands.running()
            if let now, mark == nil || now == mark { return now }
            try? await Task.sleep(for: beat)
        } while ContinuousClock.now < end
        return now
    }

    /// 한 번에 하나만. 켜는 중에 또 부르면 앞의 것이 끝나기를 기다렸다 한다.
    private func alone(_ act: @escaping () async -> Void) async {
        let before = run
        let mine = Task {
            await before?.value
            await act()
        }
        run = mine
        await mine.value
    }
}
