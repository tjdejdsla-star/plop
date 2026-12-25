import Foundation
import Observation
import PlopData

/// 작업실을 보는 법과, 그대로 늘어놓은 줄들.
/// 묶음·차례·접은 것은 이 기기에 남기고, 거르기와 찾는 말은 앱을 닫으면 잊는다.
@Observable public final class Board {
    public private(set) var piles: [Bench.Pile] = []
    /// 거르개마다 몇 줄인지.
    public private(set) var counts: [Bench.Filter: Int] = [:]
    /// 그 가운데 지금 찾는 것(word, room)에 맞는 줄만 센 것. 거르개 옆의 숫자다.
    public private(set) var tally: [Bench.Filter: Int] = [:]
    public private(set) var folded: Set<String>
    /// 프로젝트마다의 줄. 프로젝트 방이 이것을 그대로 그린다. 프로젝트가 없는 줄은 빈 이름에 모인다.
    public private(set) var rooms: [String: [Bench]] = [:]
    /// 번호로 찾는 줄. 소식에는 없는 맡은 AI 와 프로젝트를 여기서 본다.
    public private(set) var known: [Int: Bench] = [:]
    /// 프로젝트가 없는 줄.
    public private(set) var loose: [Bench] = []
    /// 같은 프로젝트에 같은 이름이 또 있는 줄. 이름만으로는 가릴 수 없어 때를 함께 보인다.
    public private(set) var twins: Set<Int> = []

    public var group: Bench.Group { didSet { if group != oldValue { changed(Self.groupKey, group.rawValue) } } }
    public var order: Bench.Order { didSet { if order != oldValue { changed(Self.orderKey, order.rawValue) } } }
    public var filter = Bench.Filter.all { didSet { if filter != oldValue { lay() } } }
    public var word = "" { didSet { if word != oldValue { lay() } } }
    /// 이 프로젝트의 것만 보기.
    public var room: String? { didSet { if room != oldValue { lay() } } }
    /// 보일 프로젝트의 이름들. 본체는 최근 것부터 몇십 개만 주므로, 거기에 없어도 스레드가 있으면 뒤에 잇는다.
    public func names(_ cards: [Project]) -> [String] {
        let known = cards.map(\.name), have = Set(known)
        return known + rooms.keys.filter { !$0.isEmpty && !have.contains($0) }.sorted()
    }

    /// 그 프로젝트의 줄. 이름이 없으면 모든 줄.
    public func rows(in room: String) -> [Bench] { room.isEmpty ? known.values.sorted(by: Bench.before) : rooms[room] ?? [] }

    /// 찾는 말과 거르개에 맞는 줄이 프로젝트마다 몇인지. 이름 차례로 여덟까지, 고른 것은 늘 든다.
    public private(set) var shares: [Share] = []

    public struct Share: Identifiable, Equatable {
        public let id: String
        public let all: Int
        public let mine: Int
        public let working: Int
    }
    /// 목록 곁에 미리 보이는 줄. 아직 고르지 않았으면 맨 위의 것이다.
    public var peek: Int?
    /// 접히지 않고 보이는 줄을 차례대로.
    public var open: [Bench] { piles.filter { !isFolded($0) }.flatMap(\.rows) }
    /// 스레드를 찾는 칸에 커서를 두어 달라는 부탁. 칸이 받으면 꺼진다.
    public var wantsFind = false

    /// Mac 의 프로젝트 나무에 보일 줄. 고른 상태(only)와 찾는 말(sought)로 거른다.
    public private(set) var tree: [String: [Bench]] = [:]
    public var only: Bench.Phase? { didSet { if only != oldValue { layTree() } } }
    public var sought = "" { didSet { if sought != oldValue { layTree() } } }

    @ObservationIgnored private var rows: [Bench] = []
    @ObservationIgnored private var hays: [Int: Sift.Hay] = [:]
    /// 도는 일이 지금 하는 것.
    @ObservationIgnored private var nows: [Int: String] = [:]
    @ObservationIgnored private let kept: UserDefaults

    private static let groupKey = "bench.group", orderKey = "bench.order", foldKey = "bench.folded"

    /// 처음에 묶는 법. 아이폰은 상태마다 머리를 달고, Mac 은 좁은 칸이라 한 줄로 잇는다.
    #if os(iOS)
    public static let usual = Bench.Group.phase
    #else
    public static let usual = Bench.Group.none
    #endif

    init(_ kept: UserDefaults = .standard) {
        self.kept = kept
        group = kept.string(forKey: Self.groupKey).flatMap(Bench.Group.init) ?? Self.usual
        order = kept.string(forKey: Self.orderKey).flatMap(Bench.Order.init) ?? .urgent
        folded = Set(kept.stringArray(forKey: Self.foldKey) ?? [])
    }

    /// 아무것도 거르지 않았나. 거른 채로 비었으면 "없어요"가 아니라 "모두 보기"를 권한다.
    public var isWhole: Bool { filter == .all && word.isEmpty && room == nil }

    public func showAll() {
        filter = .all
        word = ""
        room = nil
    }

    // MARK: 줄

    func take(_ rows: [Bench]) {
        self.rows = rows
        hays = [:]
        known = Dictionary(rows.map { ($0.id, $0) }) { first, _ in first }
        gather()
        lay()
    }

