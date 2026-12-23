import CryptoKit
import Foundation
import PlopData
import Testing
@testable import PlopLink

/// 컴퓨터가 하는 대로 알림을 잠근다.
private func seal(_ json: String, key: String) throws -> [AnyHashable: Any] {
    let key = SymmetricKey(data: try #require(Data(base64URL: key)))
    let box = try ChaChaPoly.seal(Data(json.utf8), using: key, authenticating: Data("plop-push/1".utf8))
    return ["e": box.combined.base64URL, "aps": ["alert": ["loc-key": "PLOP_PUSH_BODY"]], "nav": "/중계가 끼워 넣은 것"]
}

@Suite(.serialized, .timeLimit(.minutes(1))) struct PushTests {
    private let token = Data((0..<32).map { UInt8($0) })

    @Test func turning_it_on_registers_and_tells_the_computer() async throws {
        let world = try await World()
        let link = try await world.pair()
        try await link.pushOn(token, sandbox: true)
        let box = try #require(world.relay.my.withLock { $0.boxes.first })
        #expect(box.value["token"] == token.map { String(format: "%02x", $0) }.joined() && box.value["env"] == "sandbox")
        let told = try #require(world.computer.my.withLock { $0.pushed.last })
        #expect(told["t"] == "push" && told["push_id"] == box.key && told["url"] == "http://127.0.0.1:\(world.relay.port)")

        let note = Sealed.open(try seal(#"{"title":"새 결과","body":"다 됐어요","data":{"nav":"/job/3","n":[1,2.5,null],"category":"ask","sound":"plop.caf"}}"#, key: told["key"]!), with: world.vault)
        #expect(note.title == "새 결과" && note.body == "다 됐어요" && note.category == "ask" && note.sound == "plop.caf")
        #expect(note.computer == world.vault.all().first?.id)
        #expect(note.data["nav"]?.text == "/job/3")
        #expect(note.userInfo["nav"] as? String == "/job/3" && note.userInfo["computer"] as? String == note.computer)
    }

    @Test func a_note_that_does_not_open_says_only_that_there_is_news() async throws {
        let world = try await World()
        let link = try await world.pair()
        try await link.pushOn(token, sandbox: false)
        let other = Data(repeating: 3, count: 32).base64URL
        for info in [try seal(#"{"title":"가짜","body":"가짜"}"#, key: other), ["e": "!!"], ["e": ""], [:], ["title": "봉투 밖의 글"]] {
            let note = Sealed.open(info, with: world.vault)
            #expect(note == Sealed.fallback)
            #expect(note.title == "plop" && note.body == "새 소식이 있어요" && note.userInfo.isEmpty)
        }
    }

    @Test func every_computer_has_its_own_envelope() async throws {
        let (first, second) = (try await World(), try await World())
        let one = try await first.pair()
        let two = try await LinkTransport.pair(
            Ticket(second.computer.qr(relay: second.relay.port)), as: phone, vault: first.vault, pace: .quick, senses: second.weather.senses)
        try await one.pushOn(token, sandbox: false)
        try await two.pushOn(token, sandbox: false)
        let keys = [first, second].compactMap { $0.computer.my.withLock { $0.pushed.last?["key"] } }
        #expect(Set(keys).count == 2)
        #expect(Sealed.open(try seal(#"{"title":"하나"}"#, key: keys[0]), with: first.vault).computer == (await one.computer.id))
        #expect(Sealed.open(try seal(#"{"title":"둘"}"#, key: keys[1]), with: first.vault).computer == (await two.computer.id))
    }

    @Test func a_new_token_keeps_the_place_and_a_lost_place_is_made_anew() async throws {
        let world = try await World()
        let link = try await world.pair()
        try await link.pushOn(token, sandbox: false)
        let first = try #require(world.relay.my.withLock { $0.boxes.keys.first })
        try await link.pushOn(Data([1, 2, 3]), sandbox: false)
        #expect(world.relay.my.withLock { $0.boxes } == [first: ["token": "010203", "env": "production", "secret": "s-" + first, "push_id": first]])
        world.relay.my.withLock { $0.boxes = [:] }
        try await link.pushOn(token, sandbox: false)
        let second = try #require(world.relay.my.withLock { $0.boxes.keys.first })
        #expect(second != first)
        #expect(world.computer.my.withLock { $0.pushed.last?["push_id"] } == second)
        #expect(world.vault.all().first?.mail?.id == second)
    }

    @Test func a_line_that_closed_while_the_relay_was_slow_is_opened_again() async throws {
        var world = try await World()
        world.pace.linger = .milliseconds(100)
        let link = try await world.pair()
        world.relay.my.withLock { $0.late = .milliseconds(600) }  // 쉬는 앱의 줄은 그 사이 닫힌다
        try await link.pushOn(token, sandbox: false)
        #expect(world.computer.my.withLock { ($0.lines, $0.pushed.count) } == (2, 1))
    }

    @Test func the_computer_is_told_again_when_the_line_breaks_midway() async throws {
        let world = try await World()
        let link = try await world.pair()
        world.relay.tap { [relay = world.relay] side, count, box in
            guard side == .up, count == 1 else { return [box] }
            relay.cut()
            return []
        }
        try await link.pushOn(token, sandbox: false)
        #expect(world.computer.my.withLock { ($0.lines, $0.pushed.count) } == (2, 1))
    }

    @Test func a_resting_app_closes_its_line_only_after_the_computer_has_answered() async throws {
        var world = try await World()
        world.pace.linger = .milliseconds(100)
        let link = try await world.pair()
        world.computer.my.withLock { $0.late = .milliseconds(600) }
        try await link.pushOn(token, sandbox: false)
        #expect(world.computer.my.withLock { $0.pushed.count } == 1)
        try await link.becomes(.resting)
        try await wait { world.computer.sessions.isEmpty }
    }

    @Test func a_computer_that_lost_the_place_is_told_again() async throws {
        let world = try await World()
        let link = try await world.pair()
        try await link.pushOn(token, sandbox: false)
        await link.sleep()
        let next = try world.reopen()
        await next.wake()
        try await wait { world.computer.my.withLock { $0.pushed.count } == 2 }
        await next.sleep()
        world.computer.my.withLock { $0.extra = ["push": true] }
        await next.wake()
        try await next.becomes(.connected(.relay))
        try await Task.sleep(for: .milliseconds(100))
        #expect(world.computer.my.withLock { $0.pushed.count } == 2)
        await next.sleep()
    }

    @Test func a_relay_without_push_hands_over_to_the_backup() async throws {
        let world = try await World()
        world.relay.my.withLock { $0.noPush = true }
        let link = try await world.pair()
        await #expect { try await link.pushOn(token, sandbox: false) } throws: {
            guard case Fault.refused(501, _) = $0 else { return false }
            return true
        }
        let backup = try await FakeRelay()
        try await link.pushOn(token, sandbox: false, backup: URL(string: "http://127.0.0.1:\(backup.port)"))
        #expect(world.computer.my.withLock { $0.pushed.last?["url"] } == "http://127.0.0.1:\(backup.port)")
        #expect(backup.my.withLock { $0.boxes.count } == 1)
    }

    @Test func notes_follow_the_computer_to_another_relay() async throws {
        let world = try await World()
        let link = try await world.pair()
        try await link.pushOn(token, sandbox: false)
        await link.sleep()
        let next = try await FakeRelay(world.computer)
        world.computer.my.withLock { $0.extra = ["relay": "http://127.0.0.1:\(next.port)", "push": true] }
        try await link.pushOn(token, sandbox: false)
        #expect(world.vault.all().first?.relay.url.port == Int(next.port))
        #expect(world.relay.my.withLock { $0.boxes.isEmpty } && next.my.withLock { $0.boxes.count } == 1)
        #expect(world.computer.my.withLock { $0.pushed.last?["url"] } == "http://127.0.0.1:\(next.port)")
    }

    @Test func turning_it_off_clears_the_relay_the_computer_and_the_phone() async throws {
        let world = try await World()
        let link = try await world.pair()
        try await link.pushOn(token, sandbox: false)
        try await link.pushOff()
        #expect(world.relay.my.withLock { $0.boxes.isEmpty })
        #expect(world.computer.my.withLock { $0.pushed.last?["t"] } == "push_off")
        #expect(world.vault.all().first?.mail == nil)
    }

    @Test func unpairing_leaves_nothing_behind() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.wake()
        try await link.pushOn(token, sandbox: false)
        try await link.unpair()
        #expect(world.vault.all().isEmpty)
        #expect(world.relay.my.withLock { $0.boxes.isEmpty })
        #expect(world.computer.my.withLock { $0.pushed.last?["t"] } == "push_off")
        try await wait { world.computer.sessions.isEmpty }
        #expect(await link.state == .resting)
    }

    @Test func unpairing_works_while_the_computer_is_off() async throws {
        let world = try await World()
        let link = try await world.pair()
        await link.sleep()
        world.relay.my.withLock { $0.refuse = 4004 }
        try await link.unpair()
        #expect(world.vault.all().isEmpty)
    }

    @Test func two_calls_at_once_end_with_one_matching_key() async throws {
        let world = try await World()
        let link = try await world.pair()
        async let one: Void = link.pushOn(token, sandbox: false)
        async let two: Void = link.pushOn(Data([9]), sandbox: false)
        _ = try await (one, two)
        #expect(world.relay.my.withLock { $0.boxes.count } == 1)
        #expect(world.computer.my.withLock { $0.pushed.last?["key"] } == world.vault.all().first?.mail?.key.base64URL)
    }
}
