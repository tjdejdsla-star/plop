import Foundation

/// 손: 누르기, 끌기, 톡 치기.
nonisolated extension Mind {
    struct Grip: Sendable {
        let start: Point, off: Point, since: Double
        var isDragging = false
    }
    /// 손이 이만큼 벗어나도 물방울을 만진 것으로 친다.
    static let around = 14.0

    func isTouching(_ place: Point) -> Bool {
        guard isHere, !water.body.isHidden else { return false }
        // 방울이 나와 있어도 쉬는 크기만큼은 물방울이다.
        return (place - water.body.at).length < (water.hasDropsOut ? max(water.body.radius, water.stage.rest) : water.body.radius) + Self.around
    }

    mutating func press(_ place: Point) {
        guard isTouching(place) else { return }
        let off = place - water.body.at
        grip = Grip(start: place, off: off, since: time)
        water.touch(spot(off))
        felt.append(.hand(0.4))
    }
    mutating func pull(to place: Point) {
        guard var now = grip else { return }
        // 맡긴 말이 들어가거나 나뉘는 도중에는 끌리지 않는다.
        let isFree = !isBusy || doing?.situation == .finishing
        if !now.isDragging, (place - now.start).length > 10 {
            now.isDragging = true
            stopHearing()
            if isFree { felt.append(.scene(.trail)) }
        }
        grip = now
        guard now.isDragging, isFree else { return }
        let stage = water.stage, walls = stage.walls, low = max(walls.top + 74, stage.fieldTop - 28)
        let to = place - now.off, held = Point(to.x.held(walls.left + 24, walls.right - 24), to.y.held(walls.top + 74, low))
        water.drag(to: held - stage.home)
    }
    mutating func release() {
        guard let now = grip else { return }
        grip = nil
        water.letGo()
        guard !now.isDragging else { nextAt = time + 4; felt.append(.hand(0.3)); return }
        guard time - now.since >= 0.38 else { return tap(now.start) }
        water.kick(1.9)
        felt.append(.hand(0.32))
    }

    /// 톡. 안 본 답이 있으면 내쉬고, 답이 보이면 거두고, 아니면 갈라진다. 빈 곳이면 그쪽으로 방울 하나가 다녀온다.
    mutating func tap(_ place: Point) {
        guard isHere else { return }
        guard isTouching(place) else {
            guard !isBusy, saying == .nothing, !water.hasDropsOut, water.ear.kind == nil else { return }
            water.visit(place)
            felt.append(.hand(0.3))
            return
        }
        if var answer = kept, letters == nil, saying == .nothing {
            answer.isPinned = true
            water.kick(1.6)
            water.push(0, -30)
            breatheOut(answer)
        } else if bubble?.isClosing == false {
            takeBack(isQuiet: false)
        } else if letters != nil || (isBusy && doing != .chase) || saying != .nothing {
            water.kick(-1.4)
        } else {
            splash(spot(place - water.body.at))
        }
    }

    /// 답을 잡아끈다. 위로 넉넉히 밀면(isPast) 놓을 때 물방울에 들어간다고 톡 알린다.
    mutating func tug(isPast: Bool) {
        if isPast { water.kick(1.6) }
        felt.append(.hand(isPast ? 0.5 : 0.35))
    }
    /// 보낸 말이 돌아왔다. 움찔한다.
    mutating func refuse() {
        guard isHere else { return }
        water.kick(-1.6)
        felt.append(.hand(0.55))
    }

    private mutating func splash(_ at: Point) {
        let isWhole = !water.hasDropsOut
        guard isWhole || water.situation == .touching, water.body.radius > water.stage.rest * 0.5 else { water.ruffle(at); return }
        water.touched = at
        if !isWhole { water.regroup() }
        let gesture = isWhole ? decks.burst.draw(&water.dice) : decks.again.draw(&water.dice)
        guard let gesture else { return }
        water.react(gesture)
        felt.append(.scene(.touching))
        felt.append(.tapped(gesture))
    }
    /// 만진 자리를 반지름 기준으로. 가장자리 안쪽에 머문다.
    private func spot(_ off: Point) -> Point {
        let at = off / max(water.body.radius, 1), far = at.length
        return far > 0.9 ? at / far * 0.9 : at
    }
}
