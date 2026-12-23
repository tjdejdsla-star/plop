import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 누가 이 Mac 의 화면을 보고 있으면 창에 떠 있는 표시. 누르면 바로 끊는다. 보는 이가 없으면 자리도 차지하지 않는다.
public struct ScreenMark: View {
    @Environment(Plop.self) private var plop

    public init() {}

    public var body: some View {
        if let first = plop.work.watching.first {
            Button { plop.stopScreen() } label: {
                HStack(spacing: 6) {
                    Glyph(.phone, 12, .medium)
                    Text(say("\(first.name) 이 화면 보는 중")).type(.tag, .medium)
                    Text(say("끊기")).type(.tag, .medium).foregroundStyle(Tone.strong).underline()
                }
                .foregroundStyle(Tone.muted)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("\(first.name) 이 이 Mac 화면을 보는 중. 누르면 끊어요"))
        }
    }
}

#if os(macOS)
/// Mac 앱에서 보는 자리: 지금 누가 이 화면을 보고 있는지, 바로 끊기, 화면 공유 켜기.
struct ScreenHere: View {
    @Environment(Plop.self) private var plop
    @State private var state: ScreenState?

    var body: some View {
        Leaf(say("Mac 화면"), width: Extent.reading) {
            Column(width: Extent.reading) {
                if let state { content(state) } else { SkeletonRows(2) }
            }
        }
        .task {
            // 이 쪽이 보이는 동안만 묻는다
            while !Task.isCancelled {
                state = (try? await plop.screenHere()) ?? state
                try? await Task.sleep(for: .seconds(2))
            }
        }
    }

    @ViewBuilder private func content(_ state: ScreenState) -> some View {
        if !state.isOn {
            Blank(say("화면 공유가 꺼져 있어요"), .mac, sub: say("시스템 설정에서 화면 공유를 켜면 이어 둔 아이폰에서 이 Mac 을 볼 수 있어요")) {
                GlassButton(say("설정 열기"), nil, .main) { plop.openSharingPane() }
            }
        } else if state.watching.isEmpty {
            Blank(say("지금 보고 있는 기기가 없어요"), .mac, sub: say("아이폰의 plop 에서 Mac 화면을 열면 여기와 창 아래에 표시가 떠요"))
        } else {
            VStack(spacing: 0) { ForEach(state.watching) { FactLine($0.name, say("이 화면을 보고 있어요")) } }
            GlassButton(say("바로 끊기"), nil, .main) {
                plop.stopScreen()
                self.state?.watching = []
            }
        }
    }
}
#endif
