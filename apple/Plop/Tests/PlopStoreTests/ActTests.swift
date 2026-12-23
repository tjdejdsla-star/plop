import Foundation
import PlopData
import Testing
@testable import PlopStore

@Suite struct ActTests {
    private let asks: JSON = ["asks": [["id": 7, "kind": "명령", "job": ["id": 1]]], "jobs": [["id": 1, "title": "표", "status": "running", "waiting": true]]]

    @Test func a_press_shows_at_once_and_is_sent_once() async throws {
        let (plop, fake) = try await joined(asks)
        fake.slow(.milliseconds(50))
        let ask = try #require(plop.work.turns.first)
        guard case .ask(let card) = ask else { return #expect(Bool(false)) }
        plop.answer(card, .allow(.once))
        #expect(plop.work.count == 0)
        #expect(plop.work.jobs.first?.phase == .working(now: nil))
        try await until("보낸다") { fake.calls(.post).count == 1 }
        #expect(fake.calls(.post)[0].path == "/ask/7" && body(fake.calls(.post)[0]) == ["allow": true, "scope": "once"])
        try await Task.sleep(for: .milliseconds(100))
        #expect(plop.work.count == 0 && plop.word == nil)
    }

    @Test func a_refused_press_comes_back_with_the_reason() async throws {
        let (plop, fake) = try await joined(asks)
        fake.refuse("/ask/7", 409, "이미 답했거나 없는 확인이에요.")
        guard case .ask(let card) = plop.work.turns.first else { return #expect(Bool(false)) }
        plop.answer(card, .deny)
        #expect(plop.work.count == 0)
        try await until("되돌아온다") { plop.work.count == 1 }
        #expect(plop.word?.text == "이미 답했거나 없는 확인이에요." && plop.word?.kind == .fault)
        #expect(plop.work.jobs.first?.phase == .asking)
    }

    @Test func news_that_comes_while_a_press_is_on_its_way_does_not_undo_it() async throws {
        let (plop, fake) = try await joined(asks)
        fake.slow(.milliseconds(80))
        guard case .ask(let card) = plop.work.turns.first else { return #expect(Bool(false)) }
        plop.answer(card, .deny)
        fake.push(["worker": "paused"])
        try await until("소식이 온다") { plop.work.isPaused }
        #expect(plop.work.count == 0)
    }
}

@Suite struct NewerNewsTests {
    @Test func a_press_never_hides_news_that_is_newer() async throws {
        let (plop, fake) = try await joined(["jobs": [["id": 1, "title": "표", "status": "failed"]]])
        fake.slow(.milliseconds(60))
        plop.retry(job: 1)
        #expect(plop.work.jobs.first?.phase == .waiting(why: nil))
        fake.push(["jobs": [["id": 1, "title": "표", "status": "running"]]])
        try await until("보낸다") { fake.calls(.post).count == 1 }
        try await Task.sleep(for: .milliseconds(120))
        #expect(plop.work.jobs.first?.phase == .working(now: nil))
    }

    @Test func news_that_left_just_before_does_not_bring_the_question_back() async throws {
        let ask: JSON = [["id": 7, "kind": "명령", "job": ["id": 1]]]
        let (plop, fake) = try await joined(["asks": ask, "jobs": [["id": 1, "title": "표", "status": "running", "waiting": true]]])
        guard case .ask(let card) = plop.work.turns.first else { return #expect(Bool(false)) }
        plop.answer(card, .deny)
        try await until("보낸다") { fake.calls(.post).count == 1 }
        try await Task.sleep(for: .milliseconds(20))
        // 받기 전의 모습을 담은 소식이 받았다는 답보다 늦게 온다
        fake.push(["asks": [["id": 7, "kind": "명령", "why": "표를 만들려고", "job": ["id": 1]]]])
        try await Task.sleep(for: .milliseconds(50))
        #expect(plop.work.count == 0)
        // 그래도 정말 다시 묻는 것이면 곧 보인다
        try await until("덧씌운 것을 걷는다") { plop.work.count == 1 }
    }

    /// 온전한 것이 오기 전에 답해도 마찬가지다.
    @Test(arguments: [true, false]) func an_answered_question_does_not_flash_back_in_an_open_thread(isLoaded: Bool) async throws {
        let need: JSON = [
            "kind": "ask", "text": "실행할까요?", "ref": "ask:7",
            "acts": [["id": "allow", "label": "허용", "call": ["path": "/ask/7", "body": ["allow": true]]]],
        ]
        let (plop, fake) = try await joined(
            ["inbox": ["pending": [["id": 12, "title": "표", "phase": "me", "need": need]]]],
            answers: ["/threads/12": ["id": 12, "title": "표", "phase": "me", "need": need, "items": []]])
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("열린다") { isLoaded ? chat.detail.value != nil : chat.chat?.need != nil }
        fake.slow(.milliseconds(40))
        fake.answer("/threads/12", ["id": 12, "title": "표", "phase": "run", "items": []], after: "/ask/7")
        let asked = try #require(chat.chat?.need)
        // 답하기 바로 앞에 물어본 것은 옛 물음을 들고 뒤늦게 온다
        chat.detail.refresh()
        plop.answer(asked, in: 12, with: asked.acts[0])
        var isSteady = true
        for _ in 0..<40 {
            isSteady = isSteady && chat.chat?.need == nil && chat.chat?.mark == .working && plop.work.count == 0
            try await Task.sleep(for: .milliseconds(4))
        }
        #expect(isSteady)
        #expect(fake.calls(.post).map(\.path) == ["/ask/7"])
        #expect(chat.detail.value?.chat.need == nil)
    }
}

@Suite struct UndoTests {
    private let bench: JSON = ["items": [["id": 1, "title": "하나", "phase": "done"], ["id": 2, "title": "둘", "phase": "done"]]]

    private func opened() async throws -> (Plop, FakeTransport, Task<Void, Never>) {
        let (plop, fake) = try await joined([:], answers: ["/workbench": bench])
        let watching = Task { await plop.threads.bench.watch() }
        try await until("줄이 보인다") { plop.threads.piles.first?.rows.count == 2 }
        return (plop, fake, watching)
    }

    @Test func a_deleted_thread_is_hidden_but_not_sent_while_it_can_be_undone() async throws {
        let (plop, fake, watching) = try await opened()
        defer { watching.cancel() }
        plop.delete(threads: [1])
        #expect(plop.threads.piles.first?.rows.map(\.id) == [2])
        #expect(plop.word?.kind == .undo)
        await plop.threads.bench.reload()
        #expect(plop.threads.piles.first?.rows.map(\.id) == [2])
        #expect(fake.calls(.post).isEmpty)
        plop.undo()
        #expect(plop.threads.piles.first?.rows.map(\.id) == [2, 1])
        #expect(plop.word == nil)
        try await Task.sleep(for: .milliseconds(50))
        #expect(fake.calls(.post).isEmpty)
    }

    @Test func closing_the_app_sends_what_was_waiting() async throws {
        let (plop, fake, watching) = try await opened()
        defer { watching.cancel() }
        plop.archive(threads: [1, 2])
        await plop.rest()
        #expect(fake.calls(.post).map(\.path) == ["/threads/bulk"])
        #expect(body(fake.calls(.post).first) == ["do": "archive", "ids": [1, 2]])
    }

    @Test func a_second_delete_sends_the_first() async throws {
        let (plop, fake, watching) = try await opened()
        defer { watching.cancel() }
        plop.delete(threads: [1])
        fake.answer("/workbench", ["items": [["id": 2, "title": "둘", "phase": "done"]]], after: "/threads/bulk")
        plop.delete(threads: [2])
        try await until("앞의 것을 보낸다") { fake.calls(.post).count == 1 }
        #expect(body(fake.calls(.post).first)["ids"] == [1])
        plop.undo()
        #expect(plop.threads.piles.first?.rows.map(\.id) == [2])
    }

    @Test func a_delete_that_is_refused_brings_the_row_back() async throws {
        let (plop, fake, watching) = try await opened()
        defer { watching.cancel() }
        fake.refuse("/threads/bulk", 409, "하는 중인 일이 있어요.")
        plop.delete(threads: [1])
        await plop.commit()
        #expect(plop.threads.piles.first?.rows.count == 2)
        #expect(plop.word?.text == "하는 중인 일이 있어요.")
    }
}

@Suite struct OutboxTests {
    @Test func a_line_shows_at_once_and_gives_way_to_the_real_one() async throws {
        let (plop, fake) = try await joined([:], answers: ["/capture": ["talk": ["id": 5, "reply_id": 6]]])
        plop.send(Line("표로 정리해 줘"))
        #expect(plop.home.rows.count == 1 && plop.home.isThinking)
        try await until("받았다") { if case .sending(let s) = plop.home.rows.last { s.state == .sent(talk: 5) } else { false } }
        fake.push(["talk": [["id": 5, "role": "me", "text": "표로 정리해 줘", "at": "20:41", "day": "2026-12-23"]]])
        try await until("본체의 말로 바뀐다") { plop.home.rows.last?.id == "talk:5" }
        #expect(plop.home.rows.count == 2)
    }

    @Test func what_was_written_while_away_is_sent_once_and_in_order() async throws {
        let folder = scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let (plop, fake) = try await joined([:], answers: ["/capture": ["talk": ["id": 5]]], keeping: folder)
        fake.setAway(true)
        plop.send(Line("하나"))
        plop.send(Line("둘"))
        try await until("기다린다") { plop.outbox.lines.map(\.state) == [.waiting, .waiting] }
        // 앱을 껐다 켜도 남아 있다
        await plop.rest()
        let again = Plop(id: "test", name: "시험", over: fake, keeping: folder)
        #expect(again.home.rows.count == 2)
        fake.setAway(false)
        again.wake()
        try await until("다 보낸다") { fake.calls(.post).count == 2 }
        #expect(fake.calls(.post).map { body($0)["text"] } == ["하나", "둘"])
        #expect(Set(fake.calls(.post).map { body($0)["rid"] }).count == 2)
        again.wake()
        try await Task.sleep(for: .milliseconds(50))
        #expect(fake.calls(.post).count == 2)
    }

    @Test func a_line_in_a_thread_stays_until_the_thread_shows_it() async throws {
        let (plop, fake) = try await joined([:], answers: ["/capture": ["talk": ["id": 5]], "/threads/12": ["id": 12, "title": "여행", "items": []]])
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("열린다") { chat.detail.value != nil }
        fake.answer("/threads/12", ["id": 12, "title": "여행", "items": [["kind": "talk", "id": 5, "who": "me", "text": "하나"]]], after: "/capture")
        fake.slow(.milliseconds(20))
        plop.send(Line("하나", thread: 12))
        #expect(chat.sending.count == 1 && plop.home.rows.isEmpty)
        try await until("본체의 말로 바뀐다") {
            #expect(chat.sending.count + chat.items.count >= 1)
            return chat.sending.isEmpty
        }
        #expect(chat.items.map(\.id) == ["talk:5"] && plop.outbox.lines.isEmpty)
    }

    @Test func news_that_beats_the_answer_leaves_no_double() async throws {
        let (plop, fake) = try await joined([:], answers: ["/capture": ["talk": ["id": 5]]])
        fake.slow(.milliseconds(40))
        plop.send(Line("하나"))
        fake.push(["talk": [["id": 5, "role": "me", "text": "하나", "at": "20:41", "day": "2026-12-23"]]])
        try await until("답도 온다") { plop.outbox.lines.isEmpty }
        #expect(plop.home.rows.map(\.id).last == "talk:5" && plop.home.rows.count == 2)
    }

    @Test func lines_to_one_place_go_one_after_another() async throws {
        let (plop, fake) = try await joined([:], answers: ["/capture": ["talk": ["id": 5]]])
        fake.slow(.milliseconds(60))
        plop.send(Line("하나"))
        plop.send(Line("둘"))
        plop.send(Line("다른 스레드에", thread: 12))
        try await Task.sleep(for: .milliseconds(30))
        #expect(Set(fake.calls(.post).map { body($0)["text"] }) == ["하나", "다른 스레드에"])
        try await until("뒤의 것도 간다") { fake.calls(.post).count == 3 }
        #expect(body(fake.calls(.post).last)["text"] == "둘")
    }

    @Test func a_line_the_computer_refuses_says_why_and_stays() async throws {
        let (plop, fake) = try await joined([:])
        fake.refuse("/capture", 400, "글이 너무 길어요.")
        plop.send(Line("긴 글"))
        try await until("안 된 것을 안다") { plop.outbox.lines.first?.state == .failed("글이 너무 길어요.") }
        fake.allow("/capture")
        plop.resend(plop.outbox.lines[0].id)
        try await until("다시 보낸다") { plop.outbox.lines.isEmpty }
    }
}

@Suite struct ShelfTests {
    @Test func a_hidden_shelf_asks_nothing() async throws {
        let (plop, fake) = try await joined(["memos": ["fresh": 1]], answers: ["/memos": ["items": [["id": 1, "title": "하나"]]]])
        fake.push(["memos": ["fresh": 2]])
        try await until("소식이 온다") { plop.memos.counts.fresh == 2 }
        #expect(!fake.calls().contains { $0.path.hasPrefix("/memos") })
        let watching = Task { await plop.memos.page.watch() }
        try await until("보이면 가져온다") { plop.memos.page.value?.items.count == 1 }
        fake.answer("/memos", ["items": [["id": 1, "title": "하나"], ["id": 2, "title": "둘"]]])
        fake.push(["memos": ["fresh": 3]])
        try await until("달라지면 다시 가져온다") { plop.memos.page.value?.items.count == 2 }
        watching.cancel()
        await watching.value
        let asked = fake.calls().count
        fake.push(["memos": ["fresh": 4]])
        try await until("소식이 온다") { plop.memos.counts.fresh == 4 }
        #expect(fake.calls().count == asked)
    }

    @Test func what_could_not_be_fetched_is_fetched_when_the_line_is_back() async throws {
        let (plop, fake) = try await joined([:])
        let watching = Task { await plop.memos.page.watch() }
        defer { watching.cancel() }
        try await until("못 가져왔다") { plop.memos.page.fault != nil }
        fake.answer("/memos", ["items": [["id": 1, "title": "하나"]]])
        fake.setAway(true)
        try await until("끊겼다") { plop.reach == .away }
        fake.setAway(false)
        try await until("다시 가져온다") { plop.memos.page.value != nil }
        #expect(plop.memos.page.fault == nil)
    }
}

@Suite struct OpenThreadTests {
    @Test func an_open_thread_follows_only_its_own_news() async throws {
        let detail: JSON = ["id": 12, "title": "여행", "phase": "run", "items": [["kind": "step", "job": 5, "round": 0, "t": "읽기", "s": "r"]]]
        let (plop, fake) = try await joined(
            ["inbox": ["running": [["id": 12, "title": "여행", "phase": "run"], ["id": 13, "title": "글", "phase": "run"]]]], answers: ["/threads/12": detail])
        let chat = plop.threads.open(12)
        #expect(chat.chat?.title == "여행")
        #expect(plop.threads.open(12) === chat)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("열린다") { chat.items.map(\.id) == ["job:5:0"] }
        let asked = { fake.calls(.get).filter { $0.path.hasPrefix("/threads/12") }.count }
        let before = asked()
        fake.push(["inbox": ["running": [["id": 12, "title": "여행", "phase": "run"], ["id": 13, "title": "글", "phase": "run", "now": "쓰는 중"]]]])
        try await until("남의 소식이 온다") { plop.threads.running.last?.now == "쓰는 중" }
        try await Task.sleep(for: .milliseconds(30))
        #expect(asked() == before)
        fake.push(["inbox": ["running": [["id": 12, "title": "여행", "phase": "run", "now": "읽는 중"]]]])
        try await until("내 소식이면 다시 가져온다") { asked() > before }
    }

    @Test func a_draft_is_saved_after_a_pause_and_never_overwrites_another_device() async throws {
        let (plop, fake) = try await joined([:], answers: [
            "/workbench": ["items": [["id": 12, "title": "여행", "phase": "done", "draft": "앞", "rev": 3]]], "/workbench/12/draft": ["rev": 4],
        ])
        await plop.threads.bench.reload()
        let chat = plop.threads.open(12)
        #expect(chat.draft == "앞")
        chat.write("앞에")
        chat.write("앞에서")
        try await until("한 번만 남긴다") { fake.calls(.post).count == 1 }
        #expect(body(fake.calls(.post).first) == ["text": "앞에서", "rev": 3])
    }
}

@Suite struct ComputerTests {
    @Test func several_computers_are_kept_and_one_is_seen() async throws {
        let folder = scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let computers = Computers(keeping: folder) { _ in FakeTransport(state: ["worker": "idle"]) }
        #expect(computers.plop == nil)
        computers.appear()
        computers.add(Computer(id: "a", name: "집"))
        computers.add(Computer(id: "b", name: "일터"))
        #expect(computers.chosen == "b" && computers.all.map(\.name) == ["집", "일터"])
        computers.choose("a")
        let plop = try #require(computers.plop)
        try await until("고른 것이 이어진다") { plop.reach == .live }
        let again = Computers(keeping: folder) { _ in FakeTransport() }
        #expect(again.chosen == "a" && again.all.count == 2)
        await computers.remove("a")
        #expect(computers.chosen == "b")
        await computers.remove("b")
        #expect(computers.plop == nil && computers.all.isEmpty)
    }
}

@Suite struct LoaderTests {
    @Test func our_own_address_leads_only_inside() throws {
        let media = try #require(Media("/found/abc%20d?small=1"))
        #expect(Loader.media(Loader.url(media)) == media)
        #expect(Loader.media(URL(string: "https://example.com/a")) == nil)
        #expect(Loader.media(nil) == nil)
    }

    @Test func the_same_picture_is_fetched_once() async throws {
        let (plop, fake) = try await joined([:], answers: ["/done/3/thumb": "그림"])
        let media = try #require(Media("/done/3/thumb"))
        async let one = plop.media.data(media)
        async let two = plop.media.data(media)
        #expect(try await one == two)
        _ = try await plop.media.data(media)
        #expect(fake.calls().filter { $0.path == "/done/3/thumb" }.count == 1)
    }
}
