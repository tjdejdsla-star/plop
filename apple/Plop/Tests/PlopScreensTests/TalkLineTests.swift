import Foundation
@testable import PlopData
import Testing
@testable import PlopScreens

/// 대화의 줄 위에 언제 때를 적는가.
@Suite struct TalkLineTests {
    private func said(_ id: Int, _ at: Double) throws -> Item {
        try #require(Item(["kind": "talk", "id": .int(id), "who": "me", "text": "말", "at": .double(at)]))
    }

    @Test func the_time_is_written_only_where_the_talk_paused() throws {
        let noon = 1_792_000_000.0
        let rows = TimedItem.list([try said(1, noon), try said(2, noon + 600), try said(3, noon + 600 + 3600), try said(4, noon + 600 + 3700)])
        #expect(rows.map { $0.time != nil } == [true, false, true, false])
    }

    @Test func an_older_line_that_arrives_late_does_not_turn_the_day_back() throws {
        let noon = 1_792_000_000.0
        let rows = TimedItem.list([try said(1, noon), try said(2, noon - 86_400), try said(3, noon + 60)])
        #expect(rows[1].time == nil)
    }
}
