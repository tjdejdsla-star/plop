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
    /// 지금 보이는 것은 기기에 남겨 둔 옛 모습이다. 본체의 답이 오면 꺼진다.
    public private(set) var isRecalled = false

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private(set) var query: Query<Value>
    /// 본체가 준 것. 보이는 것은 여기에 `covers` 를 덧씌운 것이다.
    @ObservationIgnored private var truth: Value?
    @ObservationIgnored private var covers: [Layer] = []
    @ObservationIgnored private var last = 0
    /// 지금까지 물은 횟수.
    @ObservationIgnored private var asks = 0
    @ObservationIgnored private var watchers = 0
    /// 가진 것이 옛것일 수 있다.
    @ObservationIgnored private(set) var isStale = true
    /// 다시 가져와 달라는 말이 있었다.
    @ObservationIgnored private var isWanted = false
    @ObservationIgnored private var loading: Task<Void, Never>?
    @ObservationIgnored private let arrive: (Value) -> Void
    /// 처음 물은 것의 답만 디스크에 남긴다. 거르개를 바꾼 것은 다시 켰을 때 볼 것이 아니다.
    @ObservationIgnored private let kept: (call: Call, save: Save)?
    /// 본체에 더는 없는 것이면 nil 을 받는다.
    typealias Save = @Sendable (JSON?) -> Void

    /// 먼저 바꿔 보인 것 하나. 본체가 받았으면, 받은 뒤에 물은 답(`until` 번째)이 올 때 걷는다.
    /// 그 전에 물어서 뒤늦게 온 답은 아직 옛것이라, 걷으면 지운 것이 되살아났다 사라진다.
    private struct Layer {
        var id: Int
        var edit: (inout Value) -> Void
        var until: Int?
    }

    /// `cache` 를 주면 마지막으로 본 것을 먼저 보이고, 새것이 올 때마다 남긴다.
    /// 첫 장면에 볼 것이 아니면 `save` 로 따로 남기고 `recall` 로 꺼내 온다.
    init(_ wire: Wire, _ query: Query<Value>, cache: Cache? = nil, arrive: @escaping (Value) -> Void = { _ in }, save: Save? = nil) {
        self.wire = wire
        self.query = query
        self.arrive = arrive
        let path = query.call.path
        let first = cache.map { cache in { @Sendable json in cache.save(shelf: path, json) } as Save }
        kept = (save ?? first).map { (query.call, $0) }
        truth = cache?.shelf(path).flatMap(query.read)
        value = truth
    }

    /// 본체를 기다리는 동안 볼 옛 모습. 답이 먼저 왔으면 버린다.
    func recall(_ old: Value) {
        guard truth == nil else { return }
        isRecalled = true
        truth = old
        draw()
    }

    /// 보이는 동안 붙어 있는다. 화면이 사라지면 저절로 끝난다.
    public func watch() async {
        watchers += 1
        defer { watchers -= 1 }
        if isStale { refresh() }
        let (still, end) = AsyncStream<Never>.makeStream()
        await withTaskCancellationHandler {
            for await _ in still {}
        } onCancel: {
            end.finish()
        }
    }

    /// 지금 다시 가져온다.
    public func refresh() {
        isWanted = true
        guard loading == nil else { return }
        if truth == nil { isLoading = true }
        loading = Task { await load() }
    }

    /// 보는 화면이 없어도 낡았으면 한 번 가져온다.
    public func know() {
        if isStale { refresh() }
    }

    /// 다 가져올 때까지 기다린다(끌어내려 새로 고치기).
    public func reload() async {
        refresh()
        await loading?.value
    }

    /// 가진 것이 새것이 될 때까지 기다린다. 이미 새것이면 묻지 않는다.
    public func settle() async {
        if isStale, loading == nil { refresh() }
        await loading?.value
    }

    /// 다른 것을 묻는다(거르개가 바뀔 때). 보이던 것은 새것이 올 때까지 둔다.
    func ask(_ query: Query<Value>) {
        guard query.call != self.query.call else { return }
        self.query = query
        touch()
    }

    /// 달라졌다는 소식. 보는 사람이 있을 때만 가져온다.
    func touch() {
        isStale = true
        if watchers > 0 { refresh() }
    }

    private func load() async {
        while isWanted {
            (isWanted, isStale) = (false, false)
            asks += 1
            let (asked, turn) = (query.call, asks)
            let save = kept.flatMap { $0.call == asked ? $0.save : nil }
            var keep: (@Sendable (JSON) -> Void)?
            if let save { keep = { save($0) } }
            do throws(Fault) {
                let new = try await wire.ask(query, keep: keep)
                // 묻는 사이 또 달라졌으면 이 답은 옛것이다. 아직 보이는 것이 없을 때만 먼저 보인다
                if asked == query.call, !isWanted || truth == nil || isRecalled {
                    covers.removeAll { $0.until.map { $0 <= turn } ?? false }
                    put(new)
                }
            } catch {
                isStale = true
                if case .refused(status: 404, say: _) = error { save?(nil) }
                // 그 사이 다른 것을 물었으면 그것은 해 본다
                guard asked == query.call else { continue }
                if truth == nil || isRecalled { fault = error }
                isWanted = false
            }
        }
        if isLoading { isLoading = false }
        loading = nil
    }

    /// 본체가 준 새것.
    func put(_ new: Value) {
        let wasOld = isRecalled
        if wasOld { isRecalled = false }
        truth = new
        if fault != nil { fault = nil }
        draw(anew: wasOld)
    }

    // MARK: 먼저 보이기

    /// 본체의 답을 기다리지 않고 바꿔 보인다. 끝맺을 때까지는 새것이 와도 그 위에 덧씌운다.
    func cover(_ edit: @escaping (inout Value) -> Void) -> Cover {
        last += 1
        let id = last
        covers.append(Layer(id: id, edit: edit))
        draw()
        return { [weak self] keeps in self?.settle(id, keeps: keeps) }
    }

    private func settle(_ id: Int, keeps: Bool) {
        guard let i = covers.firstIndex(where: { $0.id == id }) else { return }
        if keeps {
            covers[i].until = asks + 1
            touch()
        } else {
            covers.remove(at: i)
            draw()
        }
    }

    /// `anew` 면 옛 모습과 똑같아도 다시 알린다. 옛 모습에서는 도는 일로 치지 않던 것이 이제 정말 도는 일이다.
    private func draw(anew: Bool = false) {
        guard var new = truth else { return }
        for cover in covers { cover.edit(&new) }
        guard anew || new != value else { return }
        value = new
        arrive(new)
    }
}

