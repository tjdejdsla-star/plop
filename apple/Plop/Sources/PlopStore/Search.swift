import Foundation
import Observation
import PlopData

/// 찾기. 이미 들고 있는 것(스레드, 프로젝트, 메모, 자동화)은 치는 대로 바로 보이고, 본체에 물어야 하는 것은 잠깐 멈추면 뒤에 잇는다.
@Observable public final class Search {
    /// 치는 대로 바로 나온 것.
    public struct Near: Equatable {
        public var threads: [Bench] = []
        public var projects: [Project] = []
        public var memos: [Memo] = []
        public var bookings: [Booking] = []
        public var addons: [Addon] = []

        public init() {}

        public var isEmpty: Bool { threads.isEmpty && projects.isEmpty && memos.isEmpty && bookings.isEmpty && addons.isEmpty }
    }

    public var text = "" {
        didSet {
            guard text != oldValue else { return }
            // 말을 지우면 고르는 줄도 사라진다. 고른 채로 두면 다음에 찾을 때 까닭 없이 덜 나온다
            if text.isEmpty { place = nil }
            look()
        }
    }
    /// 한 군데에서만 찾을 때.
    public var place: Found.Kind? { didSet { if place != oldValue { look() } } }
    public private(set) var near = Near()
    /// 결과, 나눈 대화, 파일.
    public private(set) var results: [Found] = []
    /// 다른 앱(Claude, Codex)에서 하던 대화.
    public private(set) var outside: [Outside] = []
    public private(set) var line: String?
    public private(set) var isLooking = false
    /// 최근에 찾은 말. 새것이 앞에 온다.
    public private(set) var recent: [String]

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let lists: Lists
    @ObservationIgnored private let kept: UserDefaults
    @ObservationIgnored private var task: Task<Void, Never>?
    @ObservationIgnored private var bookings: [Booking] = []
    @ObservationIgnored private var piles = Piles()

    /// 찾아볼 목록들. 지금 가진 것을 찾는 바로 그때 읽는다.
    struct Lists {
        var threads: () -> [Bench]
        var projects: () -> [Project]
        var memos: () -> [Memo]
        var addons: () -> [Addon]
    }

    private static let key = "search.recent"

    init(_ wire: Wire, _ lists: Lists, kept: UserDefaults = .standard) {
        self.wire = wire
        self.lists = lists
        self.kept = kept
        recent = kept.stringArray(forKey: Self.key) ?? []
    }

    func take(_ bookings: [Booking]) { self.bookings = bookings }

    // MARK: 최근 찾은 말

    /// 찾은 것을 눌렀을 때. 치다 만 말은 남기지 않는다.
    public func keep() {
        let said = Self.trim(text)
        guard said.count > 1 else { return }
        recent = Array(([said] + recent.filter { $0 != said }).prefix(8))
        kept.set(recent, forKey: Self.key)
    }

    public func forget() {
        recent = []
        kept.removeObject(forKey: Self.key)
    }

    // MARK: 찾기

    private static func trim(_ text: String) -> String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// 목록이 늦게 왔거나 바뀌었을 때. 친 말은 그대로 두고 바로 나오는 것만 다시 찾는다.
    public func renew() {
        let new = Sift(Self.trim(text)).map(sift) ?? Near()
        if near != new { near = new }
    }

    private func look() {
        task?.cancel()
        let said = Self.trim(text)
        renew()
        guard !said.isEmpty else {
            results = []
            outside = []
            line = nil
            isLooking = false
            return
        }
        isLooking = true
        task = Task {
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            await ask(said)
        }
    }

    private func ask(_ said: String) async {
        let kinds = place.map { [$0] } ?? [.plop, .file]
        async let first = try? wire.ask(API.find(said, in: kinds.first, limit: 24))
        async let second = kinds.count > 1 ? try? wire.ask(API.find(said, in: kinds[1], limit: 24)) : nil
        let found = await [first, second].compactMap(\.self)
        // 더 쓴 뒤에 온 옛 답은 버린다
        guard !Task.isCancelled else { return }
        let known = Set(near.memos.map(\.id))
        results = found.flatMap(\.items).filter { item in item.memo.map { !known.contains($0) } ?? true }
        line = found.lazy.compactMap(\.line).first
        isLooking = false
        // 다른 앱의 대화는 파일을 뒤져야 해서 늦다. 앞의 것을 기다리게 하지 않는다
        let others = (try? await wire.ask(API.outside(said))) ?? []
        if !Task.isCancelled, outside != others { outside = others }
    }

    /// 요즘 다른 앱에서 하던 대화.
    public func others() async -> [Outside] { (try? await wire.ask(API.outside(""))) ?? [] }

    // MARK: 바로 나오는 것

    /// 글쇠로 풀어 둔 목록. 목록이 그대로면 다시 풀지 않는다.
    private struct Piles {
        var threads = Pile<Bench>()
        var projects = Pile<Project>()
        var memos = Pile<Memo>()
        var bookings = Pile<Booking>()
        var addons = Pile<Addon>()
    }

    private struct Pile<Row: Equatable> {
        private var rows: [Row] = []
        private var hays: [Sift.Hay] = []

        mutating func fill(_ new: [Row], _ hay: (Row) -> Sift.Hay) {
            guard rows != new else { return }
            rows = new
            hays = new.map(hay)
        }

        /// 그 말로 시작하는 것부터. 나머지는 목록의 차례 그대로.
        func find(_ sift: Sift) -> [Row] {
            var (first, rest) = ([Row](), [Row]())
            for (row, hay) in zip(rows, hays) where sift.finds(hay) {
                if sift.leads(hay) { first.append(row) } else { rest.append(row) }
            }
            return first + rest
        }
    }

    /// 찾을 것을 미리 풀어 둔다. 첫 글자를 칠 때 멈칫하지 않게 찾기를 열 때 부른다.
    public func warm() {
        piles.threads.fill(lists.threads()) { Sift.Hay($0.title, $0.project, $0.line) }
        piles.projects.fill(lists.projects()) { Sift.Hay($0.name, $0.about) }
        piles.memos.fill(lists.memos()) { Sift.Hay($0.title, $0.note) }
        piles.bookings.fill(bookings) { Sift.Hay($0.title) }
        piles.addons.fill(lists.addons()) { Sift.Hay($0.name, $0.about) }
    }

    private func sift(_ sift: Sift) -> Near {
        warm()
        var near = Near()
        near.projects = piles.projects.find(sift)
        // 프로젝트의 이름으로 맞았으면 그 줄 하나로 충분하다. 안의 스레드를 다시 늘어놓지 않는다
        let named = Set(near.projects.map(\.name))
        near.threads = piles.threads.find(sift).filter { row in
            row.project.map(named.contains) != true || sift.finds(Sift.Hay(row.title, row.line))
        }
        near.memos = piles.memos.find(sift)
        near.bookings = piles.bookings.find(sift)
        near.addons = piles.addons.find(sift)
        return near
    }
}
