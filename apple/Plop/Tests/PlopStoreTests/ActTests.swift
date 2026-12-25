import Foundation
import PlopData
import Testing
@testable import PlopStore

@Suite struct ActTests {
    private let asks: JSON = ["asks": [["id": 7, "kind": "명령", "job": ["id": 1]]], "jobs": [["id": 1, "title": "표", "status": "running", "waiting": true]]]

    @Test func a_press_shows_at_once_and_is_sent_once() async throws {
        let (plop, fake) = try await joined(asks)
        fake.slow(.milliseconds(50))
        let turn = try #require(plop.work.turns.first), act = try #require(turn.need.acts.first)
        plop.press(act, on: turn)
        #expect(plop.work.count == 0)
        #expect(plop.work.jobs.first?.phase == .working(now: nil))
        try await until("보낸다") { fake.calls(.post).count == 1 }
        #expect(fake.calls(.post)[0].path == "/ask/7" && body(fake.calls(.post)[0]) == ["allow": true])
        try await Task.sleep(for: .milliseconds(100))
        #expect(plop.work.count == 0)
        #expect(plop.word?.kind != .fault && plop.word?.text.contains(act.label) == true)
    }

    @Test func a_refused_press_comes_back_with_the_reason() async throws {
        let (plop, fake) = try await joined(asks)
        fake.refuse("/ask/7", 409, "이미 답했거나 없는 확인이에요.")
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.last), on: turn)
        #expect(plop.work.count == 0)
        try await until("되돌아온다") { plop.work.count == 1 }
        #expect(plop.word?.text == "이미 답했거나 없는 확인이에요." && plop.word?.kind == .fault)
        #expect(plop.work.jobs.first?.phase == .asking)
    }

    @Test func only_a_yes_that_went_through_is_cheered() async throws {
        let (plop, fake) = try await joined(asks)
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.first), on: turn)
        #expect(plop.cheers == 0)
        try await until("받아들여진다") { plop.cheers == 1 }

        let (other, deaf) = try await joined(asks)
        deaf.refuse("/ask/7", 409, "이미 답했거나 없는 확인이에요.")
        let same = try #require(other.work.turns.first)
        other.press(try #require(same.need.acts.first), on: same)
        try await until("되돌아온다") { other.work.count == 1 }
        #expect(other.cheers == 0)

        let (third, _) = try await joined(asks)
        let no = try #require(third.work.turns.first)
        third.press(try #require(no.need.acts.last), on: no)
        await third.commit()
        #expect(third.cheers == 0 && fake.calls(.post).count == 1)
    }

    @Test func quick_presses_on_one_thing_arrive_in_order_and_others_do_not_wait() async throws {
        let (plop, fake) = try await joined([:])
        fake.slow(.milliseconds(60))
        for on in [true, false, true] { plop.pin(thread: 11, on) }
        plop.pin(thread: 12, true)
        try await until("다른 것은 기다리지 않는다") { fake.calls(.post).count == 2 }
        #expect(Set(fake.calls(.post).map(\.path)) == ["/threads/11/pin", "/threads/12/pin"])
        await plop.commit()
        #expect(fake.calls(.post).filter { $0.path == "/threads/11/pin" }.map { body($0)["on"] } == [true, false, true])
        #expect(Order.subject(of: API.set(level: .auto, for: .everywhere)) == "permissions")
    }

    @Test func news_that_comes_while_a_press_is_on_its_way_does_not_undo_it() async throws {
        let (plop, fake) = try await joined(asks)
        fake.slow(.milliseconds(80))
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.last), on: turn)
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
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.last), on: turn)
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
        let asked = try #require(chat.chat.flatMap { Turn($0) })
        // 답하기 바로 앞에 물어본 것은 옛 물음을 들고 뒤늦게 온다
        chat.detail.refresh()
        plop.press(asked.need.acts[0], on: asked)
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

    @Test func stopping_everything_is_not_sent_while_it_can_be_undone() async throws {
        let (plop, fake) = try await joined(["jobs": [["id": 1, "title": "표", "status": "running"], ["id": 2, "title": "글", "status": "queued"]]])
        plop.stopAll()
        #expect(plop.word?.kind == .undo && plop.work.isPaused)
        plop.undo()
        #expect(!plop.work.isPaused && fake.calls(.post).isEmpty)
        plop.stopAll()
        await plop.commit()
        #expect(fake.calls(.post).map(\.path) == ["/worker"])
        await plop.rest()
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

    /// 쓰다가 곧바로 보내면 적어 두는 부탁이 가는 중에 칸이 빈다. 그 글이 칸에 돌아오면 안 된다.
    @Test func a_draft_cleared_while_it_is_being_saved_stays_cleared() async throws {
        let (plop, fake) = try await joined([:], answers: ["/workbench": ["items": [["id": 12, "title": "여행", "phase": "done", "rev": 3]]], "/workbench/12/draft": ["rev": 4]])
        await plop.threads.bench.reload()
        let chat = plop.threads.open(12)
        fake.slow(.milliseconds(300))
        chat.write("보낼 말")
        try await until("적어 둔다") { fake.calls(.post).count == 1 }
        chat.write("")
        try await until("비운 것도 적어 둔다") { fake.calls(.post).count == 2 }
        #expect(body(fake.calls(.post).last) == ["text": "", "rev": 4] && chat.draft.isEmpty)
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

@Test func a_file_that_did_not_open_says_why() {
    #expect(Fault.refused(status: 404, say: "").fileLine == "파일이 없어요. 옮겨졌거나 지워졌어요")
    #expect(Fault.refused(status: 403, say: "막음").fileLine == "이 파일을 열 권한이 없어요")
    #expect(Fault.refused(status: 500, say: "디스크가 꽉 찼어요").fileLine == "디스크가 꽉 찼어요")
    #expect(Fault.slow.fileLine != Fault.refused(status: 500, say: "").fileLine)
}
