#if os(iOS)
import Foundation
import Observation
import PlopData
import PlopDesign
import PlopStore

/// 프로젝트 하나와 그 안의 줄들. 아이폰의 목록이 이것을 그대로 그린다.
struct ProjectShelf: Identifiable {
    enum Line: Identifiable {
        case thread(Bench)
        /// 스레드가 없는 내 차례.
        case turn(Turn)
        case todo(Todo)

        var id: String {
            switch self {
            case .thread(let row): "thread:\(row.id)"
            case .turn(let turn): turn.id
            case .todo(let todo): "todo:\(todo.id)"
            }
        }

        var title: String {
            switch self {
            case .thread(let row): row.title
            case .turn(let turn): turn.title
            case .todo(let todo): todo.title
            }
        }

        var phase: Bench.Phase { if case .thread(let row) = self { row.phase } else { .mine } }
    }

    let name: String
    /// 어느 프로젝트에도 들지 않은 것들. 방이 없다.
    var isLoose = false
    var isPinned = false
    var lines: [Line]
    /// 이 프로젝트에서 만든 것의 수.
    var made = 0

    var id: String { isLoose ? "-" : name }
    var mine: Int { lines.count { $0.phase == .mine } }
    /// 이름 옆에 보일 상태. 가장 급한 것 하나.
    var phase: Bench.Phase { lines.map(\.phase).filter { $0 != .later }.min() ?? .done }

    static func all(_ projects: [Project], _ plop: Plop) -> [ProjectShelf] {
        let rooms = plop.threads.board.rooms
        let made = Dictionary(grouping: plop.work.outcomes.filter(\.isMade), by: \.project).mapValues(\.count)
        let shelves = projects.compactMap { project -> ProjectShelf? in
            let rows = rooms[project.name] ?? project.threads.map { Bench($0, in: project.name) }
            // plop 이 있을 법하다고만 본 것은 하는 중일 때만 보인다
            if project.isMaybe, !rows.contains(where: { $0.phase == .working }) { return nil }
            return ProjectShelf(name: project.name, isPinned: project.isPinned, lines: urgent(rows), made: made[project.name] ?? 0)
        }
        // 고정한 것, 하는 중인 것이 있는 것, 나머지 차례. 같은 자리에서는 본체가 준 차례 그대로다
        let order = { (shelf: ProjectShelf) in shelf.isPinned ? 0 : shelf.lines.contains { $0.phase == .working } ? 1 : 2 }
        let sorted = (0...2).flatMap { at in shelves.filter { order($0) == at } }
        let loose = loose(plop)
        return sorted + (loose.lines.isEmpty ? [] : [loose])
    }

    /// 몇 줄만 보이므로 고정한 것보다 급한 것이 먼저다.
    private static func urgent(_ rows: [Bench]) -> [Line] { Bench.Phase.allCases.flatMap { phase in rows.filter { $0.phase == phase }.map(Line.thread) } }

    private static func loose(_ plop: Plop) -> ProjectShelf {
        let rows = plop.threads.board.loose
        // 스레드가 이미 묻고 있는 것은 그 줄로 보인다
        let known = Set((plop.threads.bench.value ?? []).filter { $0.phase == .mine }.compactMap(\.job))
        let turns = plop.work.turns.filter { $0.thread == nil }.map(Line.turn)
        let todos = plop.work.todos.filter { todo in !todo.isDone && todo.job.map(known.contains) != true }.map(Line.todo)
        return ProjectShelf(name: say("그 밖의 일"), isLoose: true, lines: turns + todos + urgent(rows))
    }

    /// 이름이 맞으면 그 안의 줄은 모두, 아니면 맞는 줄만. 하나도 없으면 nil.
    func found(_ sift: Sift) -> ProjectShelf? {
        if sift.finds(Sift.Hay(name)) { return self }
        var shelf = self
        shelf.lines = lines.filter { sift.finds(Sift.Hay($0.title)) }
        return shelf.lines.isEmpty ? nil : shelf
    }
}

/// 펼쳐 둔 프로젝트. 앱을 다시 켜도 그대로다.
@Observable final class ProjectFold {
    private static let key = "projects.open"
    private(set) var open = Set(UserDefaults.standard.stringArray(forKey: ProjectFold.key) ?? []) {
        didSet { UserDefaults.standard.set(open.sorted(), forKey: Self.key) }
    }
    /// 다섯 줄 너머까지 본 프로젝트. 앱이 켜져 있는 동안만 안다.
    var whole: Set<String> = []

    func flip(_ id: String) {
        if open.remove(id) == nil { open.insert(id) }
    }

    func enter(_ id: String) { if !open.contains(id) { open.insert(id) } }

    func rename(_ old: String, to new: String) {
        if open.remove(old) != nil { open.insert(new) }
        if whole.remove(old) != nil { whole.insert(new) }
    }
}
#endif
