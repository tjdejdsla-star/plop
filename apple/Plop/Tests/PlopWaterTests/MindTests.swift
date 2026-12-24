import Foundation
import Testing
@testable import PlopWater

/// 무슨 일이 있었는지 알리면 물방울이 알맞은 몸짓을 한다.
nonisolated struct MindTests {
    private static let page = Bubble.Plot(at: Point(60, 220), size: Point(240, 60))

    /// 나타나서 자리 잡은 물방울.
    private func awake(_ seed: Int = 7) -> Mind {
        var mind = Mind(seed: seed)
        mind.isWanted = true
        mind.run(4)
        return mind
    }
    /// 답을 내쉬어 말풍선이 다 열린 물방울.
    private func talking(_ answer: Mind.Answer = .init(id: 3, letters: 40)) -> Mind {
        var mind = awake()
        mind.breatheOut(answer)
        mind.run(4, page: Self.page)
        return mind
    }

    @Test(arguments: [false, true])
    @concurrent func it_appears_in_its_place_and_falls_only_where_it_may(canFall: Bool) async {
        var seen: Set<Gesture> = []
        for seed in 1...8 {
            var mind = Mind(seed: seed * 104_729)
            mind.canFall = canFall
            mind.isWanted = true
            mind.run(0.05)
            mind.doing.map { _ = seen.insert($0) }
            mind.run(3.8)
            #expect(mind.isWhole && (mind.water.body.at - mind.water.stage.home).length < 6)
        }
        #expect(seen == (canFall ? [.arriveSwell, .arriveDrop, .arriveEaves] : [.arriveSwell]))
    }

    @Test @concurrent func it_is_back_at_once_after_a_short_absence() async {
        var mind = Mind(seed: 1)
        mind.isBrief = true
        mind.isWanted = true
        mind.run(0.6)
        #expect(mind.water.body.radius > mind.water.stage.rest * 0.85)
    }

    @Test @concurrent func it_shrinks_away_in_place_without_growing_again() async {
        var mind = talking(), last = 1.0
        mind.isWanted = false
        mind.run(0.17) {
            #expect($0.part <= last)
            last = $0.part
        }
        #expect(mind.presence == .gone && mind.bubble == nil && mind.water.drops.isEmpty && last == 0)
    }

    @Test @concurrent func an_answer_comes_out_as_one_drop_and_opens_under_the_text() async {
        var mind = awake(), most = 0
        mind.breatheOut(.init(id: 3, letters: 40))
        mind.run(4, page: Self.page) { most = max(most, $0.water.drops.count) }
        #expect(mind.answer?.id == 3 && mind.bubble?.isOpen == true && most == 1 && mind.water.drops.isEmpty && mind.isWhole)
        #expect(mind.bubble?.size == Self.page.size + 2 * Tuning.Bubble.margin)
    }

    @Test @concurrent func tapping_again_takes_the_answer_back_and_leaves_nothing() async {
        var mind = talking(), most = 0
        mind.tap(mind.water.body.at)
        mind.run(3) { most = max(most, $0.water.drops.count) }
        #expect(mind.saying == .nothing && mind.bubble == nil && mind.water.drops.isEmpty && most == 1 && mind.isWhole)
    }

    @Test @concurrent func an_unseen_answer_waits_for_a_tap_and_stays_until_the_next() async {
        var mind = awake()
        mind.kept = .init(id: 9, letters: 4)
        mind.run(3)
        #expect(mind.answer == nil)
        mind.tap(mind.water.body.at)
        mind.run(15, page: Self.page)
        #expect(mind.answer?.id == 9 && mind.kept == nil && mind.bubble?.isOpen == true)
    }

    @Test @concurrent func an_answer_that_came_by_itself_goes_back_after_it_was_read() async {
        var mind = talking()
        #expect(mind.answer != nil)
        mind.run(9)
        #expect(mind.answer == nil && mind.saying == .nothing && mind.isWhole)
    }

    @Test @concurrent func an_answer_whose_time_passed_while_away_is_gone_without_a_show() async {
        var mind = talking()
        mind.passed(3)
        #expect(mind.answer?.id == 3)
        mind.passed(60)
        #expect(mind.answer == nil && mind.bubble == nil && mind.saying == .nothing)
        var pinned = talking(.init(id: 3, letters: 40, isPinned: true))
        pinned.passed(600)
        #expect(pinned.answer?.id == 3, "손으로 꺼낸 답은 다녀와도 그대로다")
    }

    @Test @concurrent func an_answer_being_written_stays_and_widens_until_it_is_done() async {
        var mind = talking(.init(id: 3, letters: 4, isGrowing: true)), last = mind.bubble?.size ?? .zero
        let wide = Bubble.Plot(at: Self.page.at, size: Point(300, 160))
        mind.grow(3, letters: 60, isDone: false)
        mind.run(20, page: wide) {
            guard let size = $0.bubble?.size else { return }
            #expect(size.y >= last.y - 0.01 && size.y - last.y < 2, "한 장에 튀지 않고 이어서 자란다")
            last = size
        }
        #expect(mind.answer?.id == 3 && mind.bubble?.isOpen == true && abs(last.y - Self.page.size.y) > 90)
        mind.grow(3, letters: 60, isDone: true)
        mind.run(6, page: wide)
        #expect(mind.answer?.id == 3, "다 쓰인 뒤부터 읽는 시간을 센다")
        mind.run(14, page: wide)
        #expect(mind.answer == nil && mind.bubble == nil)
    }

    @Test @concurrent func a_new_answer_waits_until_the_old_one_is_inside() async {
        var mind = talking(), ids: [Int] = []
        mind.breatheOut(.init(id: 4, letters: 10))
        mind.run(6, page: Self.page) { now in
            if let id = now.answer?.id, ids.last != id { ids.append(id) }
            if now.answer?.id == 4, now.bubble?.isClosing == true { Issue.record("옛 말풍선이 아직 남아 있다") }
        }
        #expect(ids == [3, 4] && mind.bubble?.isOpen == true)
    }

    @Test(arguments: 1...8)
    @concurrent func a_tap_splits_off_at_most_two_small_drops_that_stay_close(seed: Int) async {
        var mind = awake(seed * 104_729), most = 0, far = 0.0, large = 0.0
        mind.tap(mind.water.body.at + Point(12, -9))
        #expect(mind.doing?.rawValue.hasPrefix("burst") == true)
        mind.run(4) {
            most = max(most, $0.water.drops.count)
            for drop in $0.water.drops {
                far = max(far, (drop.at - $0.water.body.at).length / $0.water.stage.rest)
                large = max(large, drop.radius / $0.water.stage.rest)
            }
        }
        #expect((1...2).contains(most) && far < 2.4 && large < 0.45 && mind.water.drops.isEmpty && mind.isWhole, "\(most)개, \(far)배 떨어짐, \(large)배 크기")
    }

    @Test @concurrent func thinking_turns_into_a_ring_that_gathers_again() async {
        var mind = awake()
        mind.isThinking = true
        mind.run(1.2)
        #expect(mind.doing == .chase && mind.water.isPondering)
        mind.isThinking = false
        mind.run(4)
        #expect(mind.doing != .chase && mind.water.drops.isEmpty && mind.isWhole)
    }

    @Test @concurrent func every_new_job_gets_a_drop_that_comes_back_when_it_is_done() async {
        var mind = awake(), most = 0, isWelcomed = false
        for id in 1...3 { mind.rows.places[id] = Point(40, 280 + 44 * Double(id)) }
        mind.working([1, 2, 3])
        mind.run(5) { most = max(most, $0.water.drops.count) }
        #expect(mind.rows.seated == [1, 2, 3] && most >= 3)
        mind.working([1, 3])
        mind.run(4) { if $0.doing?.situation == .finishing { isWelcomed = true } }
        #expect(mind.rows.seated == [1, 3] && isWelcomed)
        mind.working([])
        mind.run(5)
        #expect(mind.rows.seated.isEmpty && mind.water.drops.isEmpty && mind.isWhole)
    }

    @Test @concurrent func only_the_named_rows_send_and_take_drops() async {
        var mind = awake(), most = 0
        for id in 1...5 { mind.rows.places[id] = Point(40, 250 + 44 * Double(id)) }
        mind.working([1, 2, 3], new: [], done: [])
        #expect(mind.rows.seated == [1, 2, 3])
        mind.hasWork = false
        mind.run(4) { most = max(most, $0.water.drops.count) }
        #expect(most == 0 && mind.doing != .chase, "도는 일이 없으면 꼬리물기를 하지 않는다")
        mind.working([1, 2, 3, 4, 5], new: [5], done: [])
        #expect(mind.rows.seated == [1, 2, 3, 4])
        mind.run(5)
        #expect(mind.rows.seated == [1, 2, 3, 4, 5])
        mind.working([1, 2, 3, 5], new: [], done: [])
        #expect(mind.rows.seated == [1, 2, 3, 5])
    }

    @Test @concurrent func while_a_job_runs_it_chases_its_tail_and_stops_for_my_turn_and_my_typing() async {
        var mind = awake()
        mind.rows.places[1] = Point(40, 300)
        mind.working([1])
        mind.run(5)
        #expect(mind.doing == .chase && !mind.water.isPondering && mind.water.turning.isChain)
        mind.isAsking = true
        mind.run(2.5)
        #expect(mind.doing != .chase && !mind.water.hasDropsOut && mind.isWhole)
        mind.isAsking = false
        mind.run(8)
        #expect(mind.doing == .chase)
        for _ in 0..<16 { mind.heard(); mind.run(0.12) }
        #expect(mind.water.ear.kind != nil && !mind.water.hasDropsOut)
    }

    /// 고민하다 답 대신 일이 되어도 모였다 다시 펴지지 않고, 돌던 방울이 그대로 이어진다.
    @Test @concurrent func a_thought_that_becomes_a_job_keeps_turning() async {
        var mind = awake(), least = Int.max
        mind.rows.places[1] = Point(40, 300)
        mind.working([1])
        mind.isThinking = true
        mind.run(6)
        #expect(mind.doing == .chase && !mind.water.turning.isChain)
        mind.isThinking = false
        mind.run(4) { least = min(least, $0.water.drops.count) }
        #expect(mind.water.turning.isChain && least == 6)
    }

    /// 나올 때마다 바로 앞과 다른 각도로 돈다.
    @Test @concurrent func every_turn_is_seen_from_another_angle() async {
        var looks = Looks(), dice = Dice(seed: 5), last: SIMD3<Double>?
        for turn in 0..<200 {
            let way = looks.draw(isChain: turn % 3 == 0, way: 1, at: 0, &dice).facing(at: 0)
            if let last { #expect(way.angle(to: last) > 0.5) }
            last = way
        }
    }

    @Test @concurrent func a_row_that_moves_takes_its_drop_along() async {
        var mind = awake(), off = Double.infinity
        mind.rows.places[5] = Point(80, 300)
        mind.working([5])
        mind.run(5) { now in
            // 줄이 제 방울을 그리기 시작하는 순간에는 겹쳐 있어야 한다.
            if now.rows.seated == [5], let drop = now.water.drops.first, let place = now.rows.places[5] { off = min(off, (drop.at - place).length) }
        } before: { $0.rows.places[5]?.y += 0.05 }
        #expect(mind.rows.seated == [5] && off < 1.5, "\(off)만큼 어긋났다")
    }

    @Test @concurrent func more_than_six_new_jobs_do_not_crowd_the_screen() async {
        var mind = awake(), most = 0
        for id in 1...9 { mind.rows.places[id] = Point(40, 250 + 14 * Double(id)) }
        mind.working(Array(1...9))
        mind.run(6) { most = max(most, $0.water.drops.count) }
        #expect(mind.rows.seated == Set(1...9) && most <= 7)
    }

    @Test @concurrent func typing_makes_it_listen_until_four_seconds_after_the_last_key() async {
        var mind = awake()
        for _ in 0..<8 { mind.heard(); mind.run(0.12) }
        #expect(mind.water.ear.kind != nil)
        mind.run(4.2)
        #expect(mind.water.ear.kind == nil)
    }

    @Test @concurrent func a_sent_line_gathers_above_the_field_and_goes_in() async {
        var mind = awake(), last = 0.0, isIn = false
        mind.sent((0..<24).map { .init(at: Point(40 + 9 * Double($0), 385), word: $0 / 5) })
        mind.run(0.4) { last = max(last, $0.letters?.radius ?? 0) }
        #expect(last > 3)
        mind.run(5) { if $0.doing?.situation == .sending { isIn = true } }
        #expect(isIn && mind.letters == nil && mind.water.drops.isEmpty && mind.isWhole)
    }

    @Test @concurrent func a_drag_stays_inside_the_walls_and_goes_home() async {
        var mind = awake()
        mind.press(mind.water.body.at)
        mind.pull(to: Point(-900, 4000))
        mind.run(1.5)
        let walls = mind.water.stage.walls
        #expect(mind.water.body.at.x > walls.left && mind.water.body.at.y < walls.bottom && mind.water.hand.isDragging)
        mind.release()
        mind.run(4)
        #expect((mind.water.body.at - mind.water.stage.home).length < 6 && mind.isWhole)
    }

    @Test @concurrent func with_reduced_motion_an_answer_is_simply_there_and_gone() async {
        var mind = Mind(seed: 2)
        mind.isWanted = true
        mind.stand()
        #expect(mind.isWhole && mind.time == 0)
        mind.breatheOut(.init(id: 1, letters: 5))
        mind.stand()
        mind.plot = Self.page
        mind.stand()
        #expect(mind.answer?.id == 1 && mind.bubble?.isOpen == true && mind.bubble?.roundness == 0 && mind.bubble?.ink == 1)
        mind.tap(mind.water.body.at)
        mind.stand()
        #expect(mind.answer == nil && mind.bubble == nil && mind.water.drops.isEmpty)
    }

    /// 무슨 일이 어떤 차례로 겹쳐도 물이 튀거나 멈춰 서지 않고, 조용해지면 온전히 돌아온다.
    @Test(arguments: 1...3)
    @concurrent func whatever_happens_it_stays_calm_and_finds_its_way_back(seed: Int) async {
        var mind = awake(seed), dice = Dice(seed: seed * 991), jobs: [Int] = [], last = mind.water.body.at
        for turn in 0..<40 {
            mind.disturb(turn, &jobs, &dice)
            mind.run(dice.between(0.02, 0.9), page: Self.page) { now in
                let body = now.water.body
                guard body.at.x.isFinite, body.radius.isFinite, now.isHere else { last = body.at; return }
                // 떨어지며 나타날 때만 이보다 빠르다.
                if (body.at - last).length > 14, now.doing?.situation != .arriving { Issue.record("\(turn)번째 일 뒤에 튀었다") }
                if body.radius > now.water.stage.rest * 1.4 { Issue.record("\(turn)번째 일 뒤에 튀었다") }
                if now.water.drops.count > Tuning.Drop.most { Issue.record("방울이 너무 많다") }
                last = body.at
            }
        }
        mind.settleDown()
        mind.run(16, page: Self.page)
        if mind.answer != nil { mind.takeBack(isQuiet: false) }
        // 쉬는 몸짓이 막 시작됐으면 끝나기를 기다린다.
        for _ in 0..<40 where !mind.isAtRest { mind.run(0.5, page: Self.page) }
        #expect(mind.isAtRest && mind.rows.seated.isEmpty)
    }
}

private nonisolated extension Mind {
    var isWhole: Bool { abs(water.body.radius - water.stage.rest) < 1.5 }
    var isAtRest: Bool { doing == nil && saying == .nothing && letters == nil && water.isQuiet && isWhole && (water.body.at - water.stage.home).length < 6 }

    /// 초만큼 나아가며 걸음마다 살핀다. page 는 답이 놓일 자리.
    mutating func run(_ seconds: Double, page: Bubble.Plot? = nil, _ look: (Mind) -> Void = { _ in }, before: (inout Mind) -> Void = { _ in }) {
        for _ in 0..<Int((seconds * 240).rounded()) {
            before(&self)
            if let page, answer != nil { plot = page }
            step()
            felt.removeAll(keepingCapacity: true)
            look(self)
        }
    }

    /// 모두 그치고 조용해진다.
    mutating func settleDown() {
        (isWanted, isThinking, isAsking, kept) = (true, false, false, nil)
        release()
        working([])
    }

    /// 아무 일이나 하나 일으킨다.
    mutating func disturb(_ turn: Int, _ jobs: inout [Int], _ dice: inout Dice) {
        switch dice.pick(14) {
        case 0, 1: tap(water.body.at)
        case 2: tap(Point(300, 300))
        case 3: press(water.body.at); pull(to: water.body.at + Point(dice.between(-160, 160), dice.between(-90, 160)))
        case 4: release()
        case 5: sent((0..<dice.pick(60)).map { .init(at: Point(40 + 4 * Double($0), 385), word: $0 / 4) })
        case 6: breatheOut(.init(id: turn, letters: 10))
        case 7: kept = .init(id: turn, letters: 10)
        case 8: takeBack(isQuiet: false)
        case 9: isThinking.toggle()
        case 10: isAsking.toggle()
        case 11: heard()
        case 12: isWanted.toggle(); isBrief = dice.pick(2) == 0
        default:
            if jobs.count > 5 || (dice.pick(2) == 0 && !jobs.isEmpty) { jobs.removeFirst() } else { jobs += [100 + turn, 200 + turn] }
            for (i, id) in jobs.enumerated() { rows.places[id] = Point(40, 260 + 30 * Double(i)) }
            working(jobs)
        }
    }
}
