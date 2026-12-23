import Foundation
import PlopData
import Testing
@testable import PlopStore

@Suite struct MemoActTests {
    private let page: JSON = ["items": [["id": 1, "title": "하나"], ["id": 2, "title": "둘"], ["id": 3, "title": "셋"], ["id": 4, "title": "넷", "state": "folded"]]]

    private func filled() async throws -> (Plop, FakeTransport) {
        let (plop, fake) = try await joined([:], answers: ["/memos": page])
        await plop.memos.page.reload()
        try #require(plop.memos.page.value?.items.count == 4)
        return (plop, fake)
    }

    @Test func several_memos_go_together_and_come_back_together() async throws {
        let (plop, fake) = try await filled()
        plop.delete(memos: [1, 3])
        #expect(plop.memos.page.value?.items.map(\.id) == [2, 4] && plop.word?.kind == .undo)
        plop.undo()
        #expect(plop.memos.page.value?.items.map(\.id) == [1, 2, 3, 4])
        await plop.commit()
        #expect(fake.calls(.post).isEmpty)
    }

    @Test func every_one_of_them_is_sent_once_the_time_to_undo_is_over() async throws {
        let (plop, fake) = try await filled()
        plop.fold(memos: [1, 2, 3])
        #expect(plop.memos.page.value?.items.allSatisfy { $0.state == .folded } == true)
        await plop.commit()
        #expect(fake.calls(.post).map(\.path).sorted() == ["/memos/1/fold", "/memos/2/fold", "/memos/3/fold"])
    }

    @Test func clearing_the_folded_ones_leaves_the_rest() async throws {
        let (plop, fake) = try await filled()
        plop.clearFoldedMemos()
        #expect(plop.memos.page.value?.items.map(\.id) == [1, 2, 3])
        await plop.commit()
        #expect(fake.calls(.post).map(\.path) == ["/memos/clear"] && body(fake.calls(.post).first) == ["state": "folded"])
    }

    @Test func results_can_be_turned_back_and_stay_joined_when_a_new_one_comes() async throws {
        func done(_ ids: some Sequence<Int>) -> JSON { .array(ids.map { ["done_id": .int($0), "id": .int($0), "title": "글"] }) }
        let (plop, fake) = try await joined(["done": done((11...40).reversed())], answers: ["/done": ["done": done((1...10).reversed()), "more": false]])
        #expect(plop.work.hasOlder)
        #expect(await plop.turnBack())
        #expect(plop.work.older.map(\.id) == Array((1...10).reversed()) && !plop.work.hasOlder)
        #expect(fake.calls(.get).last?.path == "/done?before=11" && plop.work.outcome(of: 3)?.id == 3)
        #expect(await plop.turnBack() == false)
    }

    @Test func talk_can_be_turned_back_and_stays_joined() async throws {
        func said(_ ids: ClosedRange<Int>) -> JSON { .array(ids.map { ["id": .int($0), "role": "me", "text": "말", "day": "2026-12-01", "at": "10:00"] }) }
        let (plop, fake) = try await joined(["talk": said(61...120)], answers: ["/talk": ["talk": said(1...60), "more": false]])
        #expect(plop.home.hasOlder)
        #expect(await plop.turnBackTalk())
        let ids = plop.home.rows.compactMap { if case .talk(let talk) = $0 { talk.id } else { nil } }
        #expect(ids == Array(1...120) && !plop.home.hasOlder && plop.home.last == 120)
        #expect(fake.calls(.get).last?.path == "/talk?before=61")
    }

    @Test func a_reminder_for_another_day_moves_the_one_the_core_made() async throws {
        let memo: JSON = ["id": 1, "title": "하나", "remind": ["line": "하나", "sched": 9]]
        let (plop, fake) = try await joined([:], answers: ["/memos/1/apply": ["item": memo], "/schedule/9": ["item": ["id": 9, "title": "하나"]]])
        let day = try #require(Calendar.current.date(from: DateComponents(year: 2026, month: 12, day: 30, hour: 9)))
        plop.remind(memo: 1, at: day)
        try await until("걸린 알림의 때를 고친다") { fake.calls(.post).count == 2 }
        #expect(fake.calls(.post).map(\.path) == ["/memos/1/apply", "/schedule/9"])
        #expect(body(fake.calls(.post).last)["when"] == "2026년 12월 30일 오전 9시")
    }
}
