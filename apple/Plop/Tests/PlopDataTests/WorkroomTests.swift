import Foundation
import Testing
@testable import PlopData

@Suite struct RootTests {
    @Test func a_root_is_read_the_same_way_it_is_written() {
        #expect(Root("여행") == .project("여행") && Root("여행").text == "project:여행")
        #expect(Root("project:여행") == .project("여행"))
        #expect(Root("thread:12") == .thread(12) && Root("thread:12").text == "thread:12")
        for root in [Root.project("봄 / 여행"), .thread(3), .all] { #expect(Root(root.text) == root) }
    }

    @Test func a_file_asked_by_a_project_name_or_a_full_root_is_the_same_file() {
        #expect(API.page("글.md", in: "여행").call == API.page("글.md", in: "project:여행").call)
    }
}

@Suite struct RowShapeTests {
    private func row(_ more: [String: JSON]) -> Bench? {
        Bench(.object(["id": 1, "title": "표지", "phase": "done"].merging(more) { $1 }))
    }

    @Test func an_open_pull_request_is_shown_with_its_checks() {
        #expect(row(["pr": ["number": 41, "state": "open", "checks": "fail"]])?.pull?.id == 41)
        #expect(row(["pr": ["number": 41, "state": "open", "checks": "fail"]])?.pull?.checks == .fail)
        #expect(row(["pr": ["number": 41, "state": "open"]])?.pull?.checks == Pull.Checks.none)
        #expect(row(["pr": nil])?.pull == nil && row([:])?.pull == nil)
    }

    @Test func a_found_line_knows_which_word_to_open() {
        let answer = Findings(["items": [], "where": "plop", "talk": [["id": 31, "text": "가까운 데로", "thread": 4]]])
        #expect(answer?.items.first?.talk == 31 && answer?.items.first?.thread == 4 && answer?.items.first?.kind == .talk)
    }

    @Test func a_chat_of_an_ai_we_do_not_know_is_left_out() {
        #expect(Outside(["id": "a", "engine": "claude", "first": "표를 만들어 줘", "cwd": "/tmp/여행"])?.folder == "여행")
        #expect(Outside(["id": "a", "engine": "nobody"]) == nil)
    }

    @Test func a_kit_keeps_the_rest_when_one_changes() {
        var kit = Kit(["items": [["name": "a", "state": "auto"], ["name": "b", "state": "on"]]])
        kit?[tool: "a"] = .off
        #expect(kit?[tool: "a"] == .off && kit?[tool: "b"] == .on)
    }
}
