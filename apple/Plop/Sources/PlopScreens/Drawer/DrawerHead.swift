import PlopDesign
import PlopStore
import SwiftUI

/// 서랍의 맨 위: 앱의 이름과, 이어져 있는지와 지금 몇 개를 하는지.
struct DrawerHead: View {
    @Environment(Plop.self) private var plop
    @Environment(\.stand) private var stand
    @Environment(\.isTour) private var isTour
    @Environment(\.go) private var go

    var body: some View {
        let running = plop.work.going.count { $0.isRunning }
        HStack(spacing: 0) {
            Button {
                Taste.drip()
                stand(.home)
            } label: {
                BrandMark().foregroundStyle(Tone.strong)
                    .frame(maxWidth: .infinity, minHeight: Extent.touch, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if isTour {
                Text(say("둘러보는 중")).type(.sub).foregroundStyle(Tone.faint)
            } else if plop.reach != .live, plop.reach != .joining {
                Text(say("Mac 연결 끊김")).type(12).foregroundStyle(Tone.faint)
            } else if running > 0 {
                HStack(spacing: 1) {
                    PlopDesign.Mark.running
                    Text("\(running)").type(.sub, .medium).monospacedDigit().foregroundStyle(Tone.faint)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(say("하는 중 \(running)개"))
            }
        }
        if isTour { DrawerRow(say("컴퓨터 잇기"), .mac) { go(.pair) } } else { LinkNote() }
    }
}
