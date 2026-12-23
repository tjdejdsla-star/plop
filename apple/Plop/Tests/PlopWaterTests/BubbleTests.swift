import Testing
@testable import PlopWater

/// 답이 담기는 물방울 말풍선.
struct BubbleTests {
    nonisolated static let sizes = [Point(70, 33), Point(240, 83), Point(300, 420)]

    @Test(arguments: sizes)
    nonisolated func it_spreads_to_the_text_and_never_past_it(_ size: Point) {
        var bubble = Bubble(Bubble.Plot(at: Point(40, 200), size: size), bead: 14), last = bubble.size
        let full = size + 2 * Tuning.Bubble.margin
        for _ in 0..<720 {
            bubble.step()
            #expect(all(bubble.size .>= last - 0.01) && all(bubble.size .<= full + 0.01))
            if bubble.ink > 0 { #expect(all(bubble.size .> full * 0.98), "물이 깔리기 전에 글이 보인다") }
            last = bubble.size
        }
        #expect(bubble.isOpen && bubble.roundness == 0 && (bubble.center - (Point(40, 200) + size / 2)).length < 0.1)
    }

    @Test(arguments: sizes)
    nonisolated func it_gathers_into_a_bead_that_keeps_moving_towards_the_body(_ size: Point) throws {
        let body = Body(at: Point(195, 60), radius: 57)
        var bubble = Bubble(Bubble.Plot(at: Point(40, 200), size: size), bead: 14), bead: Bubble.Bead?, last = Point.zero, time = 0
        for _ in 0..<720 { bubble.step() }
        bubble.close(isHurried: false)
        while bead == nil, time < 240 {
            last = bubble.center
            bead = bubble.gather(toward: body)
            time += 1
        }
        let done = try #require(bead), way = body.at - done.at
        #expect((9...19).contains(done.radius) && (0.22...0.43).contains(Double(time) / 240))
        #expect((done.speed * way).sum() / way.length > 0 && (done.at - last).length < 6, "이어받는 자리가 튄다")
    }

    @Test func it_follows_a_text_that_grows_while_it_spreads() {
        var bubble = Bubble(Bubble.Plot(at: Point(40, 200), size: Point(120, 33)), bead: 14)
        for i in 0..<960 {
            if i == 60 { bubble.plot.size = Point(280, 180) }
            let old = bubble.size
            bubble.step()
            #expect(all(bubble.size - old .< 6))
        }
        #expect(bubble.isOpen && (bubble.size - Point(288, 186)).length < 0.5)
    }
}
