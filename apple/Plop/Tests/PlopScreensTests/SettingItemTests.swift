import Foundation
import PlopDesign
import Testing
@testable import PlopScreens

@Suite struct SettingItemTests {
    @Test func every_row_that_can_be_found_has_its_own_address() {
        let all = SettingItem.all
        #expect(Set(all.map(\.id)).count == all.count, "주소가 겹치면 찾은 줄 하나가 사라진다")
        for item in all { #expect(!item.title.isEmpty && item.place.url.flatMap { Place($0) } == item.place, "\(item.place)") }
    }

    @Test func common_words_find_the_right_row_first() {
        let first = { (text: String) in SettingItem.find(text, in: SettingItem.all).first?.place }
        #expect(first("글자") == (Novel.folds.isIn ? .settings(.look, at: "size") : nil), "접힌 곳을 아직 열지 않았으면 찾아 주지도 않는다")
        #expect(first("방해 금지") == .settings(.notice, at: "quiet"))
        #expect(first("제미나이") != nil && first("허락") != nil && first("다크") != nil)
        #expect(SettingItem.find("  ", in: SettingItem.all).isEmpty)
        #expect(first("없는말없는말") == nil)
    }
}
