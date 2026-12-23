import Dispatch
import Foundation
import Network
import Synchronization

/// 웹소켓 한 줄. 지나는 것은 모두 잠긴 상자다. 되부름은 언제나 queue 위에서 온다.
final class Wire: Sendable {
    let queue = DispatchSerialQueue(label: "plop.link.wire", qos: .userInitiated)
    private let link: NWConnection

    /// direct 는 같은 Wi-Fi 나 Tailscale 로 바로 가는 주소다. 휴대전화 망으로는 보내지 않는다.
    init(_ url: URL, direct: Bool) {
        let socket = NWProtocolWebSocket.Options()
        socket.autoReplyPing = true
        socket.maximumMessageSize = 70_000
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true
        let how = NWParameters(tls: url.scheme == "wss" ? NWProtocolTLS.Options() : nil, tcp: tcp)
        how.defaultProtocolStack.applicationProtocols.insert(socket, at: 0)
        if direct {
            how.prohibitedInterfaceTypes = [.cellular]
            how.preferNoProxies = true
        }
        link = NWConnection(to: .url(url), using: how)
    }

    deinit { link.cancel() }

    /// 열릴 때까지. 그만두면(Task 취소) 줄을 거둔다.
    func open() async throws {
        let once = Once<Void>()
        // 닿지 않는 주소는 길이 바뀔 때까지 기다리지 않는다. 다시 해 보는 때는 Keeper 가 정한다
        link.stateUpdateHandler = { state in
            switch state {
            case .ready: once.settle(.success(()))
            case .waiting(let error), .failed(let error): once.settle(.failure(End(error)))
            case .cancelled: once.settle(.failure(CancellationError()))
            default: break
            }
        }
        defer { link.stateUpdateHandler = nil }
        link.start(queue: queue)
        try await once.value()
    }

    /// 망이 사라지거나(false) 돌아올 때(true), 그리고 더 나은 망이 생겼을 때.
    func watch(viable: @escaping @Sendable (Bool) -> Void, better: @escaping @Sendable () -> Void) {
        link.viabilityUpdateHandler = viable
        link.betterPathUpdateHandler = { if $0 { better() } }
    }

    func send(_ box: Data, done: @escaping @Sendable (NWError?) -> Void) {
        let meta = NWProtocolWebSocket.Metadata(opcode: .binary)
        let context = NWConnection.ContentContext(identifier: "box", metadata: [meta])
        link.send(content: box, contentContext: context, isComplete: true, completion: .contentProcessed(done))
    }

    /// 다음 상자 하나.
    func take(_ got: @escaping @Sendable (Result<Data, End>) -> Void) {
        link.receiveMessage { [weak self] data, context, _, error in
            let meta = context?.protocolMetadata(definition: NWProtocolWebSocket.definition) as? NWProtocolWebSocket.Metadata
            // 저쪽이 닫은 까닭은 끊겼다는 오류와 함께 올 수 있어 먼저 본다
            if meta?.opcode == .close { return got(.failure(.closed(meta?.closeCode.number ?? 0))) }
            if let error { return got(.failure(End(error))) }
            switch meta?.opcode {
            case .binary: got(.success(data ?? Data()))
            case nil: got(.failure(.gone))
            default: self?.take(got)
            }
        }
    }

    /// 악수에서만 쓴다: 하나 보내고 하나 받는다. 저쪽이 까닭을 말하고 닫았으면 보내기가 먼저 실패해도 그 까닭을 듣는다.
    func trade(_ box: Data) async throws -> Data {
        let once = Once<Data>()
        send(box) { _ in }
        take { once.settle($0.mapError { $0 }) }
        return try await once.value()
    }

    /// 앞서 보낸 것이 나간 뒤 닫는다. 나가지 못하고 있으면 1초만 기다린다.
    func close() {
        let meta = NWProtocolWebSocket.Metadata(opcode: .close)
        meta.closeCode = .protocolCode(.normalClosure)
        let context = NWConnection.ContentContext(identifier: "close", metadata: [meta])
        link.send(content: nil, contentContext: context, isComplete: true, completion: .contentProcessed { [link] _ in link.cancel() })
        queue.asyncAfter(deadline: .now() + 1) { [link] in link.cancel() }
    }
}

/// 되부름을 한 번만 받아 기다리는 쪽에 넘긴다.
final class Once<Value: Sendable>: Sendable {
    private enum State {
        case empty
        case waiting(CheckedContinuation<Value, any Error>)
        case done(Result<Value, any Error>)
    }
    private let state = Mutex(State.empty)

    func settle(_ result: Result<Value, any Error>) {
        let waiter: CheckedContinuation<Value, any Error>? = state.withLock {
            switch $0 {
            case .done: return nil
            case .empty:
                $0 = .done(result)
                return nil
            case .waiting(let w):
                $0 = .done(result)
                return w
            }
        }
        waiter?.resume(with: result)
    }

    /// 한 곳에서만 기다린다. 그만두면(Task 취소) 곧바로 돌아온다.
    func value() async throws -> Value {
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { waiter in
                let ready: Result<Value, any Error>? = state.withLock {
                    if case .done(let result) = $0 { return result }
                    $0 = .waiting(waiter)
                    return nil
                }
                if let ready { waiter.resume(with: ready) }
            }
        } onCancel: {
            settle(.failure(CancellationError()))
        }
    }
}

extension NWProtocolWebSocket.CloseCode {
    fileprivate var number: UInt16 {
        switch self {
        case .protocolCode(let code): code.rawValue
        case .applicationCode(let code), .privateCode(let code): code
        @unknown default: 0
        }
    }
}
