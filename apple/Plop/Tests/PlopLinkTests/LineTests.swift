import Foundation
import PlopData
import Synchronization
import Testing
@testable import PlopLink

@Suite(.serialized, .timeLimit(.minutes(1))) struct LineTests {
    @Test func many_requests_share_one_line_and_only_so_many_at_once() async throws {
        let world = try await World()
        let link = try await world.pair()
        let now = Mutex((live: 0, most: 0))
        world.computer.answer { asked, session in
            now.withLock { n in
                n.live += 1
                n.most = max(n.most, n.live)
            }
            // 자리가 다 찰 때까지 붙들고, 더 오는지 조금 더 본다
            try? await wait { now.withLock { $0.most } >= 30 }
            try? await Task.sleep(for: .milliseconds(20))
            now.withLock { $0.live -= 1 }
            await session.reply(asked.id, 200, ["x-path": asked.path], body: Data(asked.path.utf8))
        }
        try await withThrowingTaskGroup(of: Void.self) { group in
            for n in 0..<120 {
                group.addTask {
                    let reply = try await link.send(Call(.get, "/n/\(n)"))
                    #expect(reply.text == "/n/\(n)" && reply.headers["x-path"] == "/n/\(n)")
                }
            }
            try await group.waitForAll()
        }
        #expect(world.computer.my.withLock { $0.lines } == 1)
        #expect(now.withLock { $0.most } == 30)
    }

    @Test func big_bodies_travel_whole_in_both_directions() async throws {
        let world = try await World()
        let link = try await world.pair()
        let (up, down) = (noise(1_300_000), noise(2_000_001))
        world.computer.answer { asked, session in await session.reply(asked.id, 201, body: asked.body == up ? down : Data("다르다".utf8)) }
        let reply = try await link.send(Call(.post, "/files", body: up, headers: ["Content-Type": "application/octet-stream"]))
        #expect(reply.status == 201 && reply.body == down)
        let asked = try #require(world.computer.asked.last)
        #expect(asked.method == "POST" && asked.headers == ["content-type": "application/octet-stream", "x-plop-lang": Call.language])
    }

    @Test func a_failed_status_is_an_answer_not_an_error() async throws {
        let world = try await World()
        let link = try await world.pair()
        world.computer.answer { asked, session in await session.reply(asked.id, 404, ["content-type": "application/json"], body: Data("{}".utf8)) }
        #expect(try await link.send(Call(.get, "/none")).status == 404)
        #expect(try await link.open(Call(.get, "/none")).status == 404)
    }

    @Test func a_stream_arrives_piece_by_piece() async throws {
        let world = try await World()
        let link = try await world.pair()
        let (steps, step) = AsyncStream<Void>.makeStream()
        world.computer.answer { asked, session in
            await session.head(asked.id, 200, ["content-type": "text/plain"])
            var n = 0
            for await _ in steps {
                n += 1
                await session.piece(asked.id, Data("\(n)".utf8))
            }
            await session.end(asked.id)
        }
        let flow = try await link.open(Call(.get, "/slow"))
        #expect(flow.headers["content-type"] == "text/plain")
        var reader = flow.chunks.makeAsyncIterator()
        for n in 1...3 {
            step.yield()
            #expect(try await reader.next() == Data("\(n)".utf8))
        }
        step.finish()
        #expect(try await reader.next() == nil)
    }

    @Test func leaving_a_stream_tells_the_computer() async throws {
        let world = try await World()
        let link = try await world.pair()
        world.computer.answer { asked, session in
            if asked.path == "/still" { return await session.reply(asked.id, body: Data()) }
            await session.head(asked.id)
            await session.piece(asked.id, Data("하나".utf8))
        }
        do {
            let flow = try await link.open(Call(.get, "/endless"))
            for try await _ in flow.chunks { break }
        }
        try await wait { world.computer.my.withLock { $0.cancelled.count } == 1 }

        let reading = Task { try await link.open(Call(.get, "/endless")).text }
        try await wait { world.computer.asked.count == 2 }
        reading.cancel()
        try await wait { world.computer.my.withLock { $0.cancelled.count } == 2 }
        #expect(try await link.send(Call(.get, "/still")).status == 200)
    }

    @Test func cancelling_a_waiting_request_returns_at_once_and_tells_the_computer() async throws {
        let world = try await World()
        let link = try await world.pair()
        world.computer.answer { _, _ in }
        let asking = Task { try await link.send(Call(.post, "/think", body: Data("{}".utf8))) }
        try await wait { world.computer.asked.count == 1 }
        let start = ContinuousClock.now
        asking.cancel()
        await #expect(throws: CancellationError.self) { try await asking.value }
        #expect(.now - start < .seconds(3))
        try await wait { world.computer.my.withLock { $0.cancelled.count } == 1 }
    }

    @Test func an_answer_that_never_comes_is_slow() async throws {
        let world = try await World()
        let link = try await world.pair()
        world.computer.answer { _, _ in }
        await #expect(throws: Fault.slow) { try await link.send(Call(.get, "/think", patience: 0.3)) }
        #expect(await link.state == .connected(.relay))
        try await wait { world.computer.my.withLock { $0.cancelled.count } == 1 }
    }

    @Test func a_reader_who_stops_holds_the_sender_back() async throws {
        let world = try await World()
        let link = try await world.pair()
        let big = noise(40 << 20)
        world.computer.answer { asked, session in await session.reply(asked.id, body: big) }
        let flow = try await link.open(Call(.get, "/film"))
        var reader = flow.chunks.makeAsyncIterator()
        var got = try await reader.next() ?? Data()
        try await Task.sleep(for: .milliseconds(1200))
        let sent = world.relay.my.withLock { $0.sent }
        #expect(sent < 20 << 20, "읽지 않는데 \(sent >> 20)MB 가 나갔다")
        #expect(await link.state == .connected(.relay))
        while let piece = try await reader.next() { got += piece }
        #expect(got == big)
    }

    @Test func a_reader_who_stops_does_not_block_the_others_for_long() async throws {
        let world = try await World()
        let link = try await world.pair()
        let big = noise(40 << 20)
        world.computer.answer { asked, session in await session.reply(asked.id, body: asked.path == "/film" ? big : Data("바로".utf8)) }
        let flow = try await link.open(Call(.get, "/film"))
        var reader = flow.chunks.makeAsyncIterator()
        _ = try await reader.next()
        try await Task.sleep(for: .milliseconds(200))
        #expect(try await link.send(Call(.get, "/quick", patience: 20)).text == "바로")
        await #expect(throws: Fault.slow) { while let _ = try await reader.next() {} }
    }

    @Test func a_half_full_reader_does_not_stop_the_line_either() async throws {
        let (half, big) = (noise(4_140_000), noise(9 << 20))  // 한 조각만 더 쌓이면 가득 찬다
        let world = try await World()
        let link = try await world.pair()
        world.computer.answer { asked, session in
            guard asked.path == "/film" else { return await session.reply(asked.id, body: big) }
            await session.head(asked.id)
            for at in stride(from: 0, to: half.count, by: Frame.most) { await session.piece(asked.id, half[at..<min(at + Frame.most, half.count)]) }
        }
        let film = try await link.open(Call(.get, "/film"))
        try await Task.sleep(for: .milliseconds(200))
        #expect(try await link.send(Call(.get, "/big", patience: 20)).body == big)
        #expect(world.computer.my.withLock { $0.lines } == 1)
        _ = film
    }

    @Test func a_slow_upload_is_not_taken_for_a_dead_line() async throws {
        let body = noise(3_000_000)
        let world = try await World()
        let link = try await world.pair()
        world.relay.tap { side, _, box in
            if side == .up { usleep(60_000) }
            return [box]
        }
        world.computer.answer { asked, session in await session.reply(asked.id, body: Data("\(asked.body.count)".utf8)) }
        // 3초 넘게 걸리는 동안 컴퓨터는 한마디도 하지 않는다
        #expect(try await link.send(Call(.post, "/files", body: body, patience: 1.5)).text == "3000000")
        #expect(world.computer.my.withLock { $0.lines } == 1)
    }

    enum Harm: String, CaseIterable, Sendable { case changed, repeated, swapped, lost }

    @Test(arguments: Harm.allCases)
    func a_box_that_was_touched_closes_the_line(_ harm: Harm) async throws {
        let world = try await World()
        let link = try await world.pair()
        let held = Mutex<Data?>(nil)
        world.relay.tap { side, count, box in
            guard side == .down, count == 1 || count == 2 else { return [box] }
            switch harm {
            case .changed:
                var bad = box
                bad[bad.startIndex + 3] ^= 0x40
                return count == 1 ? [bad] : [box]
            case .repeated: return count == 1 ? [box, box] : [box]
            case .swapped:
                if count == 1 { held.withLock { $0 = box } }
                return count == 1 ? [] : [box, held.withLock { $0 } ?? Data()]
            case .lost: return count == 1 ? [] : [box]
            }
        }
        // 보기만 하는 요청이라 새 줄에서 한 번 더 해 본다. 고친 글은 끝내 보이지 않는다
        #expect(try await link.send(Call(.get, "/state")).text == "GET /state")
        #expect(world.computer.my.withLock { $0.lines } == 2)
    }

    @Test func a_quiet_line_is_kept_and_a_dead_one_is_noticed() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.wake()
        try await wait { world.computer.my.withLock { $0.pings } >= 2 }
        #expect(world.computer.my.withLock { $0.lines } == 1)
        // 이 줄로는 더 아무것도 지나가지 않는다
        let calls = world.relay.calls
        world.relay.tap { [relay = world.relay] _, _, box in relay.calls == calls ? [] : [box] }
        try await wait(.seconds(10)) { world.computer.my.withLock { $0.lines } == 2 }
        try await link.becomes(.connected(.relay))
        await link.sleep()
    }

    @Test func the_computers_refusals_become_faults() async throws {
        let world = try await World()
        let link = try await world.pair()
        let busy = Mutex(2)
        world.computer.answer { asked, session in
            switch asked.path {
            case "/busy" where busy.withLock({ $0 -= 1; return $0 >= 0 }): await session.err(asked.id, "busy")
            case "/big": await session.err(asked.id, "too big")
            case "/down": await session.err(asked.id, "plop-unreachable")
            default: await session.reply(asked.id, body: Data("됐다".utf8))
            }
        }
        #expect(try await link.send(Call(.post, "/busy")).text == "됐다")
        await #expect(throws: Fault.away) { try await link.send(Call(.get, "/down")) }
        await #expect(throws: Fault.slow) { try await link.send(Call(.post, "/down")) }
        await #expect { try await link.send(Call(.post, "/big")) } throws: {
            guard case Fault.refused(413, _) = $0 else { return false }
            return true
        }
    }

    @Test func an_inside_address_never_leaves_the_phone() async throws {
        let world = try await World()
        let link = try await world.pair()
        for path in ["/internal/link", "/a/../internal", "//internal"] {
            await #expect { try await link.send(Call(.get, path)) } throws: {
                guard case Fault.refused(403, _) = $0 else { return false }
                return true
            }
        }
        #expect(world.computer.asked.isEmpty)
    }
}
