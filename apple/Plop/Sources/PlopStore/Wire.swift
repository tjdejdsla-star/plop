import Foundation
import PlopData

/// 묻고 답을 읽는 손. 가게마다 이것 하나로 본체와 말한다. 읽는 일은 모두 메인 스레드 밖에서 한다.
public nonisolated struct Wire: Sendable {
    public let transport: any Transport

    public init(_ transport: any Transport) {
        self.transport = transport
    }

    /// `keep` 은 제대로 읽힌 답만 받는다.
    @concurrent public func ask<Answer: Sendable>(
        _ query: Query<Answer>, keep: (@Sendable (JSON) -> Void)? = nil
    ) async throws(Fault) -> Answer {
        let json = try Self.open(await send(query.call))
        guard let answer = query.read(json) else { throw .garbled }
        keep?(json)
        return answer
    }

    /// 시키고 됐는지만 본다.
    @discardableResult
    @concurrent public func tell(_ call: Call) async throws(Fault) -> JSON {
        try Self.open(await send(call))
    }

    private func send(_ call: Call) async throws(Fault) -> Reply {
        do {
            return try await transport.send(call)
        } catch {
            throw Fault(error)
        }
    }

    /// 본체는 안 된다는 말을 상태 번호로도, `ok: false` 로도 한다.
    static func open(_ reply: Reply) throws(Fault) -> JSON {
        let json = JSON(reading: reply.body)
        let said = json?["error"].text ?? json?["say"].text
        if reply.status == 401 || reply.status == 403, said == nil { throw .unpaired }
        guard (200..<300).contains(reply.status) else {
            throw .refused(status: reply.status, say: said.flatMap(Plain.line) ?? "")
        }
        if reply.body.isEmpty { return .object([:]) }
        guard let json else { throw .garbled }
        if json["ok"].bool == false { throw .refused(status: 409, say: said.flatMap(Plain.line) ?? "") }
        return json
    }
}

extension Fault {
    /// 어디서 난 탈이든 우리가 아는 몇 가지로 모은다.
    nonisolated init(_ error: any Error) {
        switch error {
        case let fault as Fault: self = fault
        case let url as URLError where url.code == .timedOut: self = .slow
        case is CancellationError: self = .slow
        default: self = .away
        }
    }

    /// 화면에 보일 까닭과 할 일. 본체가 까닭을 말했으면 그 말이 먼저다.
    public nonisolated var line: String {
        switch self {
        case .away: say("컴퓨터의 plop 에 닿지 않아요. 켜져 있는지 봐 주세요.")
        case .unpaired: say("이 폰과 컴퓨터의 연결이 끊겼어요. 다시 이어 주세요.")
        case .slow: say("답이 늦어요. 잠시 뒤에 다시 해 주세요.")
        case .refused(_, let said): said.isEmpty ? say("지금은 할 수 없어요. 잠시 뒤에 다시 해 주세요.") : said
        case .garbled: say("답을 읽지 못했어요. plop 을 새 판으로 바꿔 주세요.")
        }
    }

    /// 파일을 가져오지 못한 까닭. 다시 눌러 될 일인지 사람이 알게.
    public nonisolated var fileLine: String {
        switch self {
        case .away: onPhone(say("지금은 Mac 에 닿지 않아요")) ?? line
        case .slow: say("받는 중에 연결이 끊겼어요. 다시 눌러 주세요")
        case .refused(404, _), .refused(410, _): say("파일이 없어요. 옮겨졌거나 지워졌어요")
        case .refused(413, _): onPhone(say("파일이 너무 커서 앱에서 못 열어요. Mac 에서 열어 주세요")) ?? say("파일이 너무 커서 앱에서 못 열어요")
        case .refused(401, _), .refused(403, _): say("이 파일을 열 권한이 없어요")
        case .refused(_, let said) where !said.isEmpty: said
        case .refused, .garbled: say("파일을 받지 못했어요. 잠시 뒤에 다시 해 주세요")
        case .unpaired: line
        }
    }

    private nonisolated func onPhone(_ words: String) -> String? {
        #if os(iOS)
        words
        #else
        nil
        #endif
    }

    /// 다시 이어지면 될 일인가. 아니면 본체가 정말로 안 된다고 한 것이다.
    nonisolated var isPassing: Bool {
        switch self {
        case .away, .slow: true
        case .refused(let status, _): status >= 500
        default: false
        }
    }
}

/// 이 꾸러미의 사전에서 찾은 말.
nonisolated func say(_ text: String.LocalizationValue) -> String {
    String(localized: text, bundle: .module)
}
