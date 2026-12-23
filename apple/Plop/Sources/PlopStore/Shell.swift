import Foundation
import PlopData

/// 터미널: 열고, 나오는 글을 듣고, 친 것을 보낸다.
extension Files {
    public func openTerminal(in folder: String?, run: String? = nil, columns: Int, rows: Int) async throws(Fault) -> Terminal {
        let new = try await wire.ask(API.openTerminal(in: folder, run: run, columns: columns, rows: rows))
        terminals.touch()
        return new
    }

    /// 그 폴더에 적혀 있어 바로 돌릴 수 있는 명령.
    public func recipes(in folder: String) async -> [Recipe] { (try? await wire.ask(API.recipes(in: folder))) ?? [] }

    /// 터미널이 뱉는 것을 이어서 받는다. 받은 것을 다 쓴 뒤에 다음 것을 가져와, 글이 쏟아져도 메모리에 쌓이지 않는다.
    public func output(of terminal: String) -> AsyncStream<Output> { Tape(wire) { API.output(terminal: terminal, since: $0) }.stream }
    /// 맡긴 일이 하면서 남긴 글.
    public func output(of job: Int) -> AsyncStream<Output> { Tape(wire) { API.output(job: job, since: $0) }.stream }

    public func type(_ data: String, in terminal: String) { hands.add(.words(data), terminal) }
    public func resize(_ terminal: String, columns: Int, rows: Int) { hands.add(.size(columns, rows), terminal) }
    public func rename(_ terminal: String, _ title: String) {
        send(API.rename(terminal: terminal, title), terminals.cover { all in
            guard let at = all.firstIndex(where: { $0.id == terminal }) else { return }
            all[at].title = title
        })
    }
    public func close(_ terminal: String) { send(API.close(terminal: terminal), terminals.cover { $0.removeAll { $0.id == terminal } }) }

    private func send(_ call: Call, _ done: @escaping Cover) {
        let wire = wire
        Task {
            let isDone = (try? await wire.tell(call)) != nil
            done(isDone)
            terminals.touch()
        }
    }
}

/// 이어서 나오는 글을 차례로 읽는다.
private actor Tape {
    private let wire: Wire
    private let query: @Sendable (Int) -> Query<Output>
    private var at = 0
    private var isOver = false

    init(_ wire: Wire, _ query: @escaping @Sendable (Int) -> Query<Output>) {
        self.wire = wire
        self.query = query
    }

    nonisolated var stream: AsyncStream<Output> { AsyncStream { await self.next() } }

    /// 끝난 것은 남은 글을 다 준 뒤에 `isAlive` 가 거짓인 것을 한 번 준다.
    private func next() async -> Output? {
        while !isOver, !Task.isCancelled {
            do throws(Fault) {
                var new = try await wire.ask(query(at))
                let isSame = new.next == at || new.data.isEmpty && new.next <= at
                at = new.next
                if isSame, !new.isAlive {
                    isOver = true
                    return new
                }
                guard !isSame else { continue }
                new.isAlive = true
                return new
            } catch {
                guard error.isPassing else { break }
                try? await Task.sleep(for: .seconds(1))
            }
        }
        isOver = true
        return nil
    }
}

/// 터미널로 보내는 손. 앞의 것이 가는 동안 친 글은 모아서 한 번에 보낸다. 멀리서 빨리 쳐도 밀리지 않고 차례도 뒤바뀌지 않는다.
final class Hands {
    enum Step {
        case words(String)
        case size(Int, Int)

        fileprivate func call(_ terminal: String) -> Call {
            switch self {
            case .words(let words): API.type(terminal: terminal, words)
            case .size(let columns, let rows): API.resize(terminal: terminal, columns: columns, rows: rows)
            }
        }
    }

    private let wire: Wire
    private var waiting: [(terminal: String, step: Step)] = []
    private var isGoing = false

    init(_ wire: Wire) { self.wire = wire }

    func add(_ step: Step, _ terminal: String) {
        switch (waiting.last, step) {
        case (.some((terminal, .words(let before))), .words(let more)): waiting[waiting.count - 1].step = .words(before + more)
        case (.some((terminal, .size)), .size): waiting[waiting.count - 1].step = step
        default: waiting.append((terminal, step))
        }
        guard !isGoing else { return }
        isGoing = true
        Task {
            while !waiting.isEmpty {
                let first = waiting.removeFirst()
                _ = try? await wire.tell(first.step.call(first.terminal))
            }
            isGoing = false
        }
    }
}
