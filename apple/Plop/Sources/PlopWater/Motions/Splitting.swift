import Foundation

/// 나눌 때: 큰 물방울에서 갈라져 나온 방울이 일 줄에 하나씩 앉는다.
nonisolated extension Engine {
    /// 줄에 앉은 작은 방울의 물의 양.
    var rowAmount: Double { (stage.rowRadius / stage.rest) * (stage.rowRadius / stage.rest) }

    private mutating func seat(_ drop: Int, _ row: Int) {
        guard rows.indices.contains(row) else { return }
        self[drop].isOurs = true
        self[drop].go(rows[row].at, pull: 88, drag: 13.5)
        self[drop].row = row
        self[drop].goal = min(self[drop].goal, (12 / stage.rest) * (12 / stage.rest))
        self[drop].flow = 5
    }
    private mutating func arrive(_ row: Int, _ drop: Int, _ strength: Double) {
        news.append(.seated(row: row))
        feel(.seat, strength, self[drop].at, self[drop].radius)
    }
    /// 지나간 줄에 작은 방울 하나를 두고 간다. 마지막 줄이면 제가 앉는다.
    private mutating func leaveOne(_ row: Int, _ drop: Int, isLast: Bool, from: Point, now: Double, flow: Double, share: Double, drag: Double) {
        let place = rows[row].at
        if isLast {
            self[drop].row = row
            self[drop].isSeated = true
            self[drop].go(place, pull: 120, drag: drag)
        } else {
            send(rowAmount, from: from, now: now, speed: .zero, flow: flow) {
                $0.go(place, pull: 200, drag: 22)
                $0.row = row
                $0.isSeated = true
            }
            self[drop].goal -= share
        }
    }

    /// 나간 방울이 모두 줄에 앉으면 그 줄의 작은 방울이 된다.
    private mutating func landed(_ c: inout Cursor) -> Bool {
        func isComing(_ drop: Drop) -> Bool { drop.row.map { rows.indices.contains($0) && rows[$0].drop != drop.id } ?? false }
        if c.holding(while: drops.contains { isComing($0) && !$0.isSeated }, atMost: 1.8) != nil {
            for i in drops.indices where isComing(drops[i]) && !drops[i].isSeated && (drops[i].at - drops[i].target).length < 5 {
                drops[i].isSeated = true
                drops[i].kick(-4.5)
                arrive(drops[i].row ?? 0, drops[i].id, 0.5)
            }
            return false
        }
        if c.once() {
            for row in rows.indices {
                guard let drop = drops.first(where: { $0.row == row && isComing($0) }) else { continue }
                if !drop.isSeated { news.append(.seated(row: row)) }
                if let old = rows[row].drop { remove(old) }
                rows[row].drop = drop.id
                self[drop.id].isOurs = false
                self[drop.id].flow = 5
                self[drop.id].goal = rowAmount
                self[drop.id].row = nil
            }
        }
        return true
    }

    /// 쑥 갈라지기: 아래 줄부터 하나씩.
    mutating func splitPlain(_ c: inout Cursor) -> Bool {
        let count = c.note(rows.count)
        for row in (0..<count).reversed() {
            let to = Point(c.note(center.x - dice.between(-12, 14)), c.note(center.y + stage.rest * 1.75))
            guard let drop = pour(&c, 0.12, over: 0.38, reach: 0.27, to: to) else { return false }
            if c.waits(0.36) { return false }
            if c.once() { seat(drop, row) }
            if c.waits(0.10) { return false }
        }
        return landed(&c) && settles(&c, 1.7)
    }

    /// 디딤돌: 한 방울이 줄을 통통 밟고 내려가며 하나씩 두고 간다.
    mutating func splitHop(_ c: inout Cursor) -> Bool {
        let count = c.note(rows.count)
        guard count > 0, rows.count >= count else { return true }
        let to = Point(0.35.between(center.x, rows[0].at.x), center.y + stage.rest * 1.35)
        guard let drop = pour(&c, 0.10, over: 0.36, reach: 0.26, to: to, pull: 120, drag: 15) else { return false }
        if c.waits(0.26) { return false }
        for row in 0..<count {
            let isFirst = row == 0, isLast = row == count - 1, to = rows[row].at
            let x = c.note(self[drop].at.x), y = c.note(self[drop].at.y)
            if let (u, _) = c.during(isFirst ? 0.38 : 0.40) {
                self[drop].strain = isFirst ? 0 : 0.14 * u.hump
                let fall = isFirst ? u * u * 0.4 + u * 0.6 : u * u
                self[drop].go(Point(u.between(x, to.x + (isLast ? 0 : 1)), fall.between(y, to.y) - (isFirst ? -4 : 21) * u.hump), pull: 1400, drag: 70)
                return false
            }
            if c.once() {
                self[drop].strain = 0
                self[drop].kick(-8)
                arrive(row, drop, 0.5)
                leaveOne(row, drop, isLast: isLast, from: self[drop].at, now: 0.004, flow: 12, share: 0.03, drag: 15)
            }
            if !isLast, c.waits(0.12) { return false }
        }
        return landed(&c) && settles(&c, 1.7)
    }

    /// 빗방울처럼 흐르기: 줄을 타고 미끄러지며 하나씩 두고 간다.
    mutating func splitTrickle(_ c: inout Cursor) -> Bool {
        let count = c.note(rows.count)
        guard count > 0, rows.count >= count else { return true }
        let top = rows[0].at + Point(0, -4)
        guard let drop = pour(&c, 0.085, over: 0.40, reach: 0.22, to: top, pull: 46, drag: 10.5) else { return false }
        if c.holding(while: (self[drop].at - top).length > 6, atMost: 1.4) != nil { return false }
        for row in 0..<count {
            let to = rows[row].at, isLast = row == count - 1, y = c.note(self[drop].at.y)
            if row > 0, let (u, _) = c.during(0.66) {
                self[drop].strain = 0.16 * ((u - 0.25) / 0.6).hump
                self[drop].go(Point(to.x + 1.5 * sin(u * 7), (u - 0.152 * sin(2 * .pi * u)).between(y, to.y)), pull: 900, drag: 56)
                return false
            }
            if c.once() {
                self[drop].strain = 0
                arrive(row, drop, 0.35)
                leaveOne(row, drop, isLast: isLast, from: to, now: 0.006, flow: 10, share: 0.022, drag: 14)
                if isLast { self[drop].kick(-4) }
            }
            if c.waits(0.07) { return false }
        }
        return landed(&c) && settles(&c, 1.7)
    }

    /// 한 덩이로 내려가서 줄 앞에서 나뉜다. 줄이 둘이나 셋일 때만 어울린다.
    mutating func splitBelow(_ c: inout Cursor) -> Bool {
        let count = c.note(rows.count)
        guard count > 1, rows.count >= count else { return true }
        let middle = Point(rows[0].at.x + 12, (rows[0].at.y + rows[count - 1].at.y) / 2)
        guard let drop = pour(&c, 0.19, over: 0.44, reach: 0.27, to: middle, pull: 44, drag: 10) else { return false }
        if c.waits(0.86) { return false }
        if let (u, _) = c.during(0.20) { self[drop].strain = 0.24 * u.strained; return false }
        if c.once() { partBelow(drop, count) }
        return landed(&c) && settles(&c, 1.7)
    }
    private mutating func partBelow(_ drop: Int, _ count: Int) {
        let share = 0.19 / Double(count), at = self[drop].at
        self[drop].strain = 0
        self[drop].goal = share
        self[drop].amount = share
        seatSoftly(send(share, from: at + Point(0, 8), now: share, speed: .zero), count - 1)
        if count == 3 { seatSoftly(send(share, from: at + Point(0, -8), now: share, speed: .zero), 0) }
        seatSoftly(drop, count == 3 ? 1 : 0)
    }
    private mutating func seatSoftly(_ drop: Int, _ row: Int) {
        seat(drop, row)
        self[drop].pull = 75
        self[drop].drag = 11.5
    }

    /// 하나씩 배웅: 보낼 때마다 몸을 숙여 따라 본다.
    mutating func splitFarewell(_ c: inout Cursor) -> Bool {
        let count = c.note(rows.count)
        for row in (0..<count).reversed() {
            let to = center + Point(-stage.rest * 0.35, stage.rest * 1.6)
            guard let drop = pour(&c, 0.085, over: 0.36, reach: 0.20, to: to, pull: 115, drag: 15) else { return false }
            if c.waits(0.34) { return false }
            if c.once() { seat(drop, row) }
            if let (u, _) = c.during(0.44) {
                wish.offset.y += 11 * u.hump
                stretch(-0.09 * u.hump)
                wish.gloss += Point(-0.2, 0.12) * u.hump
                return false
            }
        }
        return landed(&c) && settles(&c, 1.7)
    }
}
