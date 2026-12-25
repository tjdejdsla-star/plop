import PlopData
import PlopDesign
import SwiftUI

/// 아이폰 첫 화면의 줄들: 맡긴 일이 온 차례 그대로. 다섯부터는 같은 프로젝트의 일을 한 줄로 묶는다.
struct HomeJobs: Equatable {
    struct Line: Identifiable, Equatable {
        let id: Int
        let title: String
        let sub: String
        let ai: AI?
        let mark: PlopDesign.Mark
        /// 얼마나 했는지(0~1). 하는 중이 아니거나 걸음을 아직 짜는 중이면 없다.
        let part: Double?
        /// 아직 시작하지 않았다.
        let isIdle: Bool
        let hasStopped: Bool
        fileprivate let project: String?
    }

    struct Pile: Identifiable, Equatable {
        /// 물방울에서 나온 방울이 이 번호로도 앉는다. 일의 번호와 겹치지 않게 음수다.
        let id: Int
        let name: String
        /// 프로젝트 없이 맡긴 일들이면 nil.
        let project: String?
        let lines: [Line]
        let running: Int
    }

    enum Entry: Equatable { case line(Line), pile(Pile) }

    /// 화면에 놓이는 한 줄. 펼친 묶음의 안쪽 줄까지 한 겹으로 편 것이다.
    enum Row: Identifiable, Equatable {
        case line(Line), inside(Line), pile(Pile)
        /// 아직 나오지 않은 줄이 있다.
        case more(Pile, left: Int)
        /// 여기서는 더 펼치지 않는다. 나머지는 프로젝트에서 본다.
        case all(Pile, left: Int)

        var id: Int {
            switch self {
            case .line(let line), .inside(let line): line.id
            case .pile(let pile): pile.id
            case .more(let pile, _), .all(let pile, _): pile.id - 1_000_000_000
            }
        }

        /// 줄 하나가 일 하나면 그 번호.
        var job: Int? {
            switch self {
            case .line(let line), .inside(let line): line.id
            case .pile, .more, .all: nil
            }
        }

        var isJob: Bool {
            switch self {
            case .line, .inside, .pile: true
            case .more, .all: false
            }
        }
    }

    let entries: [Entry]
    /// 목록에 있는 일 모두.
    let all: Set<Int>
    let isRunning: Bool

    init(_ jobs: [Job], isPaused: Bool) {
        let lines = jobs.filter { $0.phase != .done && $0.phase != .canceled }.map { Line($0, isPaused: isPaused) }
        entries = lines.count < 5 ? lines.map(Entry.line) : Self.piled(lines)
        all = Set(lines.map(\.id))
        isRunning = lines.contains { $0.mark == .running }
    }

    /// 내 차례와 멈춘 일은 내가 봐야 하므로 묶지 않는다.
    private static func piled(_ lines: [Line]) -> [Entry] {
        let same = Dictionary(grouping: lines.filter { $0.mark != .turn }) { $0.project }
        return lines.compactMap { line in
            guard line.mark != .turn, let inside = same[line.project], inside.count > 1 else { return .line(line) }
            guard inside.first?.id == line.id else { return nil }
            let name = line.project ?? say("그 밖의 일")
            return .pile(Pile(id: -1 - abs(name.hashValue % 1_000_000_000), name: name, project: line.project, lines: inside, running: inside.count { $0.mark == .running }))
        }
    }

    /// 이 일들이 지금 놓인 줄. 묶음 안에 접혀 있으면 묶음의 줄이다.
    func seats(of jobs: Set<Int>, _ open: HomePiles.Open?) -> Set<Int> {
        guard !jobs.isEmpty else { return [] }
        let rows = rows(open), shown = Set(rows.compactMap(\.job))
        return Set(rows.compactMap { row in
            switch row {
            case .line(let line), .inside(let line): jobs.contains(line.id) ? line.id : nil
            case .pile(let pile): pile.lines.contains { jobs.contains($0.id) && !shown.contains($0.id) } ? pile.id : nil
            case .more, .all: nil
            }
        })
    }

