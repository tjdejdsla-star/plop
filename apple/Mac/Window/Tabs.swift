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
    @ObservationIgnored private var seeded: Set<String> = []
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

    /// 맨 뒤에 펴 두기만 한다. 보던 것은 그대로다.
    func add(_ ids: [Int]) { all += ids.filter { id in !all.contains { $0.id == id } }.map { Tab(id: $0) } }

    /// 처음 여는 프로젝트의 탭을 채운다. 한 프로젝트에 한 번만 하고, 채웠으면 참.
    /// ids 가 비었으면 이미 쓰던 프로젝트라 그대로 둔다. 방금 연 것(now)은 맨 뒤에 남는다.
    func seed(_ project: String, _ ids: [Int], before now: Int?) -> Bool {
        guard seeded.insert(project).inserted, !ids.isEmpty else { return false }
        let new = ids.filter { id in !all.contains { $0.id == id } }.map { Tab(id: $0) }
        all.insert(contentsOf: new, at: all.firstIndex { $0.id == now } ?? all.count)
        return true
    }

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
