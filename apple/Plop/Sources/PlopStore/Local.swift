import Foundation
import PlopData
import Synchronization

/// 같은 컴퓨터 안의 본체에 닿는 길.
///
/// 본체는 켜질 때마다 자료 폴더의 `port` 에 문 번호를 적는다. 다시 켜져 번호가 바뀌어도 이 파일만 보면 찾는다.
public nonisolated final class LocalTransport: Transport {
    private let portFile: URL?
    private let port: Mutex<Int?>
    private let session: URLSession
    private let flows = Flows()

    /// 본체의 자료 폴더를 알 때.
    public convenience init(folder: URL) {
        self.init(portFile: folder.appending(path: "port"), port: nil)
    }

    /// 문 번호를 알 때(시험).
    public convenience init(port: Int) {
        self.init(portFile: nil, port: port)
    }

    private init(portFile: URL?, port: Int?) {
        self.portFile = portFile
        self.port = Mutex(port)
        let set = URLSessionConfiguration.ephemeral
        set.urlCache = nil
        set.requestCachePolicy = .reloadIgnoringLocalCacheData
        set.httpCookieStorage = nil
        set.httpShouldSetCookies = false
        set.connectionProxyDictionary = [:]
        // 소식 한 줄이 늘 열려 있어서 나머지가 줄을 서지 않게 넉넉히 둔다
        set.httpMaximumConnectionsPerHost = 12
        set.waitsForConnectivity = false
        session = URLSession(configuration: set, delegate: flows, delegateQueue: nil)
    }

    deinit { session.invalidateAndCancel() }

    public func send(_ call: Call) async throws -> Reply {
        try await twice { port in
            let (data, response) = try await self.session.data(for: Self.request(call, port: port))
            guard let http = response as? HTTPURLResponse else { throw Fault.garbled }
            return Reply(status: http.statusCode, headers: Self.headers(http), body: data)
        }
    }

    public func open(_ call: Call) async throws -> Flow {
        try await twice { port in
            var request = try Self.request(call, port: port)
            // 몸이 천천히 흘러도 끊지 않는다. 조용한지는 읽는 쪽이 안다
            request.timeoutInterval = 24 * 3600
            return try await self.flows.start(self.session.dataTask(with: request))
        }
    }

    /// 문이 닫혀 있으면 번호가 바뀌었는지 보고 한 번만 더 해 본다.
    private func twice<T>(_ body: (Int) async throws -> T) async throws -> T {
        guard let first = port.withLock({ $0 }) ?? reread() else { throw Fault.away }
        do {
            return try await body(first)
        } catch let error as URLError where Self.isShut(error) {
            guard let next = reread(), next != first else { throw Fault.away }
            return try await body(next)
        } catch let error as URLError where error.code == .timedOut {
            throw Fault.slow
        }
    }

    private static func isShut(_ error: URLError) -> Bool {
        [.cannotConnectToHost, .networkConnectionLost, .cannotFindHost, .notConnectedToInternet].contains(error.code)
    }

    private func reread() -> Int? {
        guard let portFile, let text = try? String(contentsOf: portFile, encoding: .utf8),
            let found = Int(text.trimmingCharacters(in: .whitespacesAndNewlines)), (1...65535).contains(found)
        else { return nil }
        port.withLock { $0 = found }
        return found
    }

    private static func request(_ call: Call, port: Int) throws -> URLRequest {
        guard let url = URL(string: "http://127.0.0.1:\(port)\(call.path)") else { throw Fault.garbled }
        var request = URLRequest(url: url, timeoutInterval: call.patience)
        request.httpMethod = call.method.rawValue
        request.httpBody = call.body
        for (name, value) in call.headers { request.setValue(value, forHTTPHeaderField: name) }
        // 이 컴퓨터 앞에서만 바꾸는 설정은 본체가 어디서 온 요청인지까지 본다
        if call.path.hasPrefix("/internal/direct") { request.setValue("http://127.0.0.1:\(port)", forHTTPHeaderField: "origin") }
        return request
    }

    fileprivate static func headers(_ http: HTTPURLResponse) -> [String: String] {
        Dictionary(http.allHeaderFields.compactMap { key, value in (key as? String).map { ($0.lowercased(), "\(value)") } }) { $1 }
    }
}

/// 흘러오는 답들. URLSession 의 바이트 하나씩 읽기(`bytes`)는 큰 글에서 수십 배 느려서 덩이째 받는다.
private nonisolated final class Flows: NSObject, URLSessionDataDelegate, Sendable {
    private struct Open {
        var head: CheckedContinuation<Flow, any Error>?
        var chunks: AsyncThrowingStream<Data, any Error>.Continuation
        var stream: AsyncThrowingStream<Data, any Error>
    }

    private let open = Mutex<[Int: Open]>([:])

    func start(_ task: URLSessionDataTask) async throws -> Flow {
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { head in
                let (stream, chunks) = AsyncThrowingStream<Data, any Error>.makeStream()
                chunks.onTermination = { _ in task.cancel() }
                open.withLock { $0[task.taskIdentifier] = Open(head: head, chunks: chunks, stream: stream) }
                task.delegate = self
                task.resume()
            }
        } onCancel: {
            task.cancel()
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse) async -> URLSession.ResponseDisposition {
        let ready = open.withLock { all -> (CheckedContinuation<Flow, any Error>, Flow)? in
            guard let entry = all[dataTask.taskIdentifier], let head = entry.head else { return nil }
            all[dataTask.taskIdentifier]?.head = nil
            let http = response as? HTTPURLResponse
            return (head, Flow(status: http?.statusCode ?? 0, headers: http.map(LocalTransport.headers) ?? [:], chunks: entry.stream))
        }
        if let (head, flow) = ready { head.resume(returning: flow) }
        return .allow
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        let chunks = open.withLock { $0[dataTask.taskIdentifier]?.chunks }
        chunks?.yield(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
        guard let entry = open.withLock({ $0.removeValue(forKey: task.taskIdentifier) }) else { return }
        entry.head?.resume(throwing: error ?? URLError(.badServerResponse))
        entry.chunks.finish(throwing: error)
    }
}
