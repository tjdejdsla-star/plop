import CryptoKit
import Foundation
import Synchronization
@testable import PlopLink

/// 시험용 중계(link/relay 와 같은 약속). 지나는 상자를 고치거나 줄을 끊을 수 있다. 같은 Wi-Fi 에서 여는 문(/v1/direct)과 알림 창구도 함께 본다.
final class FakeRelay: Sendable {
    enum Side: Sendable { case up, down }
    /// 지나는 상자 하나를 무엇으로 바꿔 보낼지. count 는 그 방향의 몇 번째인지(0부터, 악수도 센다)
    typealias Tap = @Sendable (_ side: Side, _ count: Int, _ box: Data) -> [Data]

    struct Inside {
        var computers: [String: FakeComputer] = [:]
        /// 진짜 본체가 붙은 자리
        var hosts: [String: Socket] = [:]
        var seats: [UInt32: Socket] = [:]
        var next: UInt32 = 1
        var phones: [Socket] = []
        /// 폰이 건 수
        var calls = 0
        /// 폰 쪽으로 나간 크기
        var sent = 0
        var tap: Tap?
        /// 열자마자 이 번호로 닫는다
        var refuse: UInt16?
        /// 받기만 하고 아무 말도 하지 않는다
        var mute = false
        /// 알림을 다루지 않는 중계
        var noPush = false
        /// 알림 창구가 답하기까지
        var late = Duration.zero
        var boxes: [String: [String: String]] = [:]
        var notes: [[String: String]] = []
    }
    let my = Mutex(Inside())
    private let server: Server
    var port: UInt16 { server.port }

    init(port: UInt16 = 0, _ computers: FakeComputer...) async throws {
        server = try await Server(port: port)
        my.withLock { my in for one in computers { my.computers[one.room] = one } }
        server.serve { [weak self] in try await self?.serve($0, $1) }
    }

    deinit { server.stop() }

    var calls: Int { my.withLock { $0.calls } }
    func tap(_ how: Tap?) { my.withLock { $0.tap = how } }

    /// 문을 닫고 이어진 폰도 모두 떨군다.
    func stop() {
        server.stop()
        cut()
    }

    /// 이어진 폰의 줄을 말없이 모두 끊는다.
    func cut() {
        for phone in my.withLock({ $0.phones }) { phone.smash() }
    }

    // MARK: 받기

    private func serve(_ socket: Socket, _ head: Socket.Head) async throws {
        let parts = head.path.split(separator: "/").map(String.init)
        if head.method == "POST", parts.count == 3, parts[1] == "push" {
            let body = try await socket.take(Int(head.headers["content-length"] ?? "") ?? 0)
            let asked = (try JSONSerialization.jsonObject(with: body) as? [String: Any] ?? [:]).compactMapValues { $0 as? String }
            try await Task.sleep(for: my.withLock { $0.late })
            let (status, answer) = push(parts[2], asked)
            return await socket.reply(status, answer)
        }
        await socket.accept(head)
        if parts == ["v1", "direct"] { return try await phone(socket, via: "lan", my.withLock { $0.computers.values.first }) }
        guard parts.count == 3 else { return socket.cut() }
        if parts[1] == "host" { return try await host(socket, head, parts[2]) }
        if my.withLock({ $0.hosts[parts[2]] != nil }) { return try await through(socket, parts[2]) }
        try await phone(socket, via: "relay", my.withLock { $0.computers[parts[2]] })
    }

    private func phone(_ socket: Socket, via: String, _ computer: FakeComputer?) async throws {
        let (refuse, mute) = my.withLock { my in
            my.calls += 1
            my.phones.append(socket)
            return (my.refuse, my.mute)
        }
        defer {
            my.withLock { $0.phones.removeAll { $0 === socket } }
            socket.cut()
        }
        if mute { while true { _ = try await socket.read() } }
        guard refuse == nil, let computer else { return await socket.close(refuse ?? 4004) }
        let session = Session { [self] box in
            for one in passing(.down, box, down) {
                my.withLock { $0.sent += one.count }
                await socket.write(one)
            }
        } cut: {
            socket.smash()
        }
        let queue = Queue()
        do {
            try await computer.serve(via: via, read: { [self] in
                while true {
                    if let ready = queue.pop() { return ready }
                    let box = try await socket.read()
                    queue.push(passing(.up, box, up))
                }
            }, session: session)
        } catch is Noise.Broken {
            await socket.close(4000)
        }
    }

