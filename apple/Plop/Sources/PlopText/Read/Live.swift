import Observation

/// 지금 쓰이고 있는 글. 조각이 올 때마다 화면 밖에서 마지막 덩이만 다시 읽는다.
///
///     @State private var live = Live()
///     live.add("## 결과\n")        // 새로 온 조각만
///     live.show(whole)             // 온 글 전체를 줄 때. 앞이 같으면 늘어난 만큼만 읽는다
///     live.finish()                // 다 왔다
///     Page(live.writing)
@Observable
public final class Live {
    public private(set) var writing = Writing()
    /// 아직 글이 더 올 수 있다.
    public private(set) var isGrowing = true

    @ObservationIgnored private let desk = Desk()
    @ObservationIgnored private var whole = ""
    @ObservationIgnored private var waiting: [Job] = []
    @ObservationIgnored private var work: Task<Void, Never>?

    public init(_ start: String = "") {
        if !start.isEmpty { add(start) }
    }

    public func add(_ piece: String) {
        guard !piece.isEmpty else { return }
        whole += piece
        isGrowing = true
        // 읽는 동안 쌓인 조각은 한꺼번에 읽는다
        if case .add(let before) = waiting.last { waiting[waiting.count - 1] = .add(before + piece) } else { waiting.append(.add(piece)) }
        run()
    }

    public func show(_ text: String) {
        guard text.utf8.count != whole.utf8.count || text != whole else { return }
        guard text.utf8.count > whole.utf8.count, text.utf8.starts(with: whole.utf8) else {
            whole = ""
            waiting = [.clear]
            return add(text)
        }
        add(String(decoding: text.utf8.dropFirst(whole.utf8.count), as: UTF8.self))
    }

    public func finish() {
        guard isGrowing else { return }
        isGrowing = false
        waiting.append(.finish)
        run()
    }

    /// 지금까지 준 것을 다 읽을 때까지 기다린다.
    public func settled() async { await work?.value }

    private func run() {
        guard work == nil else { return }
        work = Task {
            while !waiting.isEmpty {
                let jobs = waiting
                waiting = []
                writing = await desk.take(jobs)
            }
            work = nil
        }
    }

    nonisolated enum Job: Sendable { case add(String), clear, finish }

    /// 읽는 일을 맡는 자리. 글을 들고 있어 매번 통째로 건네지 않는다.
    private actor Desk {
        private var reader = Reader()

        func take(_ jobs: [Job]) -> Writing {
            for job in jobs {
                switch job {
                case .add(let piece): reader.append(piece)
                case .clear: reader = Reader()
                case .finish: reader.finish()
                }
            }
            return Writing(title: nil, blocks: reader.blocks, parts: reader.parts)
        }
    }
}
