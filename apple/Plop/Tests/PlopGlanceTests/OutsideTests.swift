import Foundation
import PlopData
import PlopStore
import Testing
import UserNotifications
@testable import PlopGlance

@Suite struct ReplyTests {
    private let info: [AnyHashable: Any] = ["askID": 5, "msgID": 9, "jobID": 7, "open": "mine:m3", "computer": "abc"]

    @Test func once_never_becomes_always() {
        #expect(body(NoticeReply(.once, info)) == ["allow": true, "scope": "once"])
        #expect(body(NoticeReply(.allow, info)) == ["allow": true] && body(NoticeReply(.deny, info)) == ["allow": false])
        #expect(NoticeReply(.once, info)?.call.path == "/ask/5" && NoticeReply(.once, info)?.computer == "abc")
    }

    @Test func words_go_to_the_message_and_empty_words_go_nowhere() {
        #expect(NoticeReply(.say, info, text: " 좋아요 ")?.call.path == "/msg/9/reply" && body(NoticeReply(.say, info, text: " 좋아요 ")) == ["text": "좋아요"])
        #expect(NoticeReply(.say, info, text: "  ") == nil)
    }

    @Test func each_button_knows_what_to_do() {
        #expect(NoticeReply(.did, info)?.call.path == "/mine/m3" && NoticeReply(.retry, info)?.call.path == "/jobs/7/retry" && NoticeReply(.close, info)?.call.path == "/msg/9/read")
        #expect(NoticeReply(.later, info) == nil && NoticeReply(.view, ["jobID": 7]) == nil && NoticeReply(.allow, [:]) == nil)
        // 열어 본 말은 읽었다고 알리되, 못 가도 말하지 않는다
        #expect(NoticeReply(.view, info)?.call.path == "/msg/9/read" && NoticeReply(.view, info)?.isQuiet == true && NoticeReply(.say, info, text: "네")?.isQuiet == false)
    }

    @Test func allowing_asks_for_the_phone_to_be_unlocked() throws {
        let kinds = NoticeKind.all
        #expect(kinds.count == NoticeKind.allCases.count)
        let guarded: [NoticeAct] = [.allow, .once, .deny, .say, .retry]
        for action in kinds.flatMap(\.actions) where guarded.contains(where: { $0.rawValue == action.identifier }) {
            #expect(action.options.contains(.authenticationRequired))
        }
        #expect(try #require(kinds.first { $0.identifier == "HUB_ASK" }).actions.map(\.identifier) == ["HUB_DENY", "HUB_ONCE", "HUB_ALLOW"])
        #expect(try #require(kinds.first { $0.identifier == "HUB_ASK_TWO" }).actions.map(\.identifier) == ["HUB_DENY", "HUB_ONCE"])
    }

    private func body(_ reply: NoticeReply?) -> JSON? { reply?.call.body.flatMap { JSON(reading: $0) } }
}

@Suite struct DoingTests {
    @Test func a_blocked_question_comes_before_the_work() throws {
        let glance = Glance(world(running: [thread(17, job: 20, plan: ["d", "c", "w"])], jobs: [["id": 20, "title": "가", "status": "running"]], asks: [ask(11, "명령", ["allow", "deny"])]))
        let state = try #require(DoingState(glance))
        #expect(state.phase == .asking && state.title == "해도 될까요?" && state.ask == "ask:11" && state.acts.count == 2)
        #expect(state.done == 1 && state.steps == 3 && state.tally == nil)
        #expect(DoingState(Glance()) == nil)
    }

