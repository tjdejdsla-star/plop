import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 말풍선을 길게 누르거나 오른쪽 단추를 누르면 나오는 것.
struct TalkHold<Content: View>: View {
    let talk: Talk
    let plop: Plop
    let side: HorizontalAlignment
    /// 그 자리에서 글자를 짚어 고를 수 있다.
    var picks = true
    @ViewBuilder let content: (Bool) -> Content
    @State private var isPicking = false

    var body: some View {
        if isPicking {
            VStack(alignment: side, spacing: 4) {
                content(true)
                Button { isPicking = false } label: { TailNote(say("고르기 끝내기"), .close) }.buttonStyle(.plain)
            }
        } else {
            content(false).heldShape().heldMenu(note: note) { groups }
        }
    }

    private var note: String? {
        guard Novel.menus.isIn else { return nil }
        let words = [talk.at.map { "\(Moment.day($0)) \(Moment.time($0))" }, talk.worker?.line].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    private var groups: [[MenuItem]] {
        let pen = plop.pens[.home]
        var words = [
            MenuItem(say("복사"), .copy) { BubbleHand.copy(talk.text, plop) },
            MenuItem(say("답장"), .answer) {
                pen.cite(talk.text)
                pen.isTyping = true
            },
        ]
        if picks { words.insert(MenuItem(say("텍스트 선택"), .cursor) { isPicking = true }, at: 0) }
        let memo = MenuItem(say("메모로 담기"), .memo) {
            Task { if await plop.add(memo: talk.text) != nil { plop.remark(say("메모에 담았어요")) } }
        }
        return Novel.menus.isIn ? [words, [memo]] : [words]
    }
}