    private let up = Atomic(0), down = Atomic(0)

    private func passing(_ side: Side, _ box: Data, _ count: borrowing Atomic<Int>) -> [Data] {
        let n = count.add(1, ordering: .relaxed).oldValue
        return my.withLock { $0.tap }.map { $0(side, n, box) } ?? [box]
    }

    private final class Queue: Sendable {
        private let boxes = Mutex<[Data]>([])
        func push(_ new: [Data]) { boxes.withLock { $0 += new } }
        func pop() -> Data? { boxes.withLock { $0.isEmpty ? nil : $0.removeFirst() } }
    }

    // MARK: 진짜 본체

    static func room(_ token: Data) -> String {
        let letters = Array("abcdefghijklmnopqrstuvwxyz234567")
        let bits = Noise.digest("plop-room/1", token).flatMap { b in (0..<8).map { Int(b >> (7 - $0)) & 1 } }
        return String((0..<26).map { i in letters[bits[(i * 5)..<(i * 5 + 5)].reduce(0) { $0 << 1 | $1 }] })
    }

    private func host(_ socket: Socket, _ head: Socket.Head, _ room: String) async throws {
        let word = (head.headers["authorization"] ?? "").dropFirst(7)
        guard let token = Data(base64URL: String(word)), Self.room(token) == room else { return await socket.close(4003) }
        my.withLock { $0.hosts[room] = socket }
        defer { my.withLock { my in if my.hosts[room] === socket { my.hosts[room] = nil } } }
        while true {
            let box = try await socket.read()
            guard box.count >= 5 else {
                await socket.write(Data("pong".utf8), kind: 1)
                continue
            }
            let cid = box.dropFirst().prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
            guard let seat = my.withLock({ $0.seats[cid] }) else { continue }
            if box.first == 3 { await seat.close(4000) } else { await seat.write(Data(box.dropFirst(5))) }
        }
    }

    private func through(_ socket: Socket, _ room: String) async throws {
        let (cid, host) = my.withLock { my in
            my.calls += 1
            my.next += 1
            my.seats[my.next] = socket
            my.phones.append(socket)
            return (my.next, my.hosts[room])
        }
        func tell(_ kind: UInt8, _ body: Data = Data()) async {
            await host?.write(Data([kind]) + withUnsafeBytes(of: cid.bigEndian) { Data($0) } + body)
        }
        await tell(1)
        do { while true { await tell(2, try await socket.read()) } } catch {}
        my.withLock { my in
            my.seats[cid] = nil
            my.phones.removeAll { $0 === socket }
        }
        await tell(3)
        socket.cut()
    }

    // MARK: 알림 창구

    private func push(_ work: String, _ asked: [String: String]) -> (Int, [String: Any]) {
        my.withLock { my in
            if my.noPush { return (501, ["ok": false, "error": "push-not-configured"]) }
            if work == "register" {
                guard let token = asked["token"], let env = asked["env"], env == "sandbox" || env == "production" else { return (400, ["ok": false]) }
                let id = Data((0..<16).map { _ in UInt8.random(in: 0...255) }).base64URL
                my.boxes[id] = ["token": token, "env": env, "secret": "s-" + id]
                return (200, ["ok": true, "push_id": id, "secret": "s-" + id])
            }
            guard let id = asked["push_id"], let box = my.boxes[id] else { return (404, ["ok": false, "error": "gone", "gone": true]) }
            if work == "send" {
                my.notes.append(asked)
                return (200, ["ok": true])
            }
            guard asked["secret"] == box["secret"] else { return (403, ["ok": false, "error": "bad-secret"]) }
            if work == "forget" { my.boxes[id] = nil } else { my.boxes[id]?.merge(asked) { $1 } }
            return (200, ["ok": true])
        }
    }
}
