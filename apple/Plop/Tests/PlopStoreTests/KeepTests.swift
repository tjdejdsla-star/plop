import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 끊겨도 읽히는 지난 대화, 그리고 프로젝트 카드 안의 스레드에 한 것.
@Suite struct KeepTests {
    private static func talk(_ words: String) -> JSON {
        [
            "id": 12, "title": "여행", "phase": "run",
            "items": [
                ["kind": "talk", "id": 1, "who": "me", "text": "숙소 찾아 줘", "at": 1_792_000_001],
                ["kind": "talk", "id": 2, "who": "plop", "text": .string(words), "done": true, "at": 1_792_000_002],
                ["kind": "job", "id": 5, "title": "숙소 찾기", "status": "running", "at": 1_792_000_004],
            ],
        ]
    }

    /// 한 번 본 스레드를 남기고 앱을 끈 폴더.
    private func seen() async throws -> URL {
        let folder = scratch()
        let (plop, _) = try await joined([:], answers: ["/threads/12": Self.talk("바다 쪽이 좋아요")], keeping: folder)
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        try await until("열린다") { chat.items.count > 2 }
        watching.cancel()
        await plop.rest()
        return folder
    }

    @Test func a_thread_seen_before_is_readable_when_cut_off() async throws {
        let away = FakeTransport(state: [:])
        away.setAway(true)
        let plop = Plop(id: "test", name: "시험", over: away, keeping: try await seen())
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("남겨 둔 것이 보인다") { chat.items.contains { $0.id == "talk:2" } }
        #expect(chat.isRecalled && chat.chat?.title == "여행" && !chat.isGone)
        #expect(chat.going == nil, "지금도 도는지 모르는 일에 멈추기를 보이지 않는다")
    }

    @Test func what_the_computer_says_replaces_what_was_kept() async throws {
        let folder = try await seen()
        let (plop, _) = try await joined([:], answers: ["/threads/12": Self.talk("산 쪽이 좋아요")], keeping: folder)
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("새것이 온다") { !chat.items.isEmpty && !chat.isRecalled }
        #expect(chat.items.contains { $0.said?.text == "산 쪽이 좋아요" } && chat.going == 5)
    }

    @Test func the_same_words_still_wake_the_running_job() async throws {
        let folder = try await seen()
        let (plop, fake) = try await joined([:], answers: ["/threads/12": Self.talk("바다 쪽이 좋아요")], keeping: folder)
        fake.slow(.milliseconds(150))
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("먼저 남겨 둔 것") { chat.isRecalled && !chat.items.isEmpty }
        #expect(chat.going == nil)
        try await until("본체의 답이 같아도 멈추기가 선다") { chat.going == 5 }
    }

    @Test func a_thread_deleted_elsewhere_is_not_shown_from_the_shelf() async throws {
        let folder = try await seen()
        let (plop, _) = try await joined([:], answers: [:], keeping: folder)
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("없다고 한다") { chat.isGone }
        await plop.rest()
        #expect(!FileManager.default.fileExists(atPath: folder.appending(path: "threads/12.json").path))
    }

    @Test func only_the_latest_are_kept() throws {
        let folder = scratch()
        let keep = Keep(folder, most: 3)
        for id in 1...5 { keep.save(id, ["id": .int(id)]) }
        keep.flush()
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.path).count == 3)
        keep.erase()
        #expect(!FileManager.default.fileExists(atPath: folder.path))
    }

    @Test func a_thread_on_a_project_card_changes_there_too() async throws {
        let cards: JSON = [
            "projects": [
                ["name": "여행", "threads": [["id": 12, "title": "숙소", "phase": "done"], ["id": 13, "title": "비행기", "phase": "done"]]],
                ["name": "가게", "threads": []],
            ],
        ]
        let (plop, fake) = try await joined([:], answers: ["/projects/cards": cards])
        await plop.projects.cards.reload()
        fake.slow(.seconds(1))
        let threads = { plop.projects.cards.value?.first?.threads ?? [] }
        plop.rename(thread: 12, "바닷가 숙소")
        #expect(threads().first?.title == "바닷가 숙소")
        plop.move(threads: [13], to: "가게")
        #expect(threads().map(\.id) == [12])
        plop.delete(threads: [12])
        #expect(threads().isEmpty && plop.projects.cards.value?.count == 2)
    }

    @Test func a_moved_thread_can_be_brought_back() async throws {
        let bench: JSON = ["threads": [["id": 13, "title": "비행기", "project": "여행", "phase": "done"]]]
        let (plop, fake) = try await joined([:], answers: ["/workbench": bench])
        await plop.threads.bench.reload()
        let place = { plop.threads.bench.value?.first { $0.id == 13 }?.project }
        try #require(place() == "여행")
        plop.move(threads: [13], to: "가게")
        #expect(place() == "가게")
        try await until("어디로 갔는지 말한다") { plop.word?.kind == .undo }
        #expect(plop.word?.text.contains("비행기") == true && plop.word?.text.contains("가게") == true)
        plop.undo()
        try await until("되돌린다") { fake.calls(.post).count == 2 }
        #expect(fake.calls(.post)[1].path == "/threads/13/move" && body(fake.calls(.post)[1]) == ["project": "여행"])
    }
}
