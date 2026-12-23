import Testing
@testable import PlopWater

/// 새로 쓴 물리가 승인된 움직임과 같은지 기록과 견준다.
struct TraceTests {
    @Test func the_reference_is_complete() { #expect(Reference.all.count == 44) }

    @Test(arguments: Reference.all)
    @concurrent nonisolated func every_gesture_moves_as_approved(_ wanted: Reference) async {
        var play = Rehearsal(wanted.name), felt: [Reference.Felt] = [], next = wanted.moments[...]
        var body = 0.0, shape = 0.0, drops = 0.0, first: Int?
        for i in 0..<Int(wanted.seconds * 240) {
            play.step(i)
            for case .felt(let cue, let strength, _, _) in play.engine.news { felt.append(.init(step: i, cue: "\(cue)", strength: strength)) }
            play.engine.news.removeAll()
            guard let moment = next.first, moment.step == i else { continue }
            next.removeFirst()
            let now = play.engine, ours = now.drops.dropFirst(3)
            guard ours.count == moment.drops.count else {
                Issue.record("\(i)걸음: 방울 \(ours.count)개, 기록은 \(moment.drops.count)개")
                return
            }
            let off = far([now.body.at.x, now.body.at.y, now.body.depth, now.body.radius], moment.body)
            let bent = far((0..<5).map { now.body.shape.long[$0] } + (0..<4).map { now.body.shape.heavy[$0] }
                + [now.gloss.x, now.gloss.y, now.ripples.energy * 100], moment.shape)
            let away = zip(ours, moment.drops).map { far([$0.at.x, $0.at.y, $0.depth, $0.radius, $0.neck.width ?? -1], $1) }.max() ?? 0
            if first == nil, off > 0.06 || bent > 0.011 || away > 0.11 { first = i }
            (body, shape, drops) = (max(body, off), max(shape, bent), max(drops, away))
        }
        #expect(first == nil, "몸 \(body) 방울 \(drops) 모양 \(shape)")
        #expect(felt.map(\.cue) == wanted.felt.map(\.cue))
        for (mine, theirs) in zip(felt, wanted.felt) {
            #expect(abs(mine.step - theirs.step) <= 1 && abs(mine.strength - theirs.strength) < 0.02, "\(mine) \(theirs)")
        }
    }

    private nonisolated func far(_ a: [Double], _ b: [Double]) -> Double { zip(a, b).map { abs($0 - $1) }.max() ?? 0 }
}
