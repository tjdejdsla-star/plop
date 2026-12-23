import Foundation
import PlopData
import Synchronization
import Testing
@testable import PlopLink

/// 시험용 보관함. 열쇠고리를 건드리지 않는다.
final class Pocket: Vault {
    private let kept: Mutex<[Computer]>
    init(_ computers: [Computer] = []) { kept = Mutex(computers) }

    func all() -> [Computer] { kept.withLock { $0 } }
    func save(_ computer: Computer) {
        kept.withLock { all in
            if let i = all.firstIndex(where: { $0.id == computer.id }) { all[i] = computer } else { all.append(computer) }
        }
    }
    func remove(_ id: Computer.ID) { kept.withLock { $0.removeAll { $0.id == id } } }
}

/// 흉내 낸 망. 시험이 바꾸는 대로 폰이 느낀다.
final class Weather: Sendable {
    private let outs = Mutex<(ground: AsyncStream<Ground>.Continuation?, spots: AsyncStream<Spot>.Continuation?)>((nil, nil))
    private let now: Mutex<Ground>

    init(_ ground: Ground = Ground()) { now = Mutex(ground) }

    var senses: Senses {
        Senses { [self] in
            let (stream, out) = AsyncStream<Ground>.makeStream()
            outs.withLock { $0.ground = out }
            out.yield(now.withLock { $0 })
            return stream
        } spots: { [self] _ in
            let (stream, out) = AsyncStream<Spot>.makeStream()
            outs.withLock { $0.spots = out }
            return stream
        }
    }

    func change(_ edit: (inout Ground) -> Void) {
        let new = now.withLock { ground in
            edit(&ground)
            return ground
        }
        outs.withLock { _ = $0.ground?.yield(new) }
    }

    /// 같은 Wi-Fi 에서 컴퓨터를 찾았다.
    func find(_ port: UInt16) { outs.withLock { _ = $0.spots?.yield(Spot("127.0.0.1:\(port)")!) } }
}

extension Pace {
    /// 시험용. 기다리는 것만 짧게 한다.
    static let quick = Pace(
        lead: .milliseconds(60), direct: .seconds(2), relay: .seconds(3), quiet: .milliseconds(600), anxious: .milliseconds(500),
        deaf: .milliseconds(700), stale: .milliseconds(300), shaky: .milliseconds(500), stuck: .milliseconds(300),
        rests: [.zero, .milliseconds(100), .milliseconds(200), .milliseconds(400)], breath: .milliseconds(80), hope: .milliseconds(500),
        steady: .milliseconds(500), climbs: [.zero, .milliseconds(200), .milliseconds(400)], linger: .milliseconds(200), grace: .seconds(1))
}

let phone = Phone(name: "시험 폰", app: "1.0", language: "ko")

/// 컴퓨터 하나와 중계 하나, 그리고 짝지은 폰.
struct World {
    let computer = FakeComputer()
    let relay: FakeRelay
    let vault = Pocket()
    let weather: Weather
    var pace = Pace.quick

    init(_ ground: Ground = Ground()) async throws {
        relay = try await FakeRelay(computer)
        weather = Weather(ground)
    }

    /// 같은 Wi-Fi 에서 여는 문.
    func door(port: UInt16 = 0) async throws -> FakeRelay { try await FakeRelay(port: port, computer) }

    func pair(near: [UInt16] = []) async throws -> LinkTransport {
        try await LinkTransport.pair(Ticket(computer.qr(relay: relay.port, near: near)), as: phone, vault: vault, pace: pace, senses: weather.senses)
    }

    /// 보관함에 있던 컴퓨터로 새로 켠 앱.
    func reopen() throws -> LinkTransport {
        try LinkTransport(#require(vault.all().first), as: phone, vault: vault, pace: pace, senses: weather.senses)
    }
}

/// 바라는 모습이 될 때까지 기다린다.
func wait(_ time: Duration = .seconds(5), _ what: String = "", where line: SourceLocation = #_sourceLocation, until ready: () async throws -> Bool) async throws {
    let late = ContinuousClock.now + time
    while try await !ready() {
        guard .now < late else {
            Issue.record("기다려도 오지 않는다 \(what)", sourceLocation: line)
            return
        }
        try await Task.sleep(for: .milliseconds(5))
    }
}

extension LinkTransport {
    var state: LinkState { get async { await keeper.state } }

    func becomes(_ state: LinkState, within time: Duration = .seconds(5), where line: SourceLocation = #_sourceLocation) async throws {
        try await wait(time, "\(state), 지금은 \(await self.state)", where: line) { await self.state == state }
    }
}

extension Flow {
    var text: String {
        get async throws {
            var all = Data()
            for try await chunk in chunks { all += chunk }
            return String(decoding: all, as: UTF8.self)
        }
    }
}

extension Reply {
    var text: String { String(decoding: body, as: UTF8.self) }
}

/// 되는대로 채운 큰 몸.
func noise(_ size: Int) -> Data {
    var all = Data(capacity: size + 8)
    var x: UInt64 = 88_172_645_463_325_252
    while all.count < size {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17
        withUnsafeBytes(of: x) { all.append(contentsOf: $0) }
    }
    return all.prefix(size)
}
