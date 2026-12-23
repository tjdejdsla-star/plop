import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 설정의 뒤쪽(도구, 키, 기기, 저장 공간, 지운 것)을 누르면 먼저 보이고, 안 되면 까닭과 함께 되돌아간다.
@Suite struct GearActTests {
    private let keys: JSON = ["keys": [["name": "weather", "hosts": ["api.example.com"], "limit": 0]], "can_write": true]
    private let services: JSON = [
        "items": [["kind": "calendar", "state": "on"], ["kind": "mail", "state": "paused"], ["kind": "drive", "state": "off"]]
    ]

    private func opened<Value>(_ shelf: Shelf<Value>) async throws -> Task<Void, Never> {
        let watching = Task { await shelf.watch() }
        try await until("자료가 온다") { shelf.value != nil }
        return watching
    }

    @Test func a_refused_key_says_why_and_the_value_stays_nowhere() async throws {
        let (plop, fake) = try await joined([:], answers: ["/keybox": keys])
        let watching = try await opened(plop.gear.keys)
        defer { watching.cancel() }
        fake.refuse("/keybox", 400, "이름은 영어로 적어 주세요.")
        let problem = await plop.put(key: "날씨", value: "made-up", hosts: [])
        #expect(problem == "이름은 영어로 적어 주세요." && plop.word == nil)
        #expect(!String(describing: plop.gear.keys.value).contains("made-up"))
    }

    @Test func a_rule_of_a_key_changes_at_once() async throws {
        let (plop, fake) = try await joined([:], answers: ["/keybox": keys])
        let watching = try await opened(plop.gear.keys)
        defer { watching.cancel() }
        fake.slow(.milliseconds(100))
        plop.set(key: "weather", .limit(50))
        plop.set(key: "weather", .ask(.once))
        #expect(plop.gear.keys.value?.keys.first?.limit == 50 && plop.gear.keys.value?.keys.first?.ask == .once)
        try await until("보낸다") { fake.calls(.post).count == 2 }
        #expect(body(fake.calls(.post).first)["name"].text == "weather")
    }

    @Test func pausing_one_service_keeps_the_others_paused() async throws {
        let (plop, fake) = try await joined([:], answers: ["/connectors": services])
        let watching = try await opened(plop.gear.connectors)
        defer { watching.cancel() }
        plop.set(connector: try #require(plop.gear.connectors.value?.first), on: false)
        #expect(plop.gear.connectors.value?.map(\.state) == [.paused, .paused, .off])
        try await until("보낸다") { fake.calls(.post).count == 1 }
        #expect(body(fake.calls(.post).first)["off"].texts == ["calendar", "mail"])
    }

    @Test func turning_slack_on_does_not_touch_telegram() async throws {
        let (plop, fake) = try await joined(
            [:], answers: ["/channels/telegram/link": ["linked": true, "on": false], "/channels/slack/link": ["linked": true, "on": false]])
        let first = try await opened(plop.gear.telegram), second = try await opened(plop.gear.slack)
        defer { for one in [first, second] { one.cancel() } }
        plop.set(messenger: .slack, on: true)
        #expect(plop.gear.slack.value?.isOn == true && plop.gear.telegram.value?.isOn == false)
        try await until("보낸다") { fake.calls(.post).map(\.path) == ["/channels/slack"] }
    }

    @Test func a_deleted_tool_can_be_taken_back_before_it_is_sent() async throws {
        let (plop, fake) = try await joined([:], answers: ["/extend": ["items": [["id": "bundle:maps", "kind": "mcp", "name": "maps"]]]])
        let watching = try await opened(plop.gear.tools)
        defer { watching.cancel() }
        plop.delete(tool: try #require(plop.gear.tools.value?.tools.first))
        #expect(plop.gear.tools.value?.tools.isEmpty == true && fake.calls(.post).isEmpty)
        plop.undo()
        #expect(plop.gear.tools.value?.tools.count == 1)
    }

    @Test func what_is_erased_leaves_the_list_and_a_refusal_brings_it_back() async throws {
        let trash: JSON = ["threads": [["id": 7, "title": "하나", "left_days": 3], ["id": 8, "title": "둘", "left_days": 9]]]
        let (plop, fake) = try await joined([:], answers: ["/trash": trash])
        let watching = try await opened(plop.threads.trash)
        defer { watching.cancel() }
        fake.refuse("/trash/purge", 409, "아직 도는 일이 있어요.")
        plop.erase(try #require(plop.threads.trash.value?.rows.first))
        #expect(plop.threads.trash.value?.rows.map(\.key) == ["8"])
        try await until("되돌아온다") { plop.word?.text == "아직 도는 일이 있어요." }
        #expect(plop.threads.trash.value?.rows.map(\.key) == ["7", "8"])
    }

    @Test func a_spent_shelf_is_fetched_again_when_seen() async throws {
        let (plop, fake) = try await joined([:], answers: ["/storage": ["disk": ["free": 50, "total": 100]]])
        let watching = try await opened(plop.gear.storage)
        watching.cancel()
        fake.answer("/storage", ["disk": ["free": 10, "total": 100]])
        plop.gear.storage.expire()
        let again = Task { await plop.gear.storage.watch() }
        defer { again.cancel() }
        try await until("새로 온다") { plop.gear.storage.value?.free == 10 }
    }
}
