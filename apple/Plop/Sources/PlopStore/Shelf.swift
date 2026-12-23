import Foundation
import Observation
import PlopData

/// 볼 때만 가져오는 것 하나(메모 목록, 설정, 스레드 목록).
///
///     .task { await plop.memos.page.watch() }     // 보이는 동안 새것으로 맞춘다
///     if let page = plop.memos.page.value { … }
///
/// 가려지면 묻지 않는다. 가려진 사이 달라졌으면 다음에 보일 때 한 번 가져온다.
@Observable public final class Shelf<Value: Sendable & Equatable> {
    public private(set) var value: Value?
    /// 처음 가져오는 데 실패한 까닭. 이미 보이는 것이 있으면 조용히 둔다.
    public private(set) var fault: Fault?
    public private(set) var isLoading = false

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private var query: Query<Value>
    /// 본체가 준 것. 보이는 것은 여기에 `covers` 를 덧씌운 것이다.
    @ObservationIgnored private var truth: Value?
    @ObservationIgnored private var covers: [(id: Int, edit: (inout Value) -> Void)] = []
    @ObservationIgnored private var last = 0
    @ObservationIgnored private var watchers = 0
    @ObservationIgnored private var isStale = true
    @ObservationIgnored private var loading: Task<Void, Never>?
    @ObservationIgnored private let arrive: (Value) -> Void

    init(_ wire: Wire, _ query: Query<Value>, arrive: @escaping (Value) -> Void = { _ in }) {
        self.wire = wire
        self.query = query
        self.arrive = arrive
    }

    /// 보이는 동안 붙어 있는다. 화면이 사라지면 저절로 끝난다.
    public func watch() async {
        watchers += 1
        defer { watchers -= 1 }
        if isStale || truth == nil { refresh() }
        let (still, end) = AsyncStream<Never>.makeStream()
        await withTaskCancellationHandler {
            for await _ in still {}
        } onCancel: {
            end.finish()
        }
    }

    /// 지금 다시 가져온다.
    public func refresh() {
        isStale = true
        guard loading == nil else { return }
        loading = Task { await load() }
    }

    /// 다 가져올 때까지 기다린다(끌어내려 새로 고치기).
    public func reload() async {
        refresh()
        await loading?.value
    }

    /// 다른 것을 묻는다(찾는 말이나 거르개가 바뀔 때). 보이던 것은 새것이 올 때까지 둔다.
    func ask(_ query: Query<Value>) {
        guard query.call != self.query.call else { return }
        self.query = query
        refresh()
    }

    /// 달라졌다는 소식. 보는 사람이 있을 때만 가져온다.
    func touch() {
        isStale = true
        if watchers > 0 { refresh() }
    }

    private func load() async {
        isLoading = truth == nil
        while isStale {
            isStale = false
            let asked = query.call
            do throws(Fault) {
                let new = try await wire.ask(query)
                // 묻는 사이 달라졌다는 소식이 왔으면 이 답은 옛것이다. 아직 보이는 것이 없을 때만 먼저 보인다
                if asked == query.call, !isStale || truth == nil { put(new) }
            } catch {
                if truth == nil { fault = error }
                // 이어지면 가게가 다시 두드린다
                isStale = true
                break
            }
        }
        isLoading = false
        loading = nil
    }

    /// 본체가 준 새것.
    func put(_ new: Value) {
        truth = new
        fault = nil
        draw()
    }

    // MARK: 먼저 보이기

    /// 본체의 답을 기다리지 않고 바꿔 보인다. `uncover` 할 때까지 새것이 와도 그 위에 덧씌운다.
    func cover(_ edit: @escaping (inout Value) -> Void) -> Int {
        last += 1
        covers.append((last, edit))
        draw()
        return last
    }

    /// `keeps` 면 본체가 받은 것이다. 새것이 올 때까지 바뀐 채로 둔다.
    func uncover(_ id: Int, keeps: Bool) {
        guard let i = covers.firstIndex(where: { $0.id == id }) else { return }
        let edit = covers.remove(at: i).edit
        if keeps, var new = truth {
            edit(&new)
            truth = new
            touch()
        }
        draw()
    }

    private func draw() {
        guard var new = truth else { return }
        for cover in covers { cover.edit(&new) }
        guard new != value else { return }
        value = new
        arrive(new)
    }
}
