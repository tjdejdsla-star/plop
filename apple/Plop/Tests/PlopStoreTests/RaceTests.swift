import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 여러 AI 로 견주기, 답 멈추기, 말 옮기기, 다른 컴퓨터에 맡기기.
@Suite struct RaceTests {
    private static func lane(_ job: Int, _ name: String, _ more: [String: JSON]) -> JSON {
        var all: [String: JSON] = ["job": .int(job), "round": 1, "t": "소개 글 쓰기", "race": ["group": "r1", "label": .string(name), "engine": .string(name.lowercased())]]
        all.merge(more) { $1 }
        return .object(all)
    }

    private static let racing: JSON = [
        "id": 1, "title": "소개 글", "phase": "run",
        "items": [
            ["kind": "talk", "id": 3, "who": "me", "text": "소개 글을 써 줘", "at": 1_792_000_001],
            lane(2, "Codex", ["kind": "step", "s": "c", "at": 1_792_000_002, "now": "초안을 쓰고 있어요"]),
            lane(1, "Claude", ["kind": "result", "latest": true, "head": "한 장으로 정리했어요", "at": 1_792_000_009]),
        ],
    ]

    private func open(_ talk: JSON) async throws -> (Plop, FakeTransport, OpenChat, Task<Void, Never>) {
        let (plop, fake) = try await joined([:], answers: ["/threads/1": talk])
        let chat = plop.threads.open(1)
        let watching = Task { await chat.watch() }
        try await until("열린다") { !chat.items.isEmpty }
        return (plop, fake, chat, watching)
    }

    @Test func racing_jobs_share_one_card() async throws {
        let (plop, fake, chat, watching) = try await open(Self.racing)
        defer { watching.cancel() }
        guard case .race(let race) = chat.items.last else { return #expect(Bool(false), "\(chat.items)") }
        #expect(chat.items.map(\.id) == ["day:" + (chat.items.first?.id.dropFirst(4) ?? ""), "talk:3", "race:r1"])
        #expect(race.lanes.map(\.name) == ["Claude", "Codex"] && race.lanes.map(\.state) == [.done, .going])
        #expect(race.lanes.map(\.line) == ["한 장으로 정리했어요", "초안을 쓰고 있어요"])
        #expect(chat.racing == [2] && chat.going == 2)
        plop.cancel(race: chat.racing)
        try await until("하는 중인 것만 멈춘다") { fake.calls(.post).contains { $0.path == "/jobs/2/cancel" } }
        #expect(!fake.calls(.post).contains { $0.path == "/jobs/1/cancel" })
    }

    @Test func two_rivals_go_to_the_race_and_are_used_once() async throws {
        let (plop, fake) = try await joined([:], answers: ["/race": ["talk": ["id": 7, "reply_id": 8], "thread": 4, "parts": [["id": 1], ["id": 2]]]])
        let pen = plop.pens[.home]
        pen.text = "소개 글을 써 줘"
        pen.rivals = [Engines.Seat(engine: "claude"), Engines.Seat(engine: "gemini", model: "pro")]
        let line = try #require(pen.take())
        #expect(pen.rivals.isEmpty)
        plop.send(line)
        try await until("새 스레드로 이어진다") { plop.landed[line.id] == 4 }
        let sent = body(fake.calls(.post).last { $0.path == "/race" })
        #expect(sent["engines"].texts == ["claude", "gemini:pro"] && sent["engine"] == .null)
        pen.text = "하나만"
        pen.rivals = [Engines.Seat(engine: "claude")]
        #expect(pen.take()?.race == nil, "하나는 견주기가 아니다")
    }

    @Test func a_new_thread_asks_for_one_even_for_a_question() async throws {
        let (plop, fake) = try await joined([:], answers: ["/capture": ["talk": ["id": 7], "thread": 9]])
        plop.pens[.new()].text = "내일 비가 와?"
        let line = try #require(plop.pens[.new()].take())
        plop.send(line)
        try await until("물음도 스레드가 된다") { plop.landed[line.id] == 9 }
        #expect(body(fake.calls(.post).last { $0.path == "/capture" })["new"] == true)
        plop.pens[.home].text = "내일 비가 와?"
        #expect(plop.pens[.home].take()?.isNew == nil)
    }

    @Test func a_line_another_computer_took_opens_nothing_here() async throws {
        let (plop, fake) = try await joined(
            ["macs": [["name": "거실", "online": true, "running": 1]]], answers: ["/capture": ["mac": "거실", "talk": ["id": 7], "thread": 9]])
        #expect(plop.work.peers.map(\.name) == ["거실"])
        let pen = plop.pens[.new()]
        (pen.text, pen.mac) = ("정리해 줘", "거실")
        let line = try #require(pen.take())
        #expect(pen.mac == nil)
        plop.send(line)
        try await until("거실이 받았다") { plop.handed[line.id] == "거실" }
        #expect(plop.landed[line.id] == nil && plop.home.unsent.isEmpty && plop.word?.text.contains("거실") == true)
        #expect(body(fake.calls(.post).last { $0.path == "/capture" })["mac"] == "거실")
    }

    @Test func an_answer_being_written_can_be_stopped_and_a_line_moved() async throws {
        let talk: JSON = [
            "id": 1, "title": "이야기", "phase": "run",
            "items": [
                ["kind": "talk", "id": 3, "who": "me", "text": "알려 줘", "at": 1_792_000_001],
                ["kind": "talk", "id": 4, "who": "plop", "text": "", "done": false, "at": 1_792_000_002],
            ],
        ]
        let (plop, fake, chat, watching) = try await open(talk)
        defer { watching.cancel() }
        #expect(chat.answering == 4 && chat.going == nil)
        plop.stop(talk: 4)
        try await until("멈춘다") { fake.calls(.post).contains { $0.path == "/talk/4/stop" } }
        fake.answer("/talk/3/move", ["ok": true, "thread": 6, "from": 1])
        #expect(await plop.move(talk: 3, from: 1, to: nil) == 6)
        #expect(body(fake.calls(.post).last { $0.path == "/talk/3/move" })["new"] == true)
        fake.refuse("/talk/3/move", 409, "답이 끝나면 옮길 수 있어요.")
        #expect(await plop.move(talk: 3, from: 1, to: 6) == nil && plop.word?.text == "답이 끝나면 옮길 수 있어요.")
    }

    @Test func unsent_lines_from_the_version_before_are_still_read() throws {
        var old = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(Line("앞에서 쓴 말"))) as? [String: Any])
        for key in ["race", "isNew", "mac"] { old[key] = nil }
        let line = try JSONDecoder().decode(Line.self, from: JSONSerialization.data(withJSONObject: old))
        #expect(line.text == "앞에서 쓴 말" && line.race == nil)
    }
}
