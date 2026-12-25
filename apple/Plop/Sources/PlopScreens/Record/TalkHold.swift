import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 지난 대화와 첫 화면의 말풍선을 길게 누르거나 오른쪽 단추를 누르면 나오는 것.
struct TalkHold<Content: View>: View {
    let talk: Talk
    let plop: Plop
    /// 메뉴가 떠 있는지.
    var isUp: (Bool) -> Void = { _ in }
    @ViewBuilder let content: Content
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud

    var body: some View { content.bubbleMenu(plain, isMine: talk.kind == .me, note: isWhole ? note : nil, isUp: isUp) { isWhole ? groups : [] } }

    /// 아직 오는 답이면 메뉴가 비어 있어 뜨지 않는다.
    private var isWhole: Bool { talk.kind == .me || talk.isDone }

    private var plain: String {
        let words = talk.told.words
        return talk.kind == .me || words.isEmpty ? talk.text : Writing(words).plain
    }

    private var note: String? {
        let words = [talk.at.map { "\(Moment.day($0)) \(Moment.time($0))" }, talk.worker?.line].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    private var groups: [[MenuItem]] {
        let words = BubbleHand.words(plain, plop, go, thud) {
            plop.pens[.home].cite(plain)
            plop.pens[.home].isTyping = true
        }
        let memo = MenuItem(say("메모로 담기"), .memo) {
            Task { if await plop.add(memo: talk.text) != nil { plop.remark(say("메모에 담았어요")) } }
        }
        return [words, [memo]]
    }
}
