import Foundation
import Synchronization

/// 읽는 쪽이 아직 가져가지 않은 몸의 크기. 한 줄의 모든 답이 함께 센다.
final class Backlog: Sendable {
    /// 이만큼 쌓이면 줄이 더 받지 않고, 이만큼으로 줄면 다시 받는다.
    static let full = 4 << 20, calm = 1 << 20

    private let bytes = Mutex(0)
    /// 넘칠 만큼 쌓였다가 줄었을 때 부른다
    private let eased: @Sendable () -> Void

    init(eased: @escaping @Sendable () -> Void) { self.eased = eased }

    var isFull: Bool { bytes.withLock { $0 >= Self.full } }

    func add(_ n: Int) { bytes.withLock { $0 += n } }

    func take(_ n: Int) {
        let crossed = bytes.withLock { b in
            let was = b
            b -= n
            return was > Self.calm && b <= Self.calm
        }
        if crossed { eased() }
    }
}

/// 조금씩 오는 몸. 줄이 넣고 읽는 쪽이 꺼낸다. 다 읽기 전에 놓으면 요청도 거둔다.
final class Pipe: Sendable {
    fileprivate struct Inside {
        var pieces: [Data] = []
        var next = 0
        /// 아직 Backlog 에 세어 둔 크기
        var kept = 0
        var over: Result<Void, any Error>?
        var reader: CheckedContinuation<Data?, any Error>?
        var read = ContinuousClock.now
    }
    private let inside = Mutex(Inside())
    private let backlog: Backlog
    private let quit: @Sendable () -> Void

    init(_ backlog: Backlog, quit: @escaping @Sendable () -> Void) {
        (self.backlog, self.quit) = (backlog, quit)
    }

    deinit {
        let (kept, over) = inside.withLock { ($0.kept, $0.over != nil) }
        if kept > 0 { backlog.take(kept) }
        if !over { quit() }
    }

    // MARK: 줄 쪽

    func push(_ piece: Data) {
        let reader: CheckedContinuation<Data?, any Error>? = inside.withLock { my in
            guard my.over == nil, !piece.isEmpty else { return nil }
            if let reader = my.reader {
                my.reader = nil
                return reader
            }
            my.pieces.append(piece)
            my.kept += piece.count
            backlog.add(piece.count)
            return nil
        }
        reader?.resume(returning: piece)
    }

    /// 다 왔거나(nil) 끊겼다. 쌓아 둔 것은 마저 읽을 수 있지만, 더 올 것이 없으니 줄을 막지는 않는다.
    func finish(_ error: (any Error)? = nil) {
        let (reader, kept): (CheckedContinuation<Data?, any Error>?, Int) = inside.withLock { my in
            guard my.over == nil else { return (nil, 0) }
            my.over = error.map { .failure($0) } ?? .success(())
            defer { (my.reader, my.kept) = (nil, 0) }
            return (my.reader, my.kept)
        }
        if kept > 0 { backlog.take(kept) }
        reader?.resume(with: error.map { .failure($0) } ?? .success(nil))
    }

    /// 쌓아 두고 읽지 않은 지 얼마나 됐나. 쌓인 것이 없으면 nil.
    func idle(_ now: ContinuousClock.Instant) -> Duration? {
        inside.withLock { $0.kept > 0 ? now - $0.read : nil }
    }

    // MARK: 읽는 쪽

    /// 다음 조각. 다 왔으면 nil. 기다리다 그만두면(Task 취소) 요청도 거둔다.
    func next() async throws -> Data? {
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { reader in
                let ready: Result<Data?, any Error>? = inside.withLock { my in
                    my.read = .now
                    if let piece = my.pop() {
                        if my.over == nil {
                            my.kept -= piece.count
                            backlog.take(piece.count)
                        }
                        return .success(piece)
                    }
                    if let over = my.over { return over.map { nil } }
                    guard my.reader == nil else { return .failure(CancellationError()) }
                    my.reader = reader
                    return nil
                }
                if let ready { reader.resume(with: ready) }
            }
        } onCancel: {
            finish(CancellationError())
            quit()
        }
    }
}

extension Pipe.Inside {
    fileprivate mutating func pop() -> Data? {
        guard next < pieces.count else { return nil }
        let piece = pieces[next]
        pieces[next] = Data()
        next += 1
        if next == pieces.count { (pieces, next) = ([], 0) }
        return piece
    }
}
