import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 대화 속의 일: 되돌리기, 갈라 보기, 새 스레드가 된 말, 쓰는 칸에 든 것.
@Suite struct TalkTests {
    private static let talk: JSON = [
        "id": 12, "title": "여행", "phase": "done",
        "items": [
            ["kind": "opened", "at": 1_792_000_000], ["kind": "talk", "id": 1, "who": "me", "text": "어디가 좋아?", "at": 1_792_000_001],
            ["kind": "talk", "id": 2, "who": "plop", "text": "바다가 좋아요", "done": true, "at": 1_792_000_002],
            ["kind": "talk", "from_job": 5, "who": "me", "text": "> 바다가 좋아요\n\n숙소 찾아 줘", "at": 1_792_000_003],
            ["kind": "job", "id": 5, "title": "숙소 찾기", "status": "done", "at": 1_792_000_004],
            ["kind": "result", "job": 5, "round": 0, "head": "세 곳을 찾았어요", "at": 1_792_000_005],
        ],
    ]

    private func opened(_ talk: JSON = Self.talk, _ more: [String: JSON] = [:]) async throws -> (Plop, FakeTransport, OpenChat, Task<Void, Never>) {
        var answers = more
        answers["/threads/12"] = talk
        let (plop, fake) = try await joined([:], answers: answers)
        let chat = plop.threads.open(12)
        let watching = Task { await chat.watch() }
        try await until("열린다") { !chat.items.isEmpty }
        return (plop, fake, chat, watching)
    }

    @Test func a_thread_that_is_not_there_is_told_apart_from_one_we_could_not_reach() async throws {
        let (plop, _) = try await joined([:], answers: [:])
        let chat = plop.threads.open(99)
        #expect(!chat.isGone)
        let watching = Task { await chat.watch() }
        defer { watching.cancel() }
        try await until("없다는 답이 온다") { chat.isGone }
    }

    @Test func a_failed_answer_does_not_hide_the_one_before_it() async throws {
        let (plop, _) = try await joined(["talk": [
            ["id": 1, "role": "me", "text": "어디가 좋아?", "at": "20:41", "day": "2026-12-23"],
            ["id": 2, "role": "hub", "text": "바다가 좋아요", "done": true, "at": "20:42", "day": "2026-12-23"],
            ["id": 3, "role": "me", "text": "비 와?", "at": "20:43", "day": "2026-12-23"],
            ["id": 4, "role": "hub", "text": "답을 받지 못했어요", "done": true, "failed": true, "at": "20:44", "day": "2026-12-23"],
        ]])
        #expect(plop.home.answer?.id == 4)
        #expect(plop.home.heard?.id == 2)
    }

    @Test func the_same_job_is_told_once() async throws {
        let (_, _, chat, watching) = try await opened()
        defer { watching.cancel() }
        #expect(!chat.items.contains { $0.id == "work:5" })
        #expect(chat.items.last?.id == "job:5:0" && chat.lastJob == 5)
        #expect(chat.going == nil)
    }

    @Test func only_what_was_said_makes_a_day() async throws {
        let talk: JSON = [
            "id": 12, "title": "여행",
            "items": [
                ["kind": "opened", "at": 1_792_000_000], ["kind": "talk", "id": 7, "who": "me", "text": "어디가 좋아?", "at": 1_792_200_000],
                ["kind": "relay", "relocated": ["thread": 31], "at": 1_792_200_001],
                ["kind": "talk", "id": 8, "who": "me", "text": "표로", "relay": true, "relocated": ["thread": 32, "title": "표"], "at": 1_792_200_002],
            ],
        ]
        let (_, _, chat, watching) = try await opened(talk)
        defer { watching.cancel() }
        #expect(chat.items.dropFirst().map(\.id) == ["talk:7", "moved:31", "moved:32"])
    }

