import Foundation
import PlopData

/// 폰에서 컴퓨터까지 잠긴 길. 모든 요청이 줄 하나를 함께 쓰고, 줄이 바뀌거나 끊겨도 화면은 몰라도 된다.
///
///     let link = try await LinkTransport.pair(Ticket(scanned), as: phone, vault: Keychain())
///     await link.wake()                                    // 앱이 앞에 올 때. 뒤로 가면 sleep()
///     for await state in link.states() { … }
///     let reply = try await link.send(Call(.get, "/state"))
///
/// 컴퓨터 하나에 하나만 둔다. wake() 하지 않으면 요청이 있을 때만 잠깐 잇는다(공유·알림 확장은 이렇게 쓴다).
///
/// 던지는 것은 `Fault` 다. `.away` 는 요청이 컴퓨터에 닿지 않은 것이 확실하고, `.slow` 는 보냈지만 어떻게 됐는지 모른다.
public final class LinkTransport: Transport {
    let keeper: Keeper

    /// 열쇠고리에 있던 컴퓨터.
    public convenience init(_ computer: Computer, as phone: Phone, vault: any Vault) {
        self.init(computer, as: phone, vault: vault, pace: Pace(), senses: Senses())
    }

    init(_ computer: Computer, as phone: Phone, vault: any Vault, pace: Pace, senses: Senses) {
        let dialer = Dialer(phone: phone, pace: pace, reaches: senses.reaches)
        keeper = Keeper(computer, dialer: dialer, vault: vault, senses: senses)
    }

    /// 표로 짝짓고 열쇠고리에 적는다. 이미 짝지은 컴퓨터면 새로 고친다. `Trouble` 이나 `VaultTrouble` 을 던진다.
    @concurrent
    public static func pair(_ ticket: Ticket, as phone: Phone, vault: any Vault) async throws -> LinkTransport {
        try await pair(ticket, as: phone, vault: vault, pace: Pace(), senses: Senses())
    }

    static func pair(
        _ ticket: Ticket, as phone: Phone, vault: any Vault, pace: Pace, senses: Senses
    ) async throws -> LinkTransport {
        let known = try vault.computer(Computer.id(of: ticket.key))
        var computer = Computer(ticket, known: known)
        let got = await Dialer(phone: phone, pace: pace, reaches: senses.reaches).race(computer, word: ticket.word)
        if case .failure = got { try Task.checkCancellation() }
        let line = try got.get()
        _ = computer.learn(line.hello)
        do {
            try Task.checkCancellation()
            try vault.save(computer)
        } catch {
            await line.close()
            throw error
        }
        let link = LinkTransport(computer, as: phone, vault: vault, pace: pace, senses: senses)
        await link.keeper.arrive(line)
        return link
    }

    // MARK: 상태

    public var computer: Computer { get async { await keeper.computer } }

    /// 지금 모습을 먼저 주고, 바뀔 때마다 마지막 것을 준다.
    public func states() -> AsyncStream<LinkState> { keeper.states() }

    /// 앱이 앞으로 왔다. 곧바로 잇고, 쉴 때까지 이어 둔다.
    public func wake() async { await keeper.wake() }

    /// 앱이 뒤로 갔다. 하던 요청을 마저 끝내고(길어야 5초) 닫는다. 뒤에서 도는 시간을 얻어 두고 기다린다.
    public func sleep() async { await keeper.sleep() }

    /// 사람이 다시 해 보라고 했다. 쉬는 때를 기다리지 않고 바로 잇는다.
    public func retry() async { await keeper.retry() }

    // MARK: 요청

    @concurrent
    public func send(_ call: Call) async throws -> Reply {
        try await carry(call, whole: true) { answer in
            var body = Data()
            while let piece = try await answer.body.next() {
                body += piece
                if body.count > Self.biggest { throw Fault.garbled }
            }
            return Reply(status: answer.status, headers: answer.headers, body: body)
        }
    }

    /// 한 번에 다 받는 답의 가장 큰 크기. 더 큰 것은 open 으로 흘려 받는다.
    private static let biggest = 64 << 20

