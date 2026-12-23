import Foundation

/// 컴퓨터까지 줄을 놓는 법: 어디를 어떤 차례로 두드리고, 어떻게 인사하는지.
struct Dialer: Sendable {
    let phone: Phone
    let pace: Pace
    let reaches: @Sendable (Spot) -> Bool

    private enum Got: Sendable {
        case line(Line)
        case missed(Way, Trouble)
        /// 중계를 부를 때가 됐다
        case turn
    }

    /// 같은 Wi-Fi 의 주소를 먼저 모두 두드리고, 조금 뒤에도 답이 없으면 중계도 두드린다. 먼저 열린 줄 하나만 남긴다.
    /// word 는 처음 짝지을 때 한 번 내는 표다. 여러 길에 함께 내도 폰의 열쇠가 같아서 컴퓨터는 한 기기로 안다.
    func race(_ computer: Computer, word: String? = nil, relay: Bool = true) async -> Result<Line, Trouble> {
        let spots = computer.spots.filter(reaches)
        return await withTaskGroup(of: Got.self) { group in
            for spot in spots {
                group.addTask { await knock(spot.url, spot.way, computer, word) }
            }
            var direct = spots.count
            var calls = relay
            func call() {
                guard calls else { return }
                calls = false
                group.addTask { await knock(computer.relay.seat(computer.room), .relay, computer, word) }
            }
            if direct == 0 {
                call()
            } else if relay {
                group.addTask {
                    try? await Task.sleep(for: pace.lead)
                    return .turn
                }
            }
            var won: Line?
            var why = Trouble.computerOff
            for await got in group {
                switch got {
                case .line(let line):
                    if won == nil { won = line } else { await line.close() }
                    group.cancelAll()
                case .turn where won == nil && !why.final: call()
                case .turn: break
                case .missed(let way, let trouble):
                    // 같은 번호를 다른 컴퓨터가 물려받았을 수 있다. 그 말은 믿을 것도 전할 것도 없다
                    if trouble.final || way == .relay, !why.final { why = trouble }
                    if trouble.final { group.cancelAll() }
                    if way.direct { direct -= 1 }
                    if direct == 0, won == nil, !why.final { call() }
                }
            }
            return won.map { .success($0) } ?? .failure(why)
        }
    }

    /// again: 인사하다 줄이 끊기면 한 번 더 건다. 컴퓨터가 표를 벌써 썼더라도 같은 열쇠로 다시 걸면 아는 기기로 받아 준다.
    private func knock(_ url: URL?, _ way: Way, _ computer: Computer, _ word: String?, again: Bool = true) async -> Got {
        guard let url else { return .missed(way, .relayDown) }
        let wire = Wire(url, way)
        let time = way.direct ? pace.direct : pace.relay
        do {
            try await limit(time, or: End.late) { try await wire.open() }
        } catch {
            wire.close()
            return .missed(way, error as? End == .clock ? .clock : .relayDown)
        }
        do {
            return .line(try await limit(time, or: End.late) { try await greet(wire, way, computer, word) })
        } catch {
            wire.close()
            if again, error as? End == .gone || error as? End == .closed(End.macReconnected) {
                return await knock(url, way, computer, word, again: false)
            }
            return .missed(way, Self.trouble(error))
        }
    }

    /// 인사를 나누고 줄을 만든다.
    private func greet(_ wire: Wire, _ way: Way, _ computer: Computer, _ word: String?) async throws -> Line {
        let me = try Noise.Private(rawRepresentation: computer.secret)
        let home = try Noise.Public(rawRepresentation: computer.key)
        var shake = Handshake(me: me, home: home)
        let first = try shake.hello(JSONEncoder().encode(phone.greeting(word)))
        let joined = try shake.join(await wire.trade(first))
        guard let hello = try? JSONDecoder().decode(Hello.self, from: joined.said), hello.v == 1 else {
            throw End.refused(.version)
        }
        guard hello.ok else {
            switch hello.why {
            case "unknown-device": throw End.refused(.forgotten)
            case "pair-expired": throw End.refused(.expired)
            case "too-many-devices": throw End.refused(.full)
            default: throw End.refused(.version)
            }
        }
        let line = Line(wire, way: way, hello: hello, tx: joined.tx, rx: joined.rx, pace: pace)
        await line.begin()
        return line
    }

    /// 문은 열렸는데 인사를 마치지 못한 까닭.
    private static func trouble(_ error: any Error) -> Trouble {
        switch error {
        case End.refused(let why): why
        case End.closed(End.macOffline), End.closed(End.macReconnected), End.gone, End.late: .computerOff
        // 컴퓨터가 첫 말을 풀지 못했거나 답이 풀리지 않는다. 표의 열쇠가 이 컴퓨터의 것이 아니다
        default: .stranger
        }
    }
}