    @Test func a_stopped_job_is_not_going() async throws {
        let talk: JSON = [
            "id": 12, "title": "가계부",
            "items": [
                ["kind": "job", "id": 5, "title": "내역 받기", "status": "failed", "at": 1_792_000_004, "plan": [["t": "열기", "s": "d"], ["t": "받기", "s": "c"]]],
                ["kind": "step", "job": 5, "round": 1, "t": "내역 받기", "s": "d", "failed": true, "at": 1_792_000_005],
            ],
        ]
        let (_, _, chat, watching) = try await opened(talk)
        defer { watching.cancel() }
        #expect(chat.going == nil)
        guard case .step(let run) = chat.items.last else { return #expect(Bool(false)) }
        #expect(run.steps.map(\.title) == ["열기", "받기"])
    }

    @Test func a_quote_is_told_apart_from_my_words() async throws {
        let (_, _, chat, watching) = try await opened()
        defer { watching.cancel() }
        let said = try #require(chat.asked(before: "job:5:0"))
        #expect(said.quote == "바다가 좋아요" && said.text == "숙소 찾아 줘" && said.id == nil && said.job == 5)
        #expect(chat.asked(before: "talk:2")?.id == 1)
        #expect(chat.asked(after: "talk:2")?.job == 5)
        #expect(chat.asked(after: "job:5:0") == nil)
        #expect(chat.job(before: "ask:5") == nil && chat.job(at: "job:5:0") == 5)
    }

    @Test func going_back_names_the_line_or_the_job() async throws {
        let (plop, fake, chat, watching) = try await opened(Self.talk, ["/threads/12/rewind": ["ok": true, "text": "어디가 좋아?"]])
        defer { watching.cancel() }
        _ = await plop.rewind(thread: 12, to: try #require(chat.asked(before: "talk:2")))
        #expect(body(fake.calls(.post).last)["talk"] == 1)
        _ = await plop.rewind(thread: 12, to: try #require(chat.asked(before: "job:5:0")))
        #expect(body(fake.calls(.post).last)["ask"] == 5)
    }

    @Test func a_line_lands_when_the_news_says_so() async throws {
        let answers: [String: JSON] = ["/capture": ["parts": [], "talk": ["id": 9, "reply_id": 10], "route": ["to": "pending"]]]
        let (plop, fake) = try await joined(["talk": []], answers: answers)
        let line = Line("표 만들어 줘")
        plop.send(line)
        try await until("본체가 받는다") { plop.replies[line.id] == 10 }
        #expect(plop.landed[line.id] == nil && plop.reply(to: line.id) == nil)
        let told: [String: JSON] = ["talk": [["id": 9, "role": "me", "text": "표 만들어 줘", "thread": ["id": 31, "title": "표"]], ["id": 10, "role": "hub", "text": "바로 시작할게요."]]]
        fake.push(told)
        try await until("스레드가 정해진다") { plop.landed[line.id] == 31 }
        #expect(plop.reply(to: line.id)?.text == "바로 시작할게요.")
    }

    @Test func a_change_that_came_too_late_is_sent_after() async throws {
        let (plop, fake) = try await joined([:], answers: ["/capture": ["talk": ["id": 9]]])
        fake.refuse("/jobs/5/change", 409, "막 끝나고 있어요")
        var line = Line("더 밝게", thread: 12)
        line.change = 5
        plop.send(line)
        try await until("안 됐다고 한다") { plop.outbox.lines.first?.state == .failed("막 끝나고 있어요") }
        plop.resend(line.id, later: true)
        try await until("이어 할 말로 간다") { fake.calls(.post).last?.path == "/capture" }
        #expect(body(fake.calls(.post).last)["thread"] == 12)
    }

    @Test func a_line_with_no_thread_says_where_it_landed() async throws {
        let (plop, _) = try await joined([:], answers: ["/capture": ["parts": [["id": 9, "thread": 31, "title": "표"]]]])
        let line = Line("표 만들어 줘")
        plop.send(line)
        try await until("새 스레드를 안다") { plop.landed[line.id] == 31 }
    }

    @Test func what_i_add_goes_into_the_running_job_only_when_asked() {
        let pen = Pen(.thread(12))
        pen.text = "  표도 넣어 줘 "
        let now = pen.take(changing: 5)
        #expect(now?.change == 5 && now?.text == "표도 넣어 줘" && pen.isEmpty)
        pen.text = "그다음에 메일도"
        #expect(pen.take()?.change == nil)
    }

    @Test func who_does_it_stays_but_what_was_for_one_line_goes() {
        let pen = Pen(.thread(12))
        pen.text = "해 줘"
        pen.seat = Engines.Seat(engine: "claude")
        pen.mode = .task
        pen.cited = "앞의 말"
        pen.branch = Branching(after: 5)
        let line = pen.take()
        #expect(line?.text == "> 앞의 말\n\n해 줘" && line?.mode == .task && line?.engine == "claude")
        #expect(pen.seat != nil && pen.mode == .auto && pen.cited == nil && pen.branch == nil)
        #expect(pen.take() == nil)
    }

    @Test func a_big_picture_is_made_smaller_and_too_many_are_refused() async throws {
        let pen = Pen(.home)
        for i in 0..<Attach.most { #expect(pen.attach(Attached(id: UUID(), file: .init(name: "\(i)", type: "text/plain", data: Data("하나".utf8)))) == nil) }
        #expect(pen.attach(Attached(id: UUID(), file: .init(name: "더", type: "text/plain", data: Data("하나".utf8)))) != nil)
        #expect(pen.files.count == Attach.most)
    }
}
