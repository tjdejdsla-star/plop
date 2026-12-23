import Foundation
import PlopData
import Synchronization

/// 시험과 미리 보기에서 본체 노릇을 하는 것. 받은 요청을 적어 두고, 정해 준 답을 돌려준다.
public nonisolated final class FakeTransport: Transport {
    private struct Inside {
        var state: JSON
        var answers: [String: JSON] = [:]
        /// 이 주소로 시키면 저 주소의 답이 바뀐다.
        var turns: [String: [String: JSON]] = [:]
        var refusals: [String: (Int, String)] = [:]
        var files: [String: (Data, String)] = [:]
        var calls: [Call] = []
        var isAway = false
        var pipes: [AsyncThrowingStream<Data, any Error>.Continuation] = []
        var delay = Duration.zero
    }

    private let inside: Mutex<Inside>

    /// `state` 는 이어지자마자 보내는 지금의 모든 것.
    public init(state: JSON = [:], answers: [String: JSON] = [:]) {
        inside = Mutex(Inside(state: state, answers: answers))
    }

    /// 물음표 앞까지의 주소에 줄 답.
    public func answer(_ path: String, _ json: JSON) { inside.withLock { $0.answers[path] = json } }
    /// `call` 을 받고 나면 `path` 의 답이 이것이 된다. 진짜 본체처럼 시킨 뒤에야 달라진다.
    public func answer(_ path: String, _ json: JSON, after call: String) { inside.withLock { $0.turns[call, default: [:]][path] = json } }
    /// 그림이나 영상의 몸. 진짜 본체처럼 달라는 도막만 준다.
    public func serve(_ path: String, _ data: Data, type: String) { inside.withLock { $0.files[path] = (data, type) } }
    /// 이 주소는 안 된다고 한다.
    public func refuse(_ path: String, _ status: Int = 409, _ say: String) { inside.withLock { $0.refusals[path] = (status, say) } }
    public func allow(_ path: String) { inside.withLock { $0.refusals[path] = nil } }
    /// 답을 이만큼 늦게 준다.
    public func slow(_ delay: Duration) { inside.withLock { $0.delay = delay } }

    /// 지금까지 받은 요청. `method` 를 주면 그것만.
    public func calls(_ method: Call.Method? = nil) -> [Call] {
        inside.withLock { $0.calls.filter { method == nil || $0.method == method } }
    }

    /// 본체를 끄거나 켠다. 끄면 열린 줄도 끊긴다.
    public func setAway(_ away: Bool) {
        let cut = inside.withLock { i in
            i.isAway = away
            defer { if away { i.pipes = [] } }
            return away ? i.pipes : []
        }
        for pipe in cut { pipe.finish(throwing: Fault.away) }
    }

    /// 달라진 칸을 흘려보낸다.
    public func push(_ fields: [String: JSON], gone: [String] = []) {
        inside.withLock { i in
            var all = i.state.fields
            for (key, value) in fields { all[key] = value }
            for key in gone { all[key] = nil }
            i.state = .object(all)
        }
        push("part", ["set": .object(fields), "gone": JSON(gone)])
    }

    /// 이름 붙은 소식 하나를 흘려보낸다.
    public func push(_ name: String, _ json: JSON) {
        let data = Self.message(name, json)
        for pipe in inside.withLock({ $0.pipes }) { pipe.yield(data) }
    }

    private static func message(_ name: String, _ json: JSON) -> Data { Data("event: \(name)\ndata: ".utf8) + json.data + Data("\n\n".utf8) }

    public func send(_ call: Call) async throws -> Reply {
        let (away, delay) = inside.withLock { i in
            if !i.isAway { i.calls.append(call) }
            return (i.isAway, i.delay)
        }
        if delay > .zero { try await Task.sleep(for: delay) }
        if away { throw Fault.away }
        let path = String(call.path.prefix { $0 != "?" })
        return inside.withLock { i in
            if let (status, say) = i.refusals[path] {
                return Reply(status: status, body: (["ok": false, "error": .string(say)] as JSON).data)
            }
            if call.method == .post, let new = i.turns.removeValue(forKey: path) { i.answers.merge(new) { $1 } }
            if path == "/state" { return Reply(status: 200, body: i.state.data) }
            if let file = i.files[path] { return Self.part(of: file, call.headers["range"]) }
            if let answer = i.answers[path] { return Reply(status: 200, body: answer.data) }
            return call.method == .get ? Reply(status: 404, body: Data("{\"ok\":false}".utf8)) : Reply(status: 200, body: Data("{\"ok\":true}".utf8))
        }
    }

    public func open(_ call: Call) async throws -> Flow {
        let (chunks, pipe) = AsyncThrowingStream<Data, any Error>.makeStream()
        let away = inside.withLock { i in
            guard !i.isAway else { return true }
            guard call.path.hasPrefix("/events") else { return false }
            i.calls.append(call)
            pipe.yield(Self.message("state", i.state))
            i.pipes.append(pipe)
            return false
        }
        if away { throw Fault.away }
        guard !call.path.hasPrefix("/events") else { return Flow(status: 200, headers: [:], chunks: chunks) }
        let reply = try await send(call)
        pipe.yield(reply.body)
        pipe.finish()
        return Flow(status: reply.status, headers: reply.headers, chunks: chunks)
    }

    private static func part(of file: (data: Data, type: String), _ range: String?) -> Reply {
        let whole = file.data.count
        var headers = ["content-type": file.type, "accept-ranges": "bytes", "content-length": String(whole)]
        let ends = range?.dropFirst("bytes=".count).split(separator: "-", omittingEmptySubsequences: false).map { Int($0) }
        guard let ends, ends.count == 2, let start = ends[0], start < whole else { return Reply(status: 200, headers: headers, body: file.data) }
        let end = min(ends[1] ?? whole - 1, whole - 1)
        headers["content-range"] = "bytes \(start)-\(end)/\(whole)"
        headers["content-length"] = String(end - start + 1)
        return Reply(status: 206, headers: headers, body: file.data.subdata(in: start..<(end + 1)))
    }
}
