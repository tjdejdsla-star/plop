import CryptoKit
import Foundation
import Synchronization
@testable import PlopLink

/// 시험용 컴퓨터. 약속의 저쪽 절반을 말한다: 악수를 받고, 기기를 기억하고, 요청에 답한다.
final class FakeComputer: Sendable {
    /// 폰이 보낸 요청 하나.
    struct Asked: Sendable {
        let line: Int
        let id: UInt32
        let method: String
        let path: String
        let headers: [String: String]
        let body: Data
    }
    typealias Answer = @Sendable (Asked, Session) async -> Void

    struct Inside {
        var devices: Set<String> = []
        /// 살아 있는 짝 표
        var word: String?
        var pushed: [[String: String]] = []
        /// 알림 자리를 적었다고 답하기까지
        var late = Duration.zero
        var asked: [Asked] = []
        var cancelled: [UInt32] = []
        var greetings: [[String: String]] = []
        var pings = 0
        var lines = 0
        var open: [Session] = []
        /// 인사를 이 까닭으로 물리친다
        var refuse: String?
        /// 인사에 얹을 값
        var extra: [String: any Sendable] = [:]
        var answer: Answer = { asked, session in await session.reply(asked.id, body: Data("\(asked.method) \(asked.path)".utf8)) }
    }

    let me = Noise.Private()
    let room = String((0..<26).map { _ in "abcdefghijklmnopqrstuvwxyz234567".randomElement()! })
    let my = Mutex(Inside())

    func answer(_ how: @escaping Answer) { my.withLock { $0.answer = how } }
    var asked: [Asked] { my.withLock { $0.asked } }
    var sessions: [Session] { my.withLock { $0.open } }

    /// 폰에 보여 줄 QR.
    func qr(relay: UInt16, near: [UInt16] = [], word: String = "AbCdEfGhIjKlMnOpQrStUv") -> String {
        my.withLock { $0.word = word }
        let hints = near.map { "127.0.0.1:\($0)" }.joined(separator: ",")
        return "plop://pair#v=1&k=\(me.publicKey.rawRepresentation.base64URL)&r=\(room)&t=\(word)"
            + "&u=http%3A%2F%2F127.0.0.1%3A\(relay)&n=%EC%8B%9C%ED%97%98%20%EC%BB%B4%ED%93%A8%ED%84%B0&m=mini&l=\(hints)"
    }

    /// 폰을 지운다. 이어져 있던 줄에는 까닭을 말하고 끊는다.
    func forget() async {
        my.withLock { $0.devices = [] }
        for session in sessions { await session.say(["t": "bye", "why": "forgotten"]) }
    }

    /// 줄 하나를 끝까지 맡는다. read 가 던지면 끝이다.
    func serve(via: String, read: @escaping @Sendable () async throws -> Data, session: Session) async throws {
        var mix = Mix(home: me.publicKey)
        let first = try await read()
        let theirs = Data(first.prefix(32))
        mix.stir(theirs)
        let once = try Noise.Public(rawRepresentation: theirs)
        try mix.meet(me, once)
        let phone = try Noise.Public(rawRepresentation: mix.open(Data(first.dropFirst(32).prefix(48))))
        try mix.meet(me, phone)
        let hello = try JSONSerialization.jsonObject(with: mix.open(Data(first.dropFirst(80)))) as? [String: Any] ?? [:]
        let words = hello.compactMapValues { $0 as? String }

        let mine = Noise.Private()
        var out = mine.publicKey.rawRepresentation
        mix.stir(out)
        try mix.meet(mine, once)
        try mix.meet(mine, phone)
        let device = Noise.device(phone)
        let answer = greet(device, words, via)
        out += try mix.seal(JSONSerialization.data(withJSONObject: answer))
        let (rx, tx) = mix.split()
        await session.begin(tx)
        await session.send(out)
        guard answer["ok"] as? Bool == true else { return await session.flush() }

        my.withLock { $0.open.append(session) }
        defer { my.withLock { $0.open.removeAll { $0 === session } } }
        var lock = Lock(rx)
        let line = my.withLock { my in
            my.lines += 1
            return my.lines
        }
        try await listen(line, session) { try lock.open(await read()) }
    }