    func rows(_ open: HomePiles.Open?) -> [Row] {
        entries.flatMap { entry -> [Row] in
            switch entry {
            case .line(let line): return [.line(line)]
            case .pile(let pile):
                guard let open, open.pile == pile.id else { return [.pile(pile)] }
                let left = pile.lines.count - open.shown
                let rest: [Row] = open.shown == 0 || left <= 0 ? [] : [open.shown < HomePiles.most ? .more(pile, left: left) : .all(pile, left: left)]
                return [.pile(pile)] + pile.lines.prefix(open.shown).map(Row.inside) + rest
            }
        }
    }
}

private extension HomeJobs.Line {
    init(_ job: Job, isPaused: Bool) {
        id = job.id
        title = job.title
        project = job.project
        ai = job.worker?.ai
        let now = job.steps.first { $0.state == .now }
        var part: Double?, isIdle = false, hasStopped = false
        switch job.phase {
        case .asking: (sub, mark) = (say("내 차례"), .turn)
        case .failed: (sub, mark, hasStopped) = (say("멈췄어요"), .turn, true)
        case .waiting(let why):
            let when = isPaused ? say("멈춤이 풀리면 시작") : why ?? say("앞의 일이 끝나면 시작")
            (sub, mark, isIdle) = (job.project.map { "\($0) · \(when)" } ?? when, .waiting, true)
        case .sorting: (sub, mark) = (say("준비하는 중"), .running)
        case .working(let doing):
            (sub, mark) = (now?.title ?? doing ?? job.project ?? say("알아듣는 중"), .running)
            // 함께 도는 걸음은 하나마다 반 칸으로 친다
            let done = job.steps.count { $0.state == .done }, moving = job.steps.count { $0.state == .now }
            if !job.steps.isEmpty { part = min(1, (Double(done) + Double(moving) / 2) / Double(job.steps.count)) }
        case .done, .canceled: (sub, mark) = ("", .none)
        }
        (self.part, self.isIdle, self.hasStopped) = (part, isIdle, hasStopped)
    }
}

/// 펼친 묶음. 한 번에 하나만 펼치고, 줄은 몇 개씩 하나하나 흘러나온다.
@Observable final class HomePiles {
    struct Open: Equatable {
        let pile: Int
        var shown: Int
    }

    private(set) var open: Open?
    /// 접히기 직전이라 안쪽 줄이 옅어지는 중.
    private(set) var isFading = false
    /// 줄이 나오거나 들어가는 중. 그동안 "더 보기"는 비켜 있다.
    private(set) var isPouring = false
    @ObservationIgnored private var run: Task<Void, Never>?

    /// 한 번에 나오는 줄 수와, 여기서 펼치는 가장 많은 줄 수.
    static let step = 4, most = 12
    static let spring = Animation.spring(response: 0.36, dampingFraction: 0.94)

    func press(_ pile: HomeJobs.Pile) {
        let opens = open?.pile != pile.id || isFading
        run?.cancel()
        run = Task {
            if open != nil { await fold() }
            if opens, !Task.isCancelled { await pour(pile) }
        }
    }

    func more(_ pile: HomeJobs.Pile) {
        run?.cancel()
        run = Task { await pour(pile) }
    }

    private func pour(_ pile: HomeJobs.Pile) async {
        let from = open?.pile == pile.id ? open?.shown ?? 0 : 0, goal = min(pile.lines.count, Self.most, from + Self.step)
        isPouring = true
        for shown in from..<max(from, goal) {
            withAnimation(Self.spring) { open = Open(pile: pile.id, shown: shown + 1) }
            try? await Task.sleep(for: .milliseconds(90))
            if Task.isCancelled { return }
        }
        try? await Task.sleep(for: .milliseconds(120))
        if !Task.isCancelled { withAnimation(.easeOut(duration: 0.2)) { isPouring = false } }
    }

    private func fold() async {
        withAnimation(.easeOut(duration: 0.09)) { isFading = true }
        try? await Task.sleep(for: .milliseconds(90))
        withAnimation(Self.spring) { open = nil }
        (isFading, isPouring) = (false, false)
    }
}
