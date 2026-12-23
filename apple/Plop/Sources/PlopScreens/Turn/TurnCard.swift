import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 답할 것 하나. 그 자리에서 답한다. 어느 화면에서나 이 카드 하나만 쓴다.
///
///     TurnCard(turn)            온전한 카드
///     TurnCard(turn, .head)     스레드의 머리. 스레드 이름을 적지 않는다
///     TurnCard(turn, .small)    메뉴 막대와 노치
public struct TurnCard: View {
    public enum Look: Sendable { case whole, head, small }

    private let turn: Turn
    private let look: Look
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ turn: Turn, _ look: Look = .whole) {
        self.turn = turn
        self.look = look
    }

    public var body: some View {
        Card(pad: look == .small ? Space.medium : Space.large) {
            VStack(alignment: .leading, spacing: Space.small) {
                if look != .head { Text(turn.title).type(.sub).foregroundStyle(Tone.faint).lineLimit(1) }
                Text(turn.need.text).type(.row, .semibold).foregroundStyle(Tone.strong)
                if let line = turn.need.line { Text(line).type(.sub).foregroundStyle(Tone.muted) }
                acts
            }
        }
    }

    private var acts: some View {
        HStack(spacing: Space.small) {
            ForEach(turn.need.acts.reversed()) { act in
                GlassButton(act.label, nil, act == turn.need.main ? .main : .plain, size: .small) { press(act) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
    }

    private func press(_ act: Need.Act) {
        if plop.press(act, on: turn) != nil, let thread = turn.thread { go(.thread(thread)) }
    }
}
