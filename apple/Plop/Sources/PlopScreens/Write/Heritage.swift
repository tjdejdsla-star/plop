import PlopData
import PlopStore

/// 말마다 따로 고르지 않았을 때 물려받는 권한. 여러 스레드에 나눠 맡기면 스레드마다 다를 수 있다.
struct Heritage: Equatable {
    let all: Set<Level>

    init(_ pen: Pen, _ plop: Plop, thread: Int?, project: String?) {
        let permission = plop.settings.permission.value
        let level = { (thread: Int?, engine: String?) in permission?.level(thread: thread, project: project, engine: engine) ?? .basic }
        all = pen.targets.isEmpty ? [level(pen.whole == nil ? thread : nil, pen.seat?.engine)] : Set(pen.targets.map { level($0.thread, $0.engine ?? pen.seat?.engine) })
    }

    /// 모두 같을 때의 단계.
    var one: Level? { all.count == 1 ? all.first : nil }
    var hasFull: Bool { all.contains(.full) }
    var title: String { one?.title ?? (hasFull ? say("Super 포함") : say("각 설정")) }
}

extension Pen {
    /// 이번 말이 따르는 권한과, 그것이 어디서 왔는지.
    func levelWords(_ base: Heritage) -> String { "\(level?.title ?? base.title) · \(level == nil ? say("기본값") : say("이번 요청만"))" }
    /// 무엇이든 하는 단계가 섞여 있나.
    func isFree(_ base: Heritage) -> Bool { level.map { $0 == .full } ?? base.hasFull }

    /// 보낼 곳을 따로 골랐으면 그 이름. 고르지 않았으면 nil.
    var aimWords: String? {
        if targets.count > 1 { return say("\(targets.count)개 스레드") }
        return targets.first?.name ?? whole.map { $0.isEmpty ? say("전체") : say("프로젝트 전체") }
    }
}
