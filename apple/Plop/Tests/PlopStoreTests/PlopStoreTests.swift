import Foundation
import PlopData
import Synchronization
import Testing
@testable import PlopStore

/// 될 때까지 기다린다. 얼마나 걸릴지 모르는 일을 정한 시간만큼 재우지 않으려고.
func until(_ what: Comment, within limit: Duration = .seconds(5), _ isTrue: () -> Bool) async throws {
    let end = ContinuousClock.now + limit
    while !isTrue() {
        try #require(ContinuousClock.now < end, what)
        try await Task.sleep(for: .milliseconds(2))
    }
}

/// 지어낸 본체에 이어 둔 plop.
func joined(_ state: JSON, answers: [String: JSON] = [:], keeping folder: URL? = nil) async throws -> (Plop, FakeTransport) {
    let fake = FakeTransport(state: state, answers: answers)
    let plop = Plop(id: "test", name: "시험", over: fake, keeping: folder)
    plop.wake()
    try await until("이어진다") { plop.reach == .live }
    return (plop, fake)
}

func scratch() -> URL { URL.temporaryDirectory.appending(path: "plop-store-tests/\(UUID().uuidString)") }

func body(_ call: Call?) -> JSON { call?.body.flatMap { JSON(reading: $0) } ?? .null }

@Suite struct SSETests {
    @Test func messages_are_told_apart_however_they_are_cut() {
        let text = "event: state\ndata: {\"a\":1}\n\n: 숨\n\nevent: part\r\ndata: 하나\r\ndata: 둘\r\n\r\ndata:셋\n\n"
        let whole = [
            SSE.Message(name: "state", data: Data("{\"a\":1}".utf8)), SSE.Message(name: "part", data: Data("하나\n둘".utf8)),
            SSE.Message(name: "message", data: Data("셋".utf8)),
        ]
        let bytes = Data(text.utf8)
        for size in 1...bytes.count {
            var lines = SSE()
            var out: [SSE.Message] = []
            var at = 0
            while at < bytes.count {
                out += lines.feed(bytes[at..<min(at + size, bytes.count)])
                at += size
            }
            #expect(out == whole, "\(size) 바이트씩")
        }
    }

    @Test func an_unfinished_message_waits() {
        var lines = SSE()
        #expect(lines.feed(Data("event: talk\ndata: {}".utf8)).isEmpty)
        #expect(lines.feed(Data("\n".utf8)).isEmpty)
        #expect(lines.feed(Data("\n".utf8)).count == 1)
    }
}

@Suite struct LiveTests {
    @Test func only_what_changed_is_changed() async throws {
        let (plop, fake) = try await joined([
            "jobs": [["id": 1, "title": "표", "status": "running"]], "talk": [["id": 1, "role": "me", "text": "표 만들어 줘", "at": "20:41", "day": "2026-12-23"]],
        ])
        #expect(plop.work.going.map(\.id) == [1])
        #expect(plop.home.rows.count == 2)
        let isRedrawn = Mutex(false)
        withObservationTracking { _ = plop.home.rows } onChange: { isRedrawn.withLock { $0 = true } }
        fake.push(["jobs": [["id": 1, "title": "표", "status": "done"]]])
        try await until("일이 끝난 것이 보인다") { plop.work.going.isEmpty }
        #expect(plop.work.jobs.first?.phase == .done)
        #expect(!isRedrawn.withLock { $0 })
        fake.push([:], gone: ["jobs"])
        try await until("사라진 칸은 빈다") { plop.work.jobs.isEmpty }
    }

    @Test func a_cut_line_is_joined_again_and_nothing_is_lost() async throws {
        let (plop, fake) = try await joined(["worker": "idle"])
        fake.setAway(true)
        try await until("끊긴 것을 안다") { plop.reach == .away }
        fake.setAway(false)
        fake.push(["worker": "paused"])
        try await until("다시 이어진다") { plop.reach == .live && plop.work.isPaused }
    }

    @Test func waking_does_not_wait_for_the_next_try() async throws {
        let (plop, fake) = try await joined([:])
        fake.setAway(true)
        try await until("끊긴 것을 안다") { plop.reach == .away }
        try await Task.sleep(for: .milliseconds(1200))
        fake.setAway(false)
        let start = ContinuousClock.now
        plop.wake()
        try await until("바로 이어진다") { plop.reach == .live }
        #expect(ContinuousClock.now - start < .milliseconds(200))
    }

    @Test func a_new_network_path_is_joined_again_without_waiting_for_silence() async throws {
        let (plop, fake) = try await joined([:])
        let joins = { fake.calls().filter { $0.path.hasPrefix("/events") }.count }
        plop.wake()
        try await Task.sleep(for: .milliseconds(30))
        #expect(joins() == 1)
        plop.wake(isNewPath: true)
        try await until("새로 잇는다") { joins() == 2 }
        fake.push(["worker": "paused"])
        try await until("새 줄로 듣는다") { plop.work.isPaused }
    }

