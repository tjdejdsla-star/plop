import PlopDesign
import SwiftUI

/// 잇기를 마친 자리의 큰 그림.
struct StartMark: View {
    private let icon: Icon
    private let turn: Bool

    init(_ icon: Icon, turn: Bool = false) {
        self.icon = icon
        self.turn = turn
    }

    var body: some View {
        Glyph(icon, 34, .light)
            .foregroundStyle(turn ? Tone.turnInk : Tone.strong)
            .frame(width: 92, height: 92)
            .background(turn ? Tone.turnFill : Tone.card, in: Circle())
            .overlay { Circle().strokeBorder(Tone.line, lineWidth: 0.5) }
    }
}