/// 달라졌다는 소식을, 그것을 보고 있는 선반에만 전한다.
final class Nudges {
    private struct Entry {
        weak var shelf: AnyObject?
        var call: Call
        var keys: Set<String>
        var touch: () -> Void
    }
    private var entries: [Entry] = []
    /// 막 만든 선반. 화면은 값을 먼저 읽고 조금 뒤에 붙는다. 그 사이 사라지면 화면은 없어진 것을 보고 있어 새 값이 와도 모른다.
    private var fresh: [ObjectIdentifier: AnyObject] = [:]
    private let cache: Cache

    init(_ cache: Cache) {
        self.cache = cache
    }

    /// 선반을 만들어 이어 둔다. `keys` 는 이 선반이 귀를 기울이는 본체의 칸.
    /// `keeps` 면 디스크에도 남겨 다음에 켤 때 첫 장면에 보인다.
    func shelf<T>(
        _ wire: Wire, _ query: Query<T>, on keys: Set<String>, keeps: Bool = false, arrive: @escaping (T) -> Void = { _ in },
        save: Shelf<T>.Save? = nil
    ) -> Shelf<T> {
        let shelf = Shelf(wire, query, cache: keeps ? cache : nil, arrive: arrive, save: save)
        entries.removeAll { $0.shelf == nil }
        entries.append(Entry(shelf: shelf, call: query.call, keys: keys, touch: { [weak shelf] in shelf?.touch() }))
        return shelf
    }

    /// 같은 것을 묻는 선반을 누가 들고 있으면 그것을 함께 쓴다. 화면이 그릴 때마다 불러도 다시 묻지 않는다.
    func shared<T>(_ wire: Wire, _ query: Query<T>, on keys: Set<String>) -> Shelf<T> {
        if let old: Shelf<T> = known(query.call) { return old }
        let new = shelf(wire, query, on: keys), key = ObjectIdentifier(new)
        fresh[key] = new
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(10))
            self?.fresh[key] = nil
        }
        return new
    }

    func known<T>(_ call: Call) -> Shelf<T>? {
        entries.lazy.filter { $0.call == call }.compactMap { $0.shelf as? Shelf<T> }.first
    }

    func touch(_ keys: Set<String>) {
        for entry in entries where !entry.keys.isDisjoint(with: keys) { entry.touch() }
    }

    /// 줄이 끊긴 사이의 소식은 놓쳤다. 모두 옛것일 수 있다.
    func touchAll() {
        for entry in entries { entry.touch() }
    }
}
