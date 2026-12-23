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
        /// 내가 고른 갈래. nil 이면 볼 것이 있을 때만 스스로 열린다.
        var part: Part?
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

    /// 볼 것이 생기면 스스로 열리나. 닫으면 꺼지고 다시 열면 켜진다.
    var isOn: Bool
    /// 지금 보고 있는 스레드의 것. 결과가 새로 오면 바뀐다.
    var latest: Latest?
    private var looks: [Int: Look] = [:]
    /// 스레드가 아닌 화면 옆에 연 것들.
    private var loose: [Place] = []

    init(isOn: Bool = true) { self.isOn = isOn }

    func look(_ thread: Int?) -> Look {
        guard let thread else { return Look(stack: loose) }
        return looks[thread] ?? Look()
    }

    /// 그 스레드에서 지금 보일 갈래. 고른 것이 없으면 볼 것이 있을 때의 미리보기.
    func part(_ thread: Int?, isWide: Bool) -> Part? {
        guard let thread else { return nil }
        if let part = look(thread).part { return part }
        return isOn && isWide && latest?.thread == thread && latest?.show != nil ? .preview : nil
    }

    func isShown(_ thread: Int?, isWide: Bool) -> Bool { part(thread, isWide: isWide) != nil || !look(thread).stack.isEmpty }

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
        (look.part, look.stack) = (part, [])
        looks[thread] = look
        isOn = true
    }

    func back(_ thread: Int?) {
        if let thread { looks[thread]?.stack.removeLast() } else if !loose.isEmpty { loose.removeLast() }
    }

    /// 닫아 두면 볼 것이 생겨도 스스로 열리지 않는다.
    func close(_ thread: Int?) {
        guard let thread else { return loose = [] }
        looks[thread] = Look(terminal: look(thread).terminal)
        isOn = false
    }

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