    private func greet(_ device: String, _ hello: [String: String], _ via: String) -> [String: any Sendable] {
        my.withLock { my in
            my.greetings.append(hello)
            if let why = my.refuse { return ["v": 1, "ok": false, "why": why] }
            var answer: [String: any Sendable] = ["v": 1, "ok": true, "device": device, "mac": "시험 컴퓨터", "ver": "1", "via": via, "lan": [String](), "push": false]
            answer.merge(my.extra) { $1 }
            if my.devices.contains(device) { return answer }
            guard let word = hello["pair"] else { return ["v": 1, "ok": false, "why": "unknown-device"] }
            guard word == my.word else { return ["v": 1, "ok": false, "why": "pair-expired"] }
            my.word = nil
            my.devices.insert(device)
            return answer
        }
    }

    private func listen(_ line: Int, _ session: Session, _ next: () async throws -> Data) async throws {
        var pending: [UInt32: (say: [String: Any], body: Data)] = [:]
        var running: [UInt32: Task<Void, Never>] = [:]
        defer { running.values.forEach { $0.cancel() } }
        func start(_ id: UInt32) {
            guard let (say, body) = pending.removeValue(forKey: id) else { return }
            let asked = Asked(
                line: line, id: id, method: say["m"] as? String ?? "", path: say["p"] as? String ?? "",
                headers: say["h"] as? [String: String] ?? [:], body: body)
            let answer = my.withLock { my in
                my.asked.append(asked)
                return my.answer
            }
            running[id] = Task { await answer(asked, session) }
        }
        while true {
            let plain = try await next()
            if plain.first == 2 {
                let id = plain.dropFirst().prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
                pending[id]?.body.append(plain.dropFirst(5))
                if let (say, body) = pending[id], body.count >= say["len"] as? Int ?? 0 { start(id) }
                continue
            }
            guard let say = try JSONSerialization.jsonObject(with: plain.dropFirst()) as? [String: Any] else { continue }
            let id = (say["id"] as? NSNumber)?.uint32Value ?? 0
            switch say["t"] as? String {
            case "req":
                pending[id] = (say, Data())
                if say["len"] as? Int ?? 0 == 0 { start(id) }
            case "cancel":
                my.withLock { $0.cancelled.append(id) }
                running[id]?.cancel()
            case "ping":
                my.withLock { $0.pings += 1 }
                await session.say(["t": "pong", "at": 0])
            case "push", "push_off":
                my.withLock { $0.pushed.append(say.compactMapValues { $0 as? String }) }
                try await Task.sleep(for: my.withLock { $0.late })
                await session.say(["t": "push_ok"])
            case "bye": return
            default: break
            }
        }
    }
}

/// 폰과 이어진 줄 하나의 보내는 쪽. 잠근 차례대로 나간다.
actor Session {
    private var lock: Lock?
    private let out: AsyncStream<Data>.Continuation
    private let pump: Task<Void, Never>
    /// 줄을 말없이 끊는다
    nonisolated let cut: @Sendable () -> Void

    init(write: @escaping @Sendable (Data) async -> Void, cut: @escaping @Sendable () -> Void) {
        let (boxes, out) = AsyncStream<Data>.makeStream()
        (self.out, self.cut) = (out, cut)
        pump = Task { for await box in boxes { await write(box) } }
    }

    func begin(_ key: SymmetricKey) { lock = Lock(key) }

    /// 넘긴 것이 다 나갈 때까지 기다리고 더 보내지 않는다.
    func flush() async {
        out.finish()
        await pump.value
    }
    func send(_ box: Data) { out.yield(box) }

    func say(_ json: [String: Any]) {
        guard let plain = try? JSONSerialization.data(withJSONObject: json) else { return }
        seal(Data([1]) + plain)
    }

    private func seal(_ plain: Data) {
        if let box = try? lock?.seal(plain) { out.yield(box) }
    }

    func head(_ id: UInt32, _ status: Int = 200, _ headers: [String: String] = [:]) {
        say(["t": "head", "id": Int(id), "s": status, "h": headers])
    }
    func piece(_ id: UInt32, _ body: Data) { seal(Frame.piece(id, body)) }
    func end(_ id: UInt32) { say(["t": "end", "id": Int(id)]) }
    func err(_ id: UInt32, _ why: String) { say(["t": "err", "id": Int(id), "msg": why]) }

    func reply(_ id: UInt32, _ status: Int = 200, _ headers: [String: String] = [:], body: Data) {
        head(id, status, headers)
        for at in stride(from: 0, to: body.count, by: Frame.most) { piece(id, body[at..<min(at + Frame.most, body.count)]) }
        end(id)
    }
}
