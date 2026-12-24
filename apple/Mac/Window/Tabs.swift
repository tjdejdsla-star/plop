import Foundation

/// 작업실에 열어 둔 스레드들. 고정한 것이 앞에 선다.
@Observable final class Tabs {
    struct Tab: Codable, Equatable, Identifiable {
        let id: Int
        var isPinned = false
    }

    private(set) var all: [Tab]
    /// 본 차례. 끝이 가장 나중에 본 것.
    @ObservationIgnored private var seen: [Int] = []
    private var closed: [Int] = []
    /// 고정하지 않은 탭은 이만큼까지. 넘으면 가장 오래 안 본 것부터 닫는다.
    static let most = 12

    init(_ all: [Tab] = []) { self.all = all }

    func open(_ id: Int) {
        seen.removeAll { $0 == id }
        seen.append(id)
        guard !all.contains(where: { $0.id == id }) else { return }
        all.append(Tab(id: id))
        let loose = all.filter { !$0.isPinned }.map(\.id)
        guard loose.count > Self.most else { return }
        let oldest = loose.min { (seen.lastIndex(of: $0) ?? -1) < (seen.lastIndex(of: $1) ?? -1) }
        all.removeAll { $0.id == oldest }
    }

    /// 보지는 않고 펴 두기만 한다.
    func add(_ ids: [Int]) { all += ids.filter { id in !all.contains { $0.id == id } }.map { Tab(id: $0) } }

    /// 닫고, 그 자리에 이어 볼 탭을 준다.
    @discardableResult func close(_ id: Int) -> Int? {
        guard let i = all.firstIndex(where: { $0.id == id }) else { return nil }
        all.remove(at: i)
        closed.append(id)
        return (all.indices.contains(i) ? all[i] : all.last)?.id
    }

    /// 고정한 것은 남긴다.
    func close(_ ids: [Int]) {
        for tab in all where ids.contains(tab.id) && !tab.isPinned { close(tab.id) }
    }

    /// 가장 나중에 본 탭.
    var last: Int? { seen.last { id in all.contains { $0.id == id } } ?? all.last?.id }

    var canReopen: Bool { !closed.isEmpty }
    /// 마지막에 닫은 것.
    func reopen() -> Int? { closed.popLast() }

    func pin(_ id: Int, _ on: Bool) {
        guard let i = all.firstIndex(where: { $0.id == id }) else { return }
        all.remove(at: i)
        all.insert(Tab(id: id, isPinned: on), at: pins)
    }

    /// 고정한 것과 아닌 것은 서로 넘어가지 못한다.
    func move(_ id: Int, to place: Int) {
        guard let i = all.firstIndex(where: { $0.id == id }) else { return }
        let tab = all.remove(at: i)
        let range = tab.isPinned ? 0...pins : pins...all.count
        all.insert(tab, at: min(max(place, range.lowerBound), range.upperBound))
    }

    private var pins: Int { all.count { $0.isPinned } }
}
