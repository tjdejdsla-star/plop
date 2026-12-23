import Foundation

/// 답의 머리말과, 조금씩 오는 몸.
struct Answer: Sendable {
    let status: Int
    let headers: [String: String]
    let body: Pipe
}

/// 줄이 끊겨 답을 받지 못했다.
struct Cut: Error {
    /// 요청이 통째로 나간 뒤였나. 아니라면 컴퓨터는 이 요청을 하지 않은 것이 확실하다
    let reached: Bool
}

/// 다른 줄로 갈아탔다. 끝없이 흐르는 답은 새 줄에서 다시 청해야 한다.
struct Moved: Error {}

/// 컴퓨터가 요청을 받지 않았다(한꺼번에 너무 많음, 너무 큼, 본체가 답하지 않음).
struct Refusal: Error {
    let why: String
    init(_ why: String) { self.why = why }
}

/// 답을 기다리는 요청 하나. Line 안에서만 만진다.
final class Ask {
    typealias Head = (status: Int, headers: [String: String])

    /// 읽는 쪽이 놓으면 사라진다
    private(set) weak var pipe: Pipe?
    let whole: Bool
    let began = ContinuousClock.now
    /// 컴퓨터가 할 수 있을 만큼 다 나갔나
    var reached = false
    private(set) var limit: ContinuousClock.Instant?
    private let patience: Duration
    private var result: Result<Head, any Error>?
    private var waiter: CheckedContinuation<Void, Never>?

    init(_ pipe: Pipe, patience: Duration, whole: Bool) {
        (self.pipe, self.patience, self.whole) = (pipe, patience, whole)
        limit = began + patience
    }

    /// 아직 받을 것이 남아 줄이 살아 있는지 궁금한가.
    var waiting: Bool { whole || result == nil }

    /// 끝이 없는 답(바뀐 것 소식). 통째로 기다리는 쪽에는 그런 것이 없다.
    var endless: Bool {
        guard !whole, case .success(let head) = result else { return false }
        return head.headers["content-type"]?.hasPrefix("text/event-stream") == true
    }

    /// 오가는 것이 있으면 기다리는 시간을 새로 센다.
    func touch(_ slack: Duration = .zero) { if limit != nil { limit = .now + patience + slack } }

    func got(_ status: Int, _ headers: [String: String]) {
        settle(.success((status, headers)))
        if whole { touch() } else { limit = nil }  // 끝없이 흐르는 답은 조용해도 된다
    }

    func finish(_ error: (any Error)?) {
        limit = nil
        settle(error.map { .failure($0) } ?? .failure(Refusal("no head")))
        pipe?.finish(error)
    }

    private func settle(_ new: Result<Head, any Error>) {
        guard result == nil else { return }
        result = new
        waiter?.resume()
        waiter = nil
    }

    func head(isolation: isolated (any Actor)? = #isolation) async throws -> Head {
        if result == nil { await withCheckedContinuation { waiter = $0 } }
        guard let result else { throw CancellationError() }
        return try result.get()
    }
}
