import Foundation

/// 일이 앉은 줄들. 맡으면 방울이 하나씩 가서 앉고, 끝나면 돌아온다.
nonisolated extension Mind {
    struct Rows: Sendable {
        /// 화면이 알려 준 줄의 자리.
        var places: [Int: Point] = [:]
        fileprivate(set) var wanted: Set<Int> = []
        /// 방울이 앉아 있는 줄. 그 방울은 줄이 그린다.
        fileprivate(set) var seated: Set<Int> = []
        fileprivate var coming: [Int] = [], since = 0.0
        fileprivate var splitting: [Int] = [], going: [Int] = []
        /// 줄이 제 방울을 그릴 때까지 겹쳐 두는 방울.
        fileprivate var leftovers: [Int] = [], leftAt = 0.0

        var isStill: Bool { coming.isEmpty && splitting.isEmpty }

        mutating func settle() {
            seated = wanted
            coming.removeAll()
            splitting.removeAll()
            going.removeAll()
        }
    }

    /// 지금 놓인 줄들. new 에는 방울을 보내고 done 의 방울은 돌아온다. 따로 말하지 않으면 새로 생긴 줄과 빠진 줄이 모두 그렇다.
    mutating func working(_ ids: [Int], new: Set<Int>? = nil, done: Set<Int>? = nil) {
        let all = Set(ids), old = rows.wanted, new = ids.filter { new?.contains($0) ?? !old.contains($0) }, done = done ?? old.subtracting(all)
        rows.wanted = all
        guard isHere else { rows.settle(); return }
        if rows.coming.isEmpty { rows.since = time }
        rows.coming.append(contentsOf: new.filter { !rows.coming.contains($0) })
        rows.coming.removeAll { !all.contains($0) }
        rows.going.append(contentsOf: done.filter(rows.seated.contains).sorted())
        // 맡기거나 끝나서가 아니라 그저 드나든 줄(펼친 묶음의 안쪽)의 방울은 줄과 함께 드나든다
        rows.seated.formUnion(all.subtracting(rows.coming).subtracting(rows.splitting))
        rows.seated.formIntersection(all.union(rows.going))
    }

    mutating func tendRows() {
        clearLeftovers()
        guard rows.splitting.isEmpty else { followSplit(); return }
        if !rows.coming.isEmpty { split() } else if !rows.going.isEmpty { welcome() }
    }

    /// 줄의 자리가 모두 정해지고 몸이 온전해지면 나눈다. 여섯이 넘으면 나머지는 바로 앉는다.
    private mutating func split() {
        let waited = time - rows.since, isPlaced = rows.coming.allSatisfy { rows.places[$0] != nil }
        // 오래 갈라져 나올 틈이 없으면 줄이 방울 없이 남지 않게 바로 앉힌다
        if waited > 7 {
            rows.seated.formUnion(rows.coming)
            rows.coming.removeAll()
            return
        }
        guard isPlaced || waited > 0.4, letters == nil, water.act?.gesture.situation != .sending, isWhole(since: rows.since) else { return }
        let going = rows.coming.filter { rows.places[$0] != nil }.prefix(6), count = going.count
        rows.seated.formUnion(rows.coming.filter { !going.contains($0) })
        rows.coming.removeAll()
        let gesture = decks.draw(.splitting, &water.dice) {
            switch $0 {
            case .splitBelow: (2...3).contains(count)
            case .splitHop, .splitTrickle: (2...4).contains(count)
            default: true
            }
        }
        guard count > 0, let gesture else { return }
        rows.splitting = Array(going)
        water.rows = going.map { Row(at: rows.places[$0] ?? .zero) }
        begin(gesture, tempo: 1 + 0.2 * Double(max(0, count - 3)))
    }

    private mutating func followSplit() {
        for (i, id) in rows.splitting.enumerated() where water.rows.indices.contains(i) {
            if let place = rows.places[id] { water.moveRow(i, to: place) }
        }
        guard water.act?.gesture.situation != .splitting else { return }
        rows.seated.formUnion(rows.splitting)
        rows.going.append(contentsOf: rows.splitting.filter { !rows.wanted.contains($0) })
        rows.splitting.removeAll()
        rows.leftovers = water.rows.compactMap(\.drop)
        rows.leftAt = time
    }
    private mutating func clearLeftovers() {
        guard !rows.leftovers.isEmpty, time - rows.leftAt > 0.05 else { return }
        for drop in rows.leftovers { water.remove(drop) }
        rows.leftovers.removeAll()
        water.rows.removeAll(keepingCapacity: true)
    }

    /// 끝난 줄의 방울이 돌아온다. 맨 나중 것 하나만 몸짓으로 맞고, 나머지와 바쁠 때는 그대로 스민다.
    private mutating func welcome() {
        var going = rows.going.filter { rows.places[$0] != nil }
        rows.going.removeAll()
        rows.seated = rows.seated.intersection(rows.wanted)
        let isFree = !isBusy && letters == nil && saying == .nothing && grip == nil && rows.leftovers.isEmpty
        if isFree, let last = going.popLast(), let place = rows.places[last], let gesture = decks.draw(.finishing, &water.dice) {
            water.rows = [Row(at: place)]
            water.finishedRow = 0
            begin(gesture)
        }
        for id in going {
            if let place = rows.places[id] { water.receive(place, radius: water.stage.rowRadius, brisk: 0.88) }
        }
    }
}

nonisolated extension Engine {
    /// 줄이 밀리면 거기 앉은 방울도 함께 간다.
    mutating func moveRow(_ i: Int, to place: Point) {
        let off = place - rows[i].at
        guard off != .zero else { return }
        rows[i].at = place
        for k in drops.indices where drops[k].row == i || drops[k].id == rows[i].drop {
            if drops[k].isSeated { drops[k].at += off }
            drops[k].target += off
        }
    }
}