    @Test func a_push_with_missing_or_strange_fields_is_still_read() throws {
        let state = try JSONDecoder().decode(DoingState.self, from: Data(#"{"title":"가","steps":"셋","phase":"무엇"}"#.utf8))
        #expect(state.title == "가" && state.steps == 0 && state.phase == .working)
    }

    @Test func things_to_look_at_later_do_not_push_the_work_aside() throws {
        var glance = Kept.sample.glance
        for i in glance.asks.indices { glance.asks[i].isBlock = false }
        #expect(try #require(DoingState(glance)).phase == .working && DoingState(glance)?.turns == glance.asks.count)
        glance.works = []
        #expect(DoingState(glance) == nil)
    }

    @Test func the_end_names_the_work_and_never_the_question() throws {
        var glance = Kept.sample.glance
        let asked = try #require(DoingState(glance))
        #expect(asked.phase == .asking && DoingState.over(after: asked).title == glance.asks[0].title)
        glance.asks = []
        let last = try #require(DoingState(glance))
        #expect(DoingState.over(after: last).title == last.title && DoingState.over(after: DoingState()).title == "일을 마쳤어요")
    }

    @Test func the_side_counts_only_what_the_title_leaves_out() throws {
        var glance = Kept.sample.glance
        for i in glance.asks.indices { glance.asks[i].isBlock = false }
        #expect(try #require(DoingState(glance)).tally == "내 차례 3 · 하는 중 2")
        (glance.asks, glance.works) = ([], [glance.works[0]])
        let one = try #require(DoingState(glance))
        #expect(one.tally == nil && one.share == 2.0 / 3)
    }

    @Test func what_is_sent_fits_in_a_push() throws {
        var glance = Kept.sample.glance
        glance.asks[0].text = String(repeating: "가", count: 300)
        #expect(try JSONEncoder().encode(#require(DoingState(glance))).count < 4096)
    }
}

@Suite struct DeliveryTests {
    @Test func a_line_reaches_the_computer_with_its_mark() async throws {
        let (root, fake) = place()
        let parcel = Parcel(.line, note: "표로 정리해 줘", text: "https://example.com")
        guard case .sent = try await Delivery.send(parcel, in: root, by: hand(fake, root)) else { return #expect(Bool(false)) }
        let sent = try #require(fake.calls(.post).first?.body.flatMap { JSON(reading: $0) })
        #expect(sent["text"].text == "표로 정리해 줘\n\nhttps://example.com" && sent["rid"].text == parcel.id)
    }

    @Test func a_memo_says_why_it_was_kept() async throws {
        let (root, fake) = place()
        _ = try await Delivery.send(Parcel(.memo, note: "주말에", text: "https://example.com"), in: root, by: hand(fake, root))
        let sent = try #require(fake.calls(.post).first?.body.flatMap { JSON(reading: $0) })
        #expect(sent["memo"]["why"].text == "주말에" && sent["text"].text == "https://example.com")
    }

    @Test func files_are_sent_whole_without_being_held_in_memory() async throws {
        let (root, fake) = place()
        // 도막의 경계(768KB)를 지나고 셋으로 나누어떨어지지 않는 크기
        let bytes = Data((0..<1_700_003).map { UInt8(truncatingIfNeeded: $0 &* 31) })
        let file = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).bin")
        try bytes.write(to: file)
        let files = [FileOnDisk(name: "하나\".bin", type: "application/pdf", url: file), FileOnDisk(name: "둘.bin", type: "application/pdf", url: file)]
        _ = try await Delivery.send(Parcel(.line, note: "봐 줘", files: files), in: root, by: hand(fake, root))
        let sent = try #require(fake.calls(.post).first?.body.flatMap { JSON(reading: $0) })
        #expect(sent["files"].list.count == 2 && sent["files"][0]["name"].text == "하나\".bin" && sent["text"].text == "봐 줘")
        #expect(Data(base64Encoded: sent["files"][1]["data"].text ?? "") == bytes)
    }

    @Test func what_cannot_be_sent_waits_and_goes_when_the_app_connects() async throws {
        let (root, fake) = place()
        fake.setAway(true)
        let file = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).pdf")
        try Data("글".utf8).write(to: file)
        let parcel = Parcel(.line, note: "나중에", files: [FileOnDisk(name: "글.pdf", type: "application/pdf", url: file)])
        #expect(try await Delivery.send(parcel, in: root, by: hand(fake, root)) == .waiting)
        fake.setAway(false)
        let plop = Plop(id: "a", name: "가", over: fake, keeping: root.appending(path: "computers/a"))
        plop.wake()
        for _ in 0..<100 where !fake.calls(.post).contains(where: { $0.path == "/capture" && $0.body != nil }) { try await Task.sleep(for: .milliseconds(30)) }
        let posts = fake.calls(.post).filter { $0.path == "/capture" }.compactMap { $0.body.flatMap { JSON(reading: $0) } }
        let last = try #require(posts.last)
        #expect(last["rid"].text == parcel.id && Data(base64Encoded: last["files"][0]["data"].text ?? "") == Data("글".utf8))
        await plop.rest()
        #expect((try? FileManager.default.contentsOfDirectory(atPath: root.appending(path: "computers/a/tray").path))?.isEmpty == true)
    }

    @Test func a_refusal_is_told_and_not_kept() async throws {
        let (root, fake) = place()
        fake.refuse("/capture", 413, "첨부 파일 하나는 20MB 까지예요.")
        await #expect(throws: Delivery.Trouble.failed("첨부 파일 하나는 20MB 까지예요.")) { try await Delivery.send(Parcel(.line, note: "가"), in: root, by: self.hand(fake, root)) }
        #expect(!FileManager.default.fileExists(atPath: root.appending(path: "computers/a/tray").path))
    }

    private func place() -> (URL, FakeTransport) {
        (URL.temporaryDirectory.appending(path: UUID().uuidString), FakeTransport(state: [:], answers: ["/capture": ["ok": true, "talk": ["id": 6]]]))
    }

    private func hand(_ fake: FakeTransport, _ root: URL) -> () throws(Errand.Trouble) -> Errand {
        { () throws(Errand.Trouble) in Errand(Computer(id: "a", name: "가"), over: fake, keeping: root.appending(path: "computers/a")) }
    }
}

@Suite struct SpokenTests {
    @Test func turns_are_counted_and_read() async {
        let root = URL.temporaryDirectory.appending(path: UUID().uuidString)
        Kept(Glance(world(asks: [ask(11, "명령", ["allow"])]))).write(in: root)
        let words = await Spoken.turns(in: root) { () throws(Errand.Trouble) in throw .alone }
        #expect(words.contains("해도 될까요?"))
    }

    @Test func a_long_answer_stops_at_a_sentence() {
        let long = String(repeating: "문장이 하나 있어요. ", count: 40)
        let brief = Spoken.brief("**" + long + "**")
        #expect(brief.count < 320 && !brief.contains("*") && brief.contains("있어요. "))
    }
}