    @Test func what_changed_while_the_line_was_cut_is_asked_again() async throws {
        let (plop, fake) = try await joined([:], answers: ["/workbench": ["items": [["id": 1, "title": "하나"]]]])
        let watching = Task { await plop.threads.bench.watch() }
        defer { watching.cancel() }
        try await until("줄이 보인다") { plop.threads.piles.first?.rows.count == 1 }
        // 짧게 끊긴 것은 화면이 모르게 다시 잇지만, 그 사이의 소식은 놓쳤다
        fake.answer("/workbench", ["items": [["id": 1, "title": "하나"], ["id": 2, "title": "둘"]]])
        fake.setAway(true)
        fake.setAway(false)
        try await until("다시 묻는다") { plop.threads.piles.first?.rows.count == 2 }
        #expect(plop.reach == .live)
    }

    @Test func an_answer_being_written_never_goes_backwards() async throws {
        let talk: JSON = [["id": 7, "role": "hub", "text": "", "done": false, "at": "20:41", "day": "2026-12-23"]]
        let (plop, fake) = try await joined(["talk": talk])
        #expect(plop.home.isThinking)
        fake.push("talk", ["id": 7, "text": "겨울 바다는"])
        try await until("글이 흘러온다") { plop.home.reply?.text == "겨울 바다는" }
        #expect(!plop.home.isThinking)
        fake.push(["worker": "paused"])
        try await until("다른 칸이 온다") { plop.work.isPaused }
        #expect(plop.home.reply?.text == "겨울 바다는")
        fake.push(["talk": [["id": 7, "role": "hub", "text": "겨울 바다는 조용해요", "done": true, "at": "20:41", "day": "2026-12-23"]]])
        try await until("다 쓴 글로 바뀐다") { plop.home.reply?.isDone == true }
        #expect(plop.home.reply?.text == "겨울 바다는 조용해요")
    }

    @Test func my_turn_is_one_number_everywhere() async throws {
        let (plop, _) = try await joined([
            "asks": [["id": 7, "kind": "명령", "job": ["id": 1]], ["id": 8, "kind": "파일", "job": ["id": 2]]],
            "msgs": [["id": 3, "text": "몇 시가 좋아요?", "status": "waiting"], ["id": 4, "text": "알려 드려요"]],
            "inbox": ["count": 3, "new": 2, "pending": [["id": 11, "title": "표", "phase": "me", "need": ["kind": "ask", "text": "실행할까요?", "ref": "ask:7"]]]],
        ])
        #expect(plop.work.count == 3 && plop.work.turns.map(\.id) == ["thread:11", "ask:8", "news:3"])
        #expect(plop.work.fresh == 2)
    }
}

@Suite struct CacheTests {
    @Test func the_last_thing_seen_is_there_before_the_computer_answers() async throws {
        let folder = scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let (first, _) = try await joined(
            ["jobs": [["id": 1, "title": "표", "status": "running"]]], answers: ["/workbench": ["items": [["id": 9, "title": "여행"]]]], keeping: folder)
        await first.threads.bench.reload()
        await first.rest()
        let away = FakeTransport()
        away.setAway(true)
        let second = Plop(id: "test", name: "시험", over: away, keeping: folder)
        #expect(second.work.jobs.map(\.title) == ["표"])
        #expect(second.threads.piles.first?.rows.map(\.title) == ["여행"])
        #expect(second.reach == .joining)
        #expect(Plop.last(in: folder).jobs.map(\.title) == ["표"])
    }

    @Test func a_dropped_store_leaves_no_line_open() async throws {
        weak var gone: Plop?
        do {
            let (plop, _) = try await joined(["worker": "idle"])
            gone = plop
        }
        try await until("가게가 사라진다") { gone == nil }
    }

    @Test func a_file_from_another_version_is_not_read() throws {
        let folder = scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appending(path: "last.json")
        try Data("plop seen 0\n{\"state\":{\"worker\":\"paused\"}}".utf8).write(to: file)
        #expect(Cache(file).state.isEmpty)
        try Data("plop seen 1\n{\"state\":{\"worker\":\"pau".utf8).write(to: file)
        #expect(Cache(file).state.isEmpty)
        try Data("plop seen 1\n{\"state\":{\"worker\":\"paused\"}}".utf8).write(to: file)
        #expect(Cache(file).state == ["worker": "paused"])
    }

    @Test func forgetting_a_computer_leaves_nothing_behind() async throws {
        let folder = scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let (plop, _) = try await joined(["worker": "idle"], keeping: folder)
        await plop.rest()
        #expect(FileManager.default.fileExists(atPath: folder.appending(path: "last.json").path))
        await plop.forget()
        #expect(!FileManager.default.fileExists(atPath: folder.appending(path: "last.json").path))
    }
}

@Suite struct SampleTests {
    @Test func the_preview_shows_every_kind_of_thing() async throws {
        let plop = Plop.sample
        try await until("이어진다") { plop.reach == .live }
        #expect(plop.work.jobs.map(\.phase.isOver) == [false, false, false, true])
        #expect(plop.work.count == 1 && plop.home.rows.count == 7 && plop.auto.bookings.count == 1)
        await plop.threads.bench.reload()
        #expect(plop.threads.piles.first?.rows.map(\.id) == [11, 12, 13, 14])
        let chat = plop.threads.open(11)
        await chat.detail.reload()
        #expect(chat.items.map(\.id) == ["day:\(Moment.day(.now))", "opened", "talk:3", "job:41:0"])
        await plop.memos.page.reload()
        await plop.projects.cards.reload()
        #expect(plop.memos.page.value?.items.count == 2 && plop.projects.cards.value?.count == 2)
    }
}
