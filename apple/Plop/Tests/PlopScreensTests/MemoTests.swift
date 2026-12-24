import Foundation
import PlopData
import PlopDesign
import Testing
@testable import PlopScreens

@Suite struct MemoTests {
    private let page = MemoPage([
        "items": [
            ["id": 1, "title": "빵집 이야기", "state": "kept", "group": "g"], ["id": 2, "title": "바다", "state": "kept", "pinned": true],
            ["id": 3, "title": "빵 사진", "state": "kept", "group": "g"], ["id": 4, "title": "투표", "state": "out"], ["id": 5, "title": "빵 가격", "state": "folded"],
        ],
        "groups": [["id": "g", "title": "빵", "n": 2]],
    ])

    @Test func offers_come_first_then_pinned_and_the_like_ones_share_a_line() throws {
        let piles = MemoPiles(try #require(page), MemosView.Part.kept.holds, word: "")
        #expect(piles.offers.map(\.id) == [4])
        #expect(piles.lines.map(\.id) == (Novel.menus.isIn ? ["2", "g"] : ["g", "2"]), "고정은 허락받은 뒤에만 맨 위로 올린다")
    }

    @Test func searching_shows_what_was_found_as_it_is() throws {
        let piles = MemoPiles(try #require(page), MemosView.Part.kept.holds, word: "빵")
        #expect(piles.offers.isEmpty && piles.lines.map(\.id) == ["1", "3"])
    }

    @Test func the_same_work_made_twice_is_shown_once_and_only_in_its_project() throws {
        let all = [
            Outcome(["id": 7, "done_id": 3, "title": "표지", "topic": "소식지", "file": ["kind": "image", "name": "표지-2.png", "url": "/file?p=2"], "show": [["kind": "image", "name": "표지-2.png", "url": "/file?p=2"]]]),
            Outcome(["id": 7, "done_id": 2, "title": "표지", "topic": "소식지", "file": ["kind": "image", "name": "표지-1.png", "url": "/file?p=1"], "show": [["kind": "image", "name": "표지-1.png", "url": "/file?p=1"]]]),
            Outcome(["id": 8, "done_id": 1, "title": "답만 한 일", "topic": "소식지"]),
        ].compactMap(\.self)
        try #require(all.count == 3)
        #expect(MadeItem.all(all, in: nil).map(\.name) == ["표지-2.png"])
        #expect(MadeItem.all(all, in: "여행").isEmpty)
    }

    @Test func a_month_is_whole_weeks_and_knows_its_days() throws {
        let day = try #require(Calendar.current.date(from: DateComponents(year: 2026, month: 2, day: 14)))
        let month = MonthGrid(day)
        #expect(month.weeks.allSatisfy { $0.count == 7 })
        #expect(month.weeks.flatMap(\.self).count(where: \.isInside) == 28)
        #expect(month.first == "2026-02-01" && month.holds(day) && !month.moved(1).holds(day))
        #expect(month.moved(-2).first == "2025-12-01")
    }
}
