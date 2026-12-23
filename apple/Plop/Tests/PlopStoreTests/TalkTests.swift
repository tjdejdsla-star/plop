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

    @Test func the_same_job_is_told_once() async throws {
        let (_, _, chat, watching) = try await opened()
        defer { watching.cancel() }
        #expect(!chat.items.contains { $0.id == "work:5" })
        #expect(chat.items.last?.id == "job:5:0" && chat.lastJob == 5)
        #expect(chat.going == nil)
    }

    @Test func a_day_with_nothing_left_is_not_told() async throws {
        let talk: JSON = [
            "id": 12, "title": "여행",
            "items": [
                ["kind": "day", "day": "10월 14일"], ["kind": "opened", "at": 1_792_000_000], ["kind": "day", "day": "10월 15일"],
                ["kind": "talk", "id": 7, "who": "me", "text": "어디가 좋아?", "at": 1_792_090_000],
                ["kind": "relay", "relocated": ["thread": 31], "at": 1_792_090_001],
                ["kind": "talk", "id": 8, "who": "me", "text": "표로", "relay": true, "relocated": ["thread": 32, "title": "표"], "at": 1_792_090_002],
            ],
        ]
        let (_, _, chat, watching) = try await opened(talk)
        defer { watching.cancel() }
        #expect(chat.items.map(\.id) == ["day:\(Moment.day(Date(timeIntervalSince1970: 1_792_090_000)))", "talk:7", "moved:31", "moved:32"])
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
