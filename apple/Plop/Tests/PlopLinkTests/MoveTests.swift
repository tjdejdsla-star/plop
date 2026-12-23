import Foundation
import Network
import PlopData
import Security
import Synchronization
import Testing
@testable import PlopLink

@Suite(.serialized, .timeLimit(.minutes(1))) struct MoveTests {
    // MARK: 어느 길로

    @Test func the_same_wifi_comes_first() async throws {
        var world = try await World()
        world.pace.lead = .seconds(5)
        let door = try await world.door()
        let link = try await world.pair(near: [door.port])
        #expect(await link.state == .connected(.wifi))
        #expect(world.relay.calls == 0)
        #expect(try await link.send(Call(.get, "/x")).text == "GET /x")
    }

    @Test func the_relay_steps_in_when_the_wifi_address_is_silent() async throws {
        let world = try await World()
        let door = try await world.door()
        door.my.withLock { $0.mute = true }
        let start = ContinuousClock.now
        let link = try await world.pair(near: [door.port])
        #expect(await link.state == .connected(.relay))
        #expect(.now - start < world.pace.direct)
    }

    @Test func the_relay_steps_in_at_once_when_the_wifi_address_is_closed() async throws {
        var world = try await World()
        world.pace.lead = .seconds(5)
        let door = try await world.door()
        door.stop()
        let start = ContinuousClock.now
        let link = try await world.pair(near: [door.port])
        #expect(await link.state == .connected(.relay))
        #expect(.now - start < world.pace.lead)
    }

    @Test(arguments: [
        ("en0", [192, 168, 0, 20], true, false), ("bridge100", [172, 20, 10, 1], true, false), ("pdp_ip0", [100, 80, 7, 7], false, false),
        ("utun4", [100, 90, 3, 4], false, true), ("utun4", [10, 8, 0, 2], false, false), ("lo0", [127, 0, 0, 1], false, false),
    ] as [(String, [UInt8], Bool, Bool)])
    func only_addresses_this_network_leads_to_are_tried(_ name: String, _ ip: [UInt8], _ home: Bool, _ tailscale: Bool) throws {
        let door = Door(name: name, ip: ip)
        #expect(try door.leads(to: #require(Spot("192.168.0.7:47821"))) == home)
        #expect(try door.leads(to: #require(Spot("100.80.1.2:47821"))) == tailscale)
        #expect(Spot("192.168.0.7:47821")?.way == .wifi && Spot("100.80.1.2:47821")?.way == .tailscale)
    }

    @Test func this_device_knows_its_own_doors() throws {
        #expect(Door.all().contains(Door(name: "lo0", ip: [127, 0, 0, 1])))
        #expect(try Senses().reaches(#require(Spot("127.0.0.1:47821"))))
    }

    // MARK: 갈아타기

    @Test func it_moves_to_wifi_when_it_appears_and_drops_nothing() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.wake()
        let gate = Mutex(false)
        world.computer.answer { asked, session in
            await session.head(asked.id)
            await session.piece(asked.id, Data("앞 ".utf8))
            while !gate.withLock({ $0 }), !Task.isCancelled { try? await Task.sleep(for: .milliseconds(5)) }
            await session.piece(asked.id, Data("줄 \(asked.line)".utf8))
            await session.end(asked.id)
        }
        let slow = Task { try await link.send(Call(.post, "/slow", body: Data("{}".utf8))).text }
        let file = Task { try await link.open(Call(.get, "/file")).text }
        try await wait { world.computer.asked.count == 2 }

        let door = try await world.door()
        world.weather.find(door.port)
        try await link.becomes(.connected(.wifi))
        gate.withLock { $0 = true }
        // 하던 것은 앞의 줄에서 끝나고, 새 요청은 새 줄로 간다
        #expect(try await slow.value == "앞 줄 1")
        #expect(try await file.value == "앞 줄 1")
        #expect(try await link.send(Call(.get, "/new")).text == "앞 줄 2")
        #expect(world.computer.asked.count == 3)
        // 다 쓴 앞의 줄은 닫힌다
        try await wait { world.computer.sessions.count == 1 }
        await link.sleep()
    }

    @Test func news_goes_on_across_lines_without_a_torn_event() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.wake()
        world.computer.answer { asked, session in
            await session.head(asked.id, 200, ["content-type": "text/event-stream; charset=utf-8"])
            await session.piece(asked.id, Data("event: state\ndata: \(asked.line)\n\n".utf8))
            await session.piece(asked.id, Data("event: part\ndata: 반쯤 온".utf8))
        }
        let flow = try await link.open(Call(.get, "/events?part=1"))
        var reader = flow.chunks.makeAsyncIterator()
        #expect(try await reader.next() == Data("event: state\ndata: 1\n\n".utf8))

        let door = try await world.door()
        world.weather.find(door.port)
        try await link.becomes(.connected(.wifi))
        #expect(try await reader.next() == Data("event: state\ndata: 2\n\n".utf8))

        // 말없이 끊겨도 마찬가지다
        door.cut()
        #expect(try await reader.next() == Data("event: state\ndata: 3\n\n".utf8))
        await link.sleep()
        await #expect(throws: Fault.away) { try await reader.next() }
    }

    @Test func it_falls_back_to_the_relay_when_the_wifi_goes_away() async throws {
        let world = try await World()
        let door = try await world.door()
        let link = try await world.pair(near: [door.port])
        await link.wake()
        #expect(await link.state == .connected(.wifi))
        door.stop()
        try await link.becomes(.connected(.relay))
        #expect(try await link.send(Call(.get, "/x")).status == 200)
        await link.sleep()
    }

    @Test func a_network_change_reconnects_at_once() async throws {
        var world = try await World()
        world.pace.rests = [.seconds(30)]
        let link = try await world.pair()
        await link.sleep()
        world.weather.change { $0.online = false }
        await link.wake()
        try await link.becomes(.apart(.phoneOffline))
        world.weather.change { ($0.online, $0.mark) = (true, "en0") }
        try await link.becomes(.connected(.relay), within: .seconds(10))
        await link.sleep()
    }

    // MARK: 두 번 보내지 않기

    @Test func a_look_is_tried_once_more_when_the_line_drops() async throws {
        let world = try await World()
        let link = try await world.pair()
        world.computer.answer { asked, session in
            if asked.line == 1 { return session.cut() }
            await session.reply(asked.id, body: Data("줄 \(asked.line)".utf8))
        }
        #expect(try await link.send(Call(.get, "/x")).text == "줄 2")
        // 두 번 내리 끊기면 그만둔다
        world.computer.answer { _, session in session.cut() }
        await #expect(throws: Fault.slow) { try await link.send(Call(.get, "/x")) }
        #expect(world.computer.asked.count == 4)
    }

    @Test(arguments: [Call.Method.post, .put, .delete])
    func a_change_that_may_have_arrived_is_never_sent_twice(_ method: Call.Method) async throws {
        let world = try await World()
        let link = try await world.pair()
        world.computer.answer { _, session in session.cut() }
        await #expect(throws: Fault.slow) { try await link.send(Call(method, "/pay", body: Data("{}".utf8))) }
        try await Task.sleep(for: .milliseconds(200))
        #expect(world.computer.asked.count == 1)
    }

    @Test func a_change_cut_off_halfway_is_sent_again_and_done_once() async throws {
        let world = try await World()
        let link = try await world.pair()
        let body = Data(repeating: 7, count: 24 << 20)  // 나가는 길의 어느 그릇에도 다 담기지 않을 만큼
        let once = Mutex(true)
        world.relay.tap { [relay = world.relay] side, count, box in
            guard side == .up, count == 6, once.withLock({ $0.toggle(); return !$0 }) else { return [box] }
            relay.cut()
            return []
        }
        world.computer.answer { asked, session in await session.reply(asked.id, body: Data("\(asked.body == body)".utf8)) }
        #expect(try await link.send(Call(.post, "/files", body: body)).text == "true")
        #expect(world.computer.asked.count == 1)
        #expect(world.computer.my.withLock { $0.lines } == 2)
    }

    @Test func a_change_is_not_put_on_a_line_that_died_in_silence() async throws {
        var world = try await World()
        world.pace.stale = .zero
        let link = try await world.pair()
        await link.wake()
        // 줄은 살아 보이지만 아무것도 지나가지 않는다
        let calls = world.relay.calls
        world.relay.tap { [relay = world.relay] _, _, box in relay.calls == calls ? [] : [box] }
        #expect(try await link.send(Call(.post, "/pay", body: Data("{}".utf8))).text == "POST /pay")
        #expect(world.computer.asked.count == 1)
        await link.sleep()
    }

    // MARK: 끊긴 까닭

    @Test func a_forgotten_phone_stops_and_says_so() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.wake()
        await world.computer.forget()
        try await link.becomes(.apart(.forgotten))
        await #expect(throws: Fault.unpaired) { try await link.send(Call(.get, "/x")) }
        let calls = world.relay.calls
        try await Task.sleep(for: .milliseconds(600))
        await #expect(throws: Fault.unpaired) { try await link.send(Call(.get, "/x")) }
        #expect(world.relay.calls == calls)
        #expect(!world.vault.all().isEmpty)
        await link.sleep()
    }

    @Test func a_phone_forgotten_while_away_learns_it_when_it_comes_back() async throws {
        let world = try await World()
        try await world.pair().sleep()
        world.computer.my.withLock { $0.devices = [] }
        let link = try world.reopen()
        await link.wake()
        try await link.becomes(.apart(.forgotten))
        await link.sleep()
    }

    @Test func it_connects_by_itself_when_the_computer_comes_back() async throws {
        var world = try await World()
        world.pace.hope = .seconds(30)
        try await world.pair().sleep()
        world.relay.my.withLock { $0.refuse = 4004 }
        let link = try world.reopen()
        await link.wake()
        try await link.becomes(.apart(.computerOff))
        let start = ContinuousClock.now
        await #expect(throws: Fault.away) { try await link.send(Call(.get, "/x")) }
        #expect(.now - start < .seconds(3), "컴퓨터가 꺼졌으면 기다리게 하지 않는다")
        try await Task.sleep(for: .milliseconds(600))
        let calls = world.relay.calls
        try await Task.sleep(for: .milliseconds(900))
        #expect((1...3).contains(world.relay.calls - calls), "가끔만 두드려야 한다: \(world.relay.calls - calls)")
        world.relay.my.withLock { $0.refuse = nil }
        try await link.becomes(.connected(.relay))
        await link.sleep()
    }

    @Test func a_computer_that_reconnected_to_the_relay_is_tried_again_at_once() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.wake()
        for phone in world.relay.my.withLock({ $0.phones }) { await phone.close(4002) }
        try await wait { world.computer.my.withLock { $0.lines } == 2 }
        try await link.becomes(.connected(.relay))
        await link.sleep()
    }

    @Test func a_wrong_clock_is_told_from_a_dead_relay() {
        #expect(End(.tls(errSSLCertExpired)) == .clock && End(.tls(errSSLCertNotYetValid)) == .clock)
        #expect(End(.tls(errSSLHostNameMismatch)) == .gone && End(.posix(.ECONNREFUSED)) == .gone)
    }

    // MARK: 켜고 끄기

    @Test func a_sleeping_app_closes_and_wakes_again() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.wake()
        world.computer.answer { asked, session in
            try? await Task.sleep(for: .milliseconds(150))
            await session.reply(asked.id, body: Data("끝까지".utf8))
        }
        let asking = Task { try await link.send(Call(.post, "/last")).text }
        try await wait { world.computer.asked.count == 1 }
        await link.sleep()
        #expect(try await asking.value == "끝까지")
        #expect(await link.state == .resting)
        try await wait { world.computer.sessions.isEmpty }
        let calls = world.relay.calls
        try await Task.sleep(for: .milliseconds(400))
        #expect(world.relay.calls == calls)
        await link.wake()
        try await link.becomes(.connected(.relay))
        await link.sleep()
    }

    @Test func without_waking_it_connects_only_for_the_request() async throws {
        let world = try await World()
        try await world.pair().sleep()
        let link = try world.reopen()
        #expect(await link.state == .resting)
        #expect(try await link.send(Call(.get, "/x")).status == 200)
        try await link.becomes(.resting)
        try await wait { world.computer.sessions.isEmpty }
    }

    @Test func a_dropped_link_closes_its_line() async throws {
        let world = try await World()
        var link: LinkTransport? = try await world.pair()
        await link?.wake()
        #expect(world.computer.sessions.count == 1)
        link = nil
        try await wait { world.computer.sessions.isEmpty }
    }

    @Test func the_screen_hears_every_turn() async throws {
        let world = try await World()
        try await world.pair().sleep()
        let link = try world.reopen()
        var states = link.states().makeAsyncIterator()
        #expect(await states.next() == .resting)
        await link.wake()
        #expect(await states.next() == .connecting)
        #expect(await states.next() == .connected(.relay))
        await world.computer.forget()
        #expect(await states.next() == .apart(.forgotten))
        await link.sleep()
        #expect(await states.next() == .resting)
    }
}