    func take(running: [Chat]) {
        let new = Dictionary(running.compactMap { chat in chat.now.map { (chat.id, $0) } }) { first, _ in first }
        guard nows != new else { return }
        nows = new
        gather()
        lay()
    }

    /// 날이 바뀌면 "오늘"이 "어제"가 된다.
    func turnDay() { if group == .day { lay() } }

    private func changed(_ key: String, _ value: String) {
        kept.set(value, forKey: key)
        lay()
    }

    private func gather() {
        var (rooms, seen) = ([String: [Bench]](), [String: [Int]]())
        for row in rows {
            rooms[row.project ?? "", default: []].append(told(row))
            seen["\(row.project ?? "")\n\(row.title)", default: []].append(row.id)
        }
        rooms = rooms.mapValues { $0.sorted(by: Bench.before) }
        if self.rooms != rooms { self.rooms = rooms }
        let loose = rows.filter { $0.project == nil }.map(told).sorted(by: Bench.before)
        if self.loose != loose { self.loose = loose }
        let twins = Set(seen.values.filter { $0.count > 1 }.joined())
        if self.twins != twins { self.twins = twins }
        layTree()
    }

    private func layTree() {
        let sift = Sift(sought)
        let new = only == nil && sift == nil ? rooms : rooms.mapValues { rows in
            rows.filter { row in (only.map { $0 == row.phase } ?? true) && (sift?.finds(hay(row)) ?? true) }
        }
        if tree != new { tree = new }
    }

    private func lay() {
        let all = nows.isEmpty ? rows : rows.map(told)
        let hits = found(all)
        let near = room == nil ? hits : hits.filter { $0.project == room }
        let (counts, tally) = (count(all), count(near))
        if self.counts != counts { self.counts = counts }
        if self.tally != tally { self.tally = tally }
        let shares = share(filter == .all ? hits : hits.filter(filter.takes))
        if self.shares != shares { self.shares = shares }
        let shown = filter == .all ? near : near.filter(filter.takes)
        let piles = Bench.piles(shown, by: group, order: order)
        if self.piles != piles { self.piles = piles }
    }

    private func count(_ rows: [Bench]) -> [Bench.Filter: Int] {
        Dictionary(uniqueKeysWithValues: Bench.Filter.allCases.map { filter in (filter, rows.count(where: filter.takes)) })
    }

    private func share(_ rows: [Bench]) -> [Share] {
        let rooms = Dictionary(grouping: rows.filter { $0.project != nil }) { $0.project ?? "" }
        var names = Array(rooms.keys.sorted().prefix(8))
        if let room, !names.contains(room) { names = [room] + names.prefix(7) }
        return names.map { name in
            let rows = rooms[name] ?? []
            return Share(id: name, all: rows.count, mine: rows.count { $0.phase == .mine }, working: rows.count { $0.phase == .working })
        }
    }

    /// 목록의 답에는 도는 일의 말이 비어 있다. 소식으로 온 것을 얹는다.
    private func told(_ row: Bench) -> Bench {
        guard row.line == nil, let now = nows[row.id] else { return row }
        var row = row
        row.line = now
        return row
    }

    private func found(_ rows: [Bench]) -> [Bench] {
        guard let sift = Sift(word) else { return rows }
        return rows.filter { sift.finds(hay($0)) }
    }

    private func hay(_ row: Bench) -> Sift.Hay {
        let hay = hays[row.id] ?? Sift.Hay(row.title, row.project, row.line, row.worker?.ai.name)
        hays[row.id] = hay
        return hay
    }

    // MARK: 접기와 오가기

    /// 찾는 동안에는 접어 둔 것도 펴서 보인다.
    public func isFolded(_ pile: Bench.Pile) -> Bool { word.isEmpty && folded.contains(pile.key) }

    public func fold(_ pile: Bench.Pile) {
        if folded.remove(pile.key) == nil { folded.insert(pile.key) }
        keepFolds()
    }

    public func foldAll(_ on: Bool) {
        folded = folded.filter { $0.hasPrefix(Self.shut) }.union(on ? piles.map(\.key) : [])
        keepFolds()
    }

    /// 나무에서 그 프로젝트를 접어 두었나. 찾는 동안에는 펴서 보인다.
    public func isShut(_ room: String) -> Bool { sought.isEmpty && folded.contains(Self.shut + room) }

    public func shut(_ room: String, _ on: Bool) {
        if on { folded.insert(Self.shut + room) } else { folded.remove(Self.shut + room) }
        keepFolds()
    }

    private static let shut = "room."

    private func keepFolds() { kept.set(folded.sorted(), forKey: Self.foldKey) }

    /// 보이는 차례로 그다음 줄. 접힌 것은 건너뛰고, 끝에서는 처음으로 돌아온다.
    public func step(from id: Int?, by step: Int = 1) -> Int? {
        let ids = open.map(\.id)
        guard !ids.isEmpty else { return nil }
        guard let now = id.flatMap(ids.firstIndex) else { return step > 0 ? ids.first : ids.last }
        return ids[(now + step % ids.count + ids.count) % ids.count]
    }
}
