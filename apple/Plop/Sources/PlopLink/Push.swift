import Foundation
import PlopData
import Security

extension LinkTransport {
    /// 이 폰으로 알림을 받는다. token 은 iOS 가 준 기기 번호다. iOS 가 번호를 줄 때마다 부른다(보통 앱을 켤 때마다 한 번).
    ///
    /// backup 은 컴퓨터가 쓰는 중계가 알림을 다루지 못할 때(제 중계를 돌리는 사람) 대신 쓸 중계다.
    @concurrent
    public func pushOn(_ token: Data, sandbox: Bool, backup: URL? = nil) async throws {
        try await keeper.pushOn(token, sandbox: sandbox, backup: backup.flatMap { Relay($0.absoluteString) })
    }

    /// 알림을 끊고, 중계에 맡긴 기기 번호도 지운다.
    @concurrent
    public func pushOff() async throws { try await keeper.pushOff() }

    /// 이 컴퓨터와의 짝을 푼다. 컴퓨터가 꺼져 있어도 폰의 열쇠는 지워진다.
    ///
    /// 컴퓨터의 기기 목록에는 이름이 남는다(본체는 폰이 저 자신을 지우는 것을 받지 않는다). 열쇠가 없어져 다시 쓸 수는 없다.
    @concurrent
    public func unpair() async throws {
        try? await limit(.seconds(8), or: Fault.slow) { [self] in try await pushOff() }
        await keeper.sleep()
        try await keeper.vault.remove(keeper.computer.id)
    }
}

extension Keeper {
    func pushOn(_ token: Data, sandbox: Bool, backup: Relay?) async throws {
        try await inTurn { keeper in
            let line = try await keeper.line()
            let computer = await keeper.computer
            var mail = computer.mail
            // 컴퓨터가 중계를 옮겼으면 알림도 새 중계로 옮긴다
            if let old = mail, old.relay != computer.relay, old.relay != backup {
                try? await Desk(relay: old.relay).forget(old)
                mail = nil
            }
            // 컴퓨터가 알림 자리를 잃었으면 중계에서도 사라졌을 수 있어 다시 확인한다
            if var old = mail, old.token != token || old.sandbox != sandbox || !line.hello.push {
                (old.token, old.sandbox) = (token, sandbox)
                mail = try await Desk(relay: old.relay).update(old) ? old : nil
            }
            if mail == nil { mail = try await keeper.register(token, sandbox, backup) }
            guard let mail else { return }
            try await keeper.keep(mail)
            try await keeper.tell(.push(mail))
        }
    }

    /// 컴퓨터에 한마디 한다. 두 번 들어도 같은 말이라, 그 사이 줄이 끊겼으면 새 줄로 다시 한다.
    private func tell(_ say: Say) async throws {
        var dead: Line?
        for _ in 0..<3 {
            let line = try await line(after: dead)
            do { return try await line.post(say) } catch is Cut { dead = line }
        }
        throw Fault.away
    }

    /// 컴퓨터가 알림 자리를 모른다고 했다(지웠거나 중계가 없어졌다고 알려 주었다).
    func pushAgain() async throws {
        guard let mail = computer.mail else { return }
        try await pushOn(mail.token, sandbox: mail.sandbox, backup: mail.relay)
    }

    func pushOff() async throws {
        try await inTurn { keeper in
            guard let mail = await keeper.computer.mail else { return }
            // 둘 가운데 하나만 되어도 알림은 멎지만, 기기 번호는 중계에서 꼭 지운다
            try? await limit(.seconds(5), or: Fault.slow) { try await keeper.tell(.pushOff) }
            try await Desk(relay: mail.relay).forget(mail)
            try await keeper.keep(nil)
        }
    }

    private func register(_ token: Data, _ sandbox: Bool, _ backup: Relay?) async throws -> Mail {
        do {
            return try await Desk(relay: computer.relay).register(token, sandbox: sandbox)
        } catch Fault.refused(501, _) where backup != nil && backup != computer.relay {
            guard let backup else { throw Fault.away }
            return try await Desk(relay: backup).register(token, sandbox: sandbox)
        }
    }

    /// 앞의 것이 끝난 뒤 한다. 겹치면 폰이 가진 열쇠와 컴퓨터가 가진 열쇠가 어긋난다.
    private func inTurn(_ work: @escaping @Sendable (Keeper) async throws -> Void) async throws {
        let mine = Task { [before = posting] in
            _ = await before?.result
            try await work(self)
        }
        posting = mine
        try await mine.value
    }
}

extension Say {
    /// 알림을 보낼 자리. 봉투 열쇠는 잠긴 줄로 컴퓨터에만 간다.
    static func push(_ mail: Mail) -> Say {
        Say(t: "push", push_id: mail.id, key: mail.key.base64URL, url: mail.relay.url.absoluteString)
    }
    static let pushOff = Say(t: "push_off")
}

/// 중계의 알림 창구. 기기 번호를 맡기고 대신 쓸 번호를 받는다(link/docs/PROTOCOL.md 6장).
struct Desk: Sendable {
    let relay: Relay

    private struct Slip: Codable {
        var push_id: String?
        var secret: String?
        var token: String?
        var env: String?

        init(id: String? = nil, secret: String? = nil, token: Data? = nil, sandbox: Bool = false) {
            (push_id, self.secret) = (id, secret)
            self.token = token.map { $0.map { String(format: "%02x", $0) }.joined() }
            env = token.map { _ in sandbox ? "sandbox" : "production" }
        }
    }

    func register(_ token: Data, sandbox: Bool) async throws -> Mail {
        let (status, slip) = try await ask("register", Slip(token: token, sandbox: sandbox))
        guard status == 200, let id = slip?.push_id, let secret = slip?.secret else {
            throw Fault.refused(status: status, say: String(localized: "중계 서버가 알림을 받아 주지 않았어요. 잠시 뒤 다시 해 주세요."))
        }
        return Mail(id: id, secret: secret, relay: relay, key: Noise.Private().rawRepresentation, token: token, sandbox: sandbox)
    }

    /// 새 기기 번호를 알린다. 중계가 그 자리를 모르면 false.
    func update(_ mail: Mail) async throws -> Bool {
        let (status, _) = try await ask("update", Slip(id: mail.id, secret: mail.secret, token: mail.token, sandbox: mail.sandbox))
        return try known(status)
    }

    func forget(_ mail: Mail) async throws {
        let (status, _) = try await ask("forget", Slip(id: mail.id, secret: mail.secret))
        _ = try known(status)
    }

    private func known(_ status: Int) throws -> Bool {
        switch status {
        case 200: return true
        case 400, 403, 404, 501: return false
        default: throw Fault.away
        }
    }

    private func ask(_ work: String, _ slip: Slip) async throws -> (Int, Slip?) {
        var request = URLRequest(url: relay.desk(work), timeoutInterval: 15)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(slip)
        let session = URLSession(configuration: .ephemeral)
        defer { session.finishTasksAndInvalidate() }
        guard let (data, answer) = try? await session.data(for: request), let answer = answer as? HTTPURLResponse else {
            try Task.checkCancellation()
            throw Fault.away
        }
        return (answer.statusCode, try? JSONDecoder().decode(Slip.self, from: data))
    }
}
