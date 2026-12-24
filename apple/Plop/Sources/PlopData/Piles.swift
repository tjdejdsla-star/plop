import Foundation

/// 작업실을 늘어놓는 법: 무엇끼리 묶고, 어느 차례로, 무엇만.
public extension Bench {
    enum Group: String, Sendable, Hashable, CaseIterable {
        case none, project, phase, day

        public var name: String {
            switch self {
            case .none: say("묶지 않기")
            case .project: say("프로젝트별")
            case .phase: say("상태별")
            case .day: say("날짜별")
            }
        }
    }

    enum Order: String, Sendable, Hashable, CaseIterable {
        case urgent, recent, title

        public var name: String {
            switch self {
            case .urgent: say("급한 것부터")
            case .recent: say("새것부터")
            case .title: say("이름 차례")
            }
        }
    }

    /// 이것만 보기.
    enum Filter: String, Sendable, Hashable, CaseIterable {
        case all, mine, working, fresh, later, pinned

        public var name: String {
            switch self {
            case .all: say("전체")
            case .mine: say("내 차례")
            case .working: say("하는 중")
            case .fresh: say("새 결과")
            case .later: say("나중에")
            case .pinned: say("고정")
            }
        }

        public func takes(_ row: Bench) -> Bool { self == .pinned ? row.isPinned : takes(row.phase) }

        public func takes(_ phase: Bench.Phase) -> Bool {
            switch self {
            case .all: true
            case .mine: phase == .mine
            case .working: phase == .working || phase == .waiting
            case .fresh: phase == .fresh
            case .later: phase == .later
            case .pinned: false
            }
        }
    }

    /// 날짜로 묶을 때의 칸.
    enum Span: Int, Sendable, Hashable, CaseIterable {
        case today, yesterday, week, month, before

        public var name: String {
            switch self {
            case .today: say("오늘")
            case .yesterday: say("어제")
            case .week: say("이번 주")
            case .month: say("이번 달")
            case .before: say("그 전")
            }
        }
    }

    /// 묶음 하나.
    struct Pile: Sendable, Equatable, Identifiable {
        public enum Kind: Sendable, Hashable {
            case pinned, rest, later
            case project(String?)
            case phase(Phase)
            case span(Span)
        }

        public let id: Kind
        /// 비어 있으면 머리 없이 보인다.
        public var name: String
        public var rows: [Bench]

        public init(_ id: Kind, _ name: String, _ rows: [Bench]) {
            self.id = id
            self.name = name
            self.rows = rows
        }

        /// 접었는지 기억할 때 쓰는 이름.
        public var key: String {
            switch id {
            case .pinned: "pinned"
            case .rest: "rest"
            case .later: "later"
            case .project(let name): "project/" + (name ?? "")
            case .phase(let phase): "phase/\(phase.rawValue)"
            case .span(let span): "span/\(span.rawValue)"
            }
        }
    }

    /// 고정한 것은 어떻게 묶든 맨 위에 따로 모은다. 묶음의 차례는 그 안의 첫 줄을 따른다.
    static func piles(_ rows: [Bench], by group: Group, order: Order = .urgent, now: Date = .now) -> [Pile] {
        let rows = sorted(rows, by: order)
        let pinned = rows.filter(\.isPinned)
        let rest = rows.filter { !$0.isPinned }
        let top = pinned.isEmpty ? [] : [Pile(.pinned, say("고정"), pinned)]
        let below: [Pile] =
            switch group {
            case .none: loose(rest, isAlone: pinned.isEmpty)
            case .project: projects(rest, order)
            case .phase: Phase.allCases.map { phase in Pile(.phase(phase), phase.name, rest.filter { $0.phase == phase }) }
            case .day: spans(rest, now)
            }
        return top + below.filter { !$0.rows.isEmpty }
    }

    private static func loose(_ rows: [Bench], isAlone: Bool) -> [Pile] {
        let later = rows.filter { $0.phase == .later }
        let now = rows.filter { $0.phase != .later }
        // 나중에 볼 것뿐이면(그것만 보기) 머리를 또 달지 않는다
        guard !now.isEmpty, !later.isEmpty else { return [Pile(.rest, isAlone ? "" : say("그 밖"), rows)] }
        return [Pile(.rest, isAlone ? "" : say("그 밖"), now), Pile(.later, say("나중에"), later)]
    }

    private static func projects(_ rows: [Bench], _ order: Order) -> [Pile] {
        var names: [String?] = []
        var by: [String?: [Bench]] = [:]
        for row in rows {
            if by[row.project] == nil { names.append(row.project) }
            by[row.project, default: []].append(row)
        }
        var named = names.compactMap(\.self)
        if order == .title { named.sort { $0.localizedStandardCompare($1) == .orderedAscending } }
        // 프로젝트가 없는 것은 늘 맨 아래
        return named.map { Pile(.project($0), $0, by[$0] ?? []) } + [Pile(.project(nil), say("프로젝트 없음"), by[nil] ?? [])]
    }

    private static func spans(_ rows: [Bench], _ now: Date) -> [Pile] {
        let calendar = Calendar.current
        let today = calendar.startOfDay(for: now)
        let starts: [(Span, Date)] = [
            (.today, today),
            (.yesterday, calendar.date(byAdding: .day, value: -1, to: today) ?? today),
            (.week, calendar.dateInterval(of: .weekOfYear, for: now)?.start ?? today),
            (.month, calendar.dateInterval(of: .month, for: now)?.start ?? today),
        ]
        let by = Dictionary(grouping: rows) { row in
            let at = row.updated ?? .distantPast
            return starts.first { $0.1 <= at }?.0 ?? .before
        }
        return Span.allCases.map { Pile(.span($0), $0.name, by[$0] ?? []) }
    }

    private static func sorted(_ rows: [Bench], by order: Order) -> [Bench] {
        switch order {
        case .urgent: rows.sorted { $0.phase == $1.phase ? isNewer($0, $1) : $0.phase < $1.phase }
        case .recent: rows.sorted(by: isNewer)
        case .title:
            rows.sorted { a, b in
                let order = a.title.localizedStandardCompare(b.title)
                return order == .orderedSame ? isNewer(a, b) : order == .orderedAscending
            }
        }
    }

    /// 때가 같으면 번호로 정해서 줄이 저 혼자 뒤바뀌지 않는다.
    private static func isNewer(_ a: Bench, _ b: Bench) -> Bool {
        let (old, new) = (a.updated ?? .distantPast, b.updated ?? .distantPast)
        return old == new ? a.id > b.id : old > new
    }
}
