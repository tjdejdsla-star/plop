import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 설정의 앞쪽(AI, 권한, 기억)을 누르면 먼저 보이고, 안 되면 되돌아간다.
@Suite struct SettingActTests {
    private let engines: JSON = [
        "engines": [["name": "claude", "label": "Claude"], ["name": "gemini", "label": "Gemini"]],
        "roles": ["work": [["engine": "claude"], ["engine": "gemini"]], "talk": [["engine": "claude"]], "plan": [["engine": "claude"]]],
    ]
    private let me: JSON = [
        "on": true, "learn": "auto", "undo": 0, "maybe": [["id": 9, "text": "고양이를 키워요"]],
        "items": [["id": 1, "text": "짧게", "pin": true], ["id": 2, "text": "아침형"]],
    ]

    private func opened<Value>(_ shelf: Shelf<Value>) async throws -> Task<Void, Never> {
        let watching = Task { await shelf.watch() }
        try await until("자료가 온다") { shelf.value != nil }
        return watching
    }

    @Test func the_last_ai_of_a_role_stays_on() async throws {
        let (plop, fake) = try await joined([:], answers: ["/engines": engines])
        let watching = try await opened(plop.settings.engines)
        defer { watching.cancel() }
        plop.set(engines: ["claude"], on: false)
        let roles = try #require(plop.settings.engines.value?.roles)
        #expect(roles[.work]?.map(\.engine) == ["claude", "gemini"] && roles[.talk]?.map(\.engine) == ["claude"])
        #expect(plop.word != nil)
        try await Task.sleep(for: .milliseconds(50))
        #expect(fake.calls(.post).isEmpty)
    }

    @Test func an_ai_turned_on_stands_last_in_every_role_and_only_once() async throws {
        let alone: JSON = ["engines": [["name": "claude"], ["name": "gemini"]], "roles": ["work": [["engine": "gemini"]]]]
        let (plop, fake) = try await joined([:], answers: ["/engines": alone])
        let watching = try await opened(plop.settings.engines)
        defer { watching.cancel() }
        fake.slow(.milliseconds(200))
        for _ in 0..<2 { plop.set(engines: ["claude"], on: true) }
        let roles = plop.settings.engines.value?.roles
        #expect(roles?[.work]?.map(\.engine) == ["gemini", "claude"] && roles?[.talk]?.map(\.engine) == ["claude"])
    }

    @Test func a_refused_switch_goes_back() async throws {
        let (plop, fake) = try await joined([:], answers: ["/engines": engines])
        let alone = [["engine": "claude"]] as JSON
        fake.answer("/engines", ["engines": engines["engines"], "roles": ["work": alone, "talk": alone, "plan": alone]], after: "/engines")
        let watching = try await opened(plop.settings.engines)
        defer { watching.cancel() }
        plop.set(engines: ["gemini"], on: false)
        #expect(plop.settings.engines.value?.roles[.work]?.count == 1)
        try await until("보낸다") { fake.calls(.post).count == 1 }
        await plop.commit()
        fake.refuse(try #require(fake.calls(.post).first?.path), 409, "AI 를 하나는 골라 주세요.")
        plop.set(engines: ["gemini"], on: true)
        try await until("까닭을 말한다") { plop.word?.text == "AI 를 하나는 골라 주세요." }
        try await until("되돌아온다") { plop.settings.engines.value?.roles[.work]?.count == 1 }
    }

    @Test func a_forgotten_fact_can_be_taken_back_before_it_is_sent() async throws {
        let (plop, fake) = try await joined([:], answers: ["/me": me])
        let watching = try await opened(plop.settings.me)
        defer { watching.cancel() }
        plop.forget(fact: try #require(plop.settings.me.value?.facts.last))
        #expect(plop.settings.me.value?.facts.map(\.id) == [1])
        #expect(fake.calls(.post).isEmpty && fake.calls(.delete).isEmpty)
        plop.undo()
        #expect(plop.settings.me.value?.facts.map(\.id) == [1, 2])
        try await Task.sleep(for: .milliseconds(50))
        #expect(fake.calls(.post).isEmpty && fake.calls(.delete).isEmpty)
    }

    @Test func a_new_fact_stands_after_the_pinned_ones() async throws {
        let (plop, fake) = try await joined([:], answers: ["/me": me])
        let watching = try await opened(plop.settings.me)
        defer { watching.cancel() }
        fake.slow(.milliseconds(200))
        plop.remember("견과류는 빼 줘")
        #expect(plop.settings.me.value?.facts.map(\.text) == ["짧게", "견과류는 빼 줘", "아침형"])
        plop.settle(maybe: try #require(plop.settings.me.value?.maybe.first), keep: true)
        #expect(plop.settings.me.value?.maybe.isEmpty == true && plop.settings.me.value?.facts.count == 4)
    }
}