    /// 소식(text/event-stream)은 줄이 바뀌거나 잠깐 끊겨도 이어진다. 새 줄에서는 처음부터 다시 오므로 첫 소식이 전체 모습이어야 한다.
    /// 다시 잇지 못하면 던진다. 그때는 `states()` 가 connected 가 된 뒤 새로 연다.
    @concurrent
    public func open(_ call: Call) async throws -> Flow {
        let answer = try await carry(call, whole: false) { $0 }
        guard call.method == .get, answer.headers["content-type"]?.hasPrefix("text/event-stream") == true else {
            return Flow(status: answer.status, headers: answer.headers, chunks: Self.stream(answer.body.next))
        }
        // 줄을 갈아타도 소식이 끊기지 않게 새 줄에서 다시 청한다
        let ride = Ride(answer.body) { [self] in
            let next = try await carry(call, whole: false) { $0 }
            guard next.status == answer.status else { throw Fault.away }
            return next.body
        }
        return Flow(status: answer.status, headers: answer.headers, chunks: Self.stream(ride.next))
    }

    private static func stream(_ next: @escaping @Sendable () async throws -> Data?) -> AsyncThrowingStream<Data, any Error> {
        AsyncThrowingStream {
            do { return try await next() } catch { throw fault(error) }
        }
    }

    private static func fault(_ error: any Error) -> any Error {
        switch error {
        case let cut as Cut: cut.reached ? Fault.slow : Fault.away
        case is Moved: Fault.away
        case is Fault, is CancellationError: error
        default: Fault.garbled
        }
    }

    /// 요청을 줄에 싣는다. 닿지 않은 것이 확실하면 새 줄로 다시 보내고, 닿았는지 모르면 보기만 하는 요청(GET)만 한 번 더 보낸다.
    private func carry<T: Sendable>(_ call: Call, whole: Bool, _ read: (Answer) async throws -> T) async throws -> T {
        try Gate.check(call)
        let patience = Duration.seconds(call.patience)
        let late = ContinuousClock.now + patience
        var dead: Line?
        var again = call.method == .get
        for _ in 0..<4 {
            let line = try await limit(patience, or: Fault.away) { [keeper, dead] in try await keeper.line(after: dead) }
            if call.method != .get { await line.confirm() }
            do {
                return try await read(await line.ask(call, whole: whole))
            } catch let cut as Cut {
                if cut.reached {
                    guard again else { throw Fault.slow }
                    again = false
                }
                dead = line
            } catch let no as Refusal {
                guard no.why == "busy", .now < late else { throw Self.fault(no, call) }
                try await Task.sleep(for: .milliseconds(300))
            } catch {
                throw Self.fault(error)
            }
        }
        throw Fault.away
    }

    private static func fault(_ no: Refusal, _ call: Call) -> Fault {
        switch no.why {
        case "busy": .away
        case "too big", "too-big": .refused(status: 413, say: String(localized: "너무 커서 보낼 수 없어요."))
        // 컴퓨터에는 닿았는데 plop 본체가 답하지 않았다. 바꾸는 요청이라면 했는지 알 수 없다
        case "plop-unreachable": call.method == .get ? .away : .slow
        default: .garbled
        }
    }
}

/// 끝없이 흐르는 소식(text/event-stream)을 줄이 바뀌어도 이어 준다.
///
/// 소식은 빈 줄로 끝난다. 다 온 소식만 넘기고, 반쯤 온 것은 버린 뒤 새 줄에서 같은 주소를 다시 청한다.
actor Ride {
    private var pipe: Pipe
    private var rest = Data()
    private let again: @Sendable () async throws -> Pipe

    init(_ pipe: Pipe, again: @escaping @Sendable () async throws -> Pipe) {
        (self.pipe, self.again) = (pipe, again)
    }

    func next() async throws -> Data? {
        while true {
            do {
                guard let piece = try await pipe.next() else { return nil }
                rest += piece
                guard let knot = rest.range(of: Data([10, 10]), options: .backwards) else { continue }
                defer { rest = Data(rest[knot.upperBound...]) }
                return Data(rest[..<knot.upperBound])
            } catch where error is Moved || error is Cut {
                rest = Data()
                pipe = try await again()
            }
        }
    }
}
