import Foundation
import PlopData
import Testing
@testable import PlopLink

@Suite(.serialized, .timeLimit(.minutes(1))) struct PairTests {
    @Test func pairing_connects_and_remembers_the_computer() async throws {
        let world = try await World()
        let link = try await world.pair()
        #expect(await link.state == .connected(.relay))
        #expect(try await link.send(Call(.get, "/state")).text == "GET /state")
        let kept = try #require(world.vault.all().first)
        #expect(kept.name == "시험 컴퓨터" && kept.family == "mini" && kept.id == Computer.id(of: world.computer.me.publicKey.rawRepresentation))
        let hello = try #require(world.computer.my.withLock { $0.greetings.first })
        #expect(hello["name"] == "시험 폰" && hello["kind"] == "ios" && hello["lang"] == "ko" && hello["app"] == "1.0")
        #expect(world.computer.my.withLock { $0.devices } == [kept.device])
    }

    @Test func the_ticket_is_shown_only_when_pairing() async throws {
        let world = try await World()
        try await world.pair().sleep()
        _ = try await world.reopen().send(Call(.get, "/state"))
        #expect(world.computer.my.withLock { $0.greetings.map { $0["pair"] != nil } } == [true, false])
    }

    @Test func an_old_or_used_ticket_is_refused_and_nothing_is_kept() async throws {
        let world = try await World()
        let qr = world.computer.qr(relay: world.relay.port)
        world.computer.my.withLock { $0.word = "다른 표가 열려 있다" }
        await #expect(throws: Trouble.expired) {
            try await LinkTransport.pair(Ticket(qr), as: phone, vault: world.vault, pace: .quick, senses: world.weather.senses)
        }
        #expect(world.vault.all().isEmpty)
    }

    @Test func a_ticket_with_another_computers_key_is_called_a_stranger() async throws {
        let world = try await World()
        let other = FakeComputer()
        let real = world.computer.me.publicKey.rawRepresentation.base64URL
        let qr = world.computer.qr(relay: world.relay.port).replacingOccurrences(of: real, with: other.me.publicKey.rawRepresentation.base64URL)
        await #expect(throws: Trouble.stranger) {
            try await LinkTransport.pair(Ticket(qr), as: phone, vault: world.vault, pace: .quick, senses: world.weather.senses)
        }
        #expect(world.vault.all().isEmpty)
    }

    @Test(arguments: [("too-many-devices", Trouble.full), ("unknown-device", .forgotten), ("pair-expired", .expired), ("무언가 새로운 까닭", .version)])
    func the_computers_reason_is_passed_on(_ why: String, _ trouble: Trouble) async throws {
        let world = try await World()
        world.computer.my.withLock { $0.refuse = why }
        await #expect(throws: trouble) { try await world.pair() }
    }

    @Test func a_computer_that_speaks_another_version_is_called_so() async throws {
        let world = try await World()
        world.computer.my.withLock { $0.extra = ["v": 2] }
        await #expect(throws: Trouble.version) { try await world.pair() }
    }

    @Test func a_computer_that_is_off_and_a_relay_that_is_gone_are_told_apart() async throws {
        let world = try await World()
        world.relay.my.withLock { $0.computers = [:] }
        await #expect(throws: Trouble.computerOff) { try await world.pair() }
        world.relay.stop()
        await #expect(throws: Trouble.relayDown) { try await world.pair() }
    }

    @Test func a_ticket_whose_answer_was_lost_still_pairs() async throws {
        let world = try await World()
        world.relay.tap { [relay = world.relay] side, count, box in
            guard side == .down, count == 0 else { return [box] }
            relay.cut()
            return []
        }
        let link = try await world.pair()
        #expect(await link.state == .connected(.relay))
        #expect(world.computer.my.withLock { $0.devices.count } == 1)
    }

    @Test func two_computers_live_side_by_side() async throws {
        let (first, second) = (try await World(), try await World())
        let one = try await first.pair()
        let two = try await LinkTransport.pair(
            Ticket(second.computer.qr(relay: second.relay.port)), as: phone, vault: first.vault, pace: .quick, senses: second.weather.senses)
        #expect(first.vault.all().count == 2)
        #expect(Set(first.vault.all().map(\.secret)).count == 2)
        second.computer.answer { asked, session in await session.reply(asked.id, body: Data("둘째".utf8)) }
        #expect(try await one.send(Call(.get, "/x")).text == "GET /x")
        #expect(try await two.send(Call(.get, "/x")).text == "둘째")
        try await two.unpair()
        #expect(first.vault.all().map(\.id) == [await one.computer.id])
    }

    @Test func pairing_again_after_being_forgotten_is_the_same_phone() async throws {
        let world = try await World()
        let link = try await world.pair()
        let device = await link.computer.device
        await world.computer.forget()
        try await link.becomes(.apart(.forgotten))
        let again = try await world.pair()
        #expect(await again.computer.device == device)
        #expect(try await again.send(Call(.get, "/x")).status == 200)
        #expect(world.vault.all().count == 1)
    }

    @Test func what_the_computer_says_about_itself_is_remembered() async throws {
        let world = try await World()
        world.computer.my.withLock {
            $0.extra = ["mac": "새 이름\u{202E}", "mac_family": "book-air", "lan": ["192.168.0.9:47821", "8.8.8.8:1"], "relay": "http://127.0.0.1:\(world.relay.port)/"]
        }
        _ = try await world.pair()
        let kept = try #require(world.vault.all().first)
        #expect(kept.name == "새 이름" && kept.family == "book-air")
        #expect(kept.spots.map(\.description) == ["192.168.0.9:47821"])
    }
}
