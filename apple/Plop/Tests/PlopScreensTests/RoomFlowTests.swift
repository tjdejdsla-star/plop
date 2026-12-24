import Foundation
import Testing
@testable import PlopData
@testable import PlopScreens

@Suite struct RoomFlowTests {
    private func line(_ id: Int) -> Room.Line { Room.Line(id: id, title: "스레드 \(id)", mark: .working, isNew: false) }
    private func done(_ id: Int, _ text: String = "다 했어요.", isGood: Bool = true) -> Room {
        .done(id: "done:\(id)", line: line(id), job: id, text: text, isGood: isGood, files: 0, at: nil)
    }

    @Test func 결과는_맡긴_카드에_붙는다() {
        let flow = RoomFlow([
            .said(id: "me:1", text: "둘로 나눠 줘", at: nil, isHome: false), .sent(id: "sent:1", lines: [line(1), line(2)], at: nil),
            .started(id: "start:1", line: line(1), at: nil), done(2),
        ])
        #expect(flow.turns.map(\.id) == ["me:1", "sent:1"])
        #expect(flow.turns[1].ends.map(\.line.id) == [2])
        #expect(flow.now[1] != nil && flow.now[2] == nil)
    }

    @Test func 다음_말_뒤에_온_결과는_따로_선다() {
        let flow = RoomFlow([
            .sent(id: "sent:1", lines: [line(1)], at: nil), .said(id: "me:2", text: "그리고", at: nil, isHome: false), done(1, isGood: false),
        ])
        #expect(flow.turns.map(\.id) == ["sent:1", "me:2", "done:1"])
        #expect(flow.turns[0].ends.isEmpty && flow.stopped == [1])
    }

    @Test func 맡긴_스레드는_최근_것부터_한_번씩() {
        let flow = RoomFlow([.sent(id: "sent:1", lines: [line(1), line(2)], at: nil), .sent(id: "sent:2", lines: [line(1)], at: nil)])
        #expect(flow.threads.map(\.id) == [1, 2])
    }

    @Test func 접은_결과는_문장에서_끝난다() {
        #expect(RoomFlow.brief("짧은 말") == "짧은 말")
        #expect(RoomFlow.brief("") == "")
        let first = "빵 열네 가지의 알레르기 재료를 표로 만들고 빠진 칸을 채웠어요."
        #expect(RoomFlow.brief(first + " " + String(repeating: "그 밖의 것도 살폈어요 ", count: 6)) == first)
        let long = RoomFlow.brief(String(repeating: "가", count: 200))
        #expect(long.count == 59 && long.hasSuffix("…"))
    }
}
