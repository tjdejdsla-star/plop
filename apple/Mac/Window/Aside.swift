import PlopData
import PlopScreens
import SwiftUI

/// 오른쪽 살펴보기 칸이 보여 줄 것. 스레드마다 보던 갈래와 그 위에 연 것을 기억한다.
@Observable final class Aside {
    enum Part: String, CaseIterable, Identifiable {
        case preview, changes, files, terminal
        var id: Self { self }
    }

    struct Look: Equatable {
        var part = Part.preview
        /// 붙잡아 둔 결과. nil 이면 늘 마지막 것이다.
        var job: Int?
        /// 그 위에 연 것들.
        var stack: [Place] = []
        var terminal: String?
    }

    /// 스레드의 마지막 결과.
    struct Latest: Equatable {
        let thread: Int
        let job: Int
        let show: Show?
    }

    /// 스레드와 방의 옆에 펴 두나. 닫으면 다시 열 때까지 어느 스레드에서도 닫혀 있다.
    private(set) var isOn: Bool
    /// 좁은 창에서 하던 일을 덮고 있나.
    private(set) var isOver = false
    /// 지금 살펴보는 스레드의 것. 결과가 새로 오면 바뀐다.
    var latest: Latest?
    private var looks: [Int: Look] = [:]
    /// 방에서 살펴보려고 고른 스레드.
    private var picked: [String: Int] = [:]
    /// 스레드가 아닌 화면 옆에 연 것들.
    private var loose: [Place] = []

    init(isOn: Bool = true) { self.isOn = isOn }

    func look(_ thread: Int?) -> Look {
        guard let thread else { return Look(stack: loose) }
        return looks[thread] ?? Look()
    }

    func unfold(isTight: Bool) { if isTight { isOver = true } else { isOn = true } }
    func fold() { (isOn, isOver, loose) = (isOver && isOn, false, []) }

    /// 방에서 살펴볼 스레드. 고른 것이 없거나 사라졌으면 결과가 있는 첫 줄.
    func subject(in room: String, _ rows: [Bench]) -> Int? {
        if let id = picked[room], rows.contains(where: { $0.id == id }) { return id }
        return rows.first { $0.job != nil }?.id ?? rows.first?.id
    }

    func pick(_ thread: Int, in room: String) { (picked[room], loose) = (thread, []) }

    /// `isDeeper` 면 칸 안에서 더 들어간 것이라 뒤로 돌아올 수 있다. 바깥에서 부른 것은 앞의 것을 바꾼다.
    func open(_ place: Place, _ thread: Int?, isDeeper: Bool) {
        guard let thread else {
            if !isDeeper { loose = [] }
            if loose.last != place { loose.append(place) }
            return
        }
        var look = look(thread)
        if let part = part(for: place, thread) {
            look.part = part
            look.stack = []
            if case .terminal(let name) = place { look.terminal = name }
        } else {
            if !isDeeper { look.stack = [] }
            if look.stack.last != place { look.stack.append(place) }
        }
        looks[thread] = look
    }

    func pick(_ part: Part, _ thread: Int) {
        var look = look(thread)
        (look.part, look.stack, loose) = (part, [], [])
        looks[thread] = look
    }

    /// 마지막 것 말고 이 결과를 본다. nil 이면 다시 마지막 것을 따른다.
    func hold(_ job: Int?, _ thread: Int) {
        var look = look(thread)
        (look.job, look.stack, loose) = (job, [], [])
        looks[thread] = look
    }

    func back(_ thread: Int?) {
        if let thread { looks[thread]?.stack.removeLast() } else if !loose.isEmpty { loose.removeLast() }
    }

    /// 하던 일이 바뀌면 그 옆에 연 것도 치운다.
    func clear() { (loose, isOver) = ([], false) }

    /// 갈래에 이미 있는 것이면 위에 또 열지 않는다.
    private func part(for place: Place, _ thread: Int) -> Part? {
        switch place {
        case .changes(let job) where latest?.thread == thread && latest?.job == job: .changes
        case .folder("", in: "thread:\(thread)"): .files
        case .terminal: .terminal
        default: nil
        }
    }
}
