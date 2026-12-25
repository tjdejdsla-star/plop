#if os(macOS)
import PlopDesign
import PlopStore
import SwiftUI

/// 본체에 닿지 않을 때 흐린 물방울 아래에 놓는 말. Mac 을 막 켰을 때는 본체가 앱보다 늦어, 한동안은 켜지는 중으로 본다.
public struct HomeOff: View {
    let plop: Plop
    @State private var isEarly = left > 0
    @State private var isTrying = false
    @State private var showsWhy = false
    @Environment(Keeper.self) private var keeper: Keeper?

    private static let born = ContinuousClock.now
    private static var left: Double { 15 - (ContinuousClock.now - born) / .seconds(1) }

    public init(plop: Plop) { self.plop = plop }

    public var body: some View {
        VStack(spacing: 6) {
            if isEarly {
                Text(say("plop 을 켜고 있어요")).type(15, .semibold).foregroundStyle(Tone.text)
            } else {
                Text(say("plop 이 아직 안 켜졌어요")).type(15, .semibold).foregroundStyle(Tone.text)
                Text(say("맡긴 일은 그대로 있어요.")).type(13).foregroundStyle(Tone.faint)
                HStack(spacing: 8) {
                    again
                    why
                }
                .padding(.top, 12)
            }
        }
        .multilineTextAlignment(.center)
        .animation(.easeOut(duration: 0.2), value: isEarly)
        .task {
            try? await Task.sleep(for: .seconds(max(0, Self.left)))
            if !Task.isCancelled { isEarly = false }
        }
    }

    private var again: some View {
        Button(action: retry) {
            Text(isTrying ? say("다시 켜는 중") : say("다시 켜기")).type(13, .semibold).foregroundStyle(Tone.page)
                .padding(.horizontal, 14)
                .frame(height: 32)
                .glassEffect(.regular.tint(Tone.strong).interactive(), in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .disabled(isTrying)
    }

    private var why: some View {
        Button { showsWhy.toggle() } label: {
            Text(say("무엇이 문제인지 보기")).type(13, .medium).foregroundStyle(Tone.text)
                .padding(.horizontal, 12)
                .frame(height: 30)
                .overlay { RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(Tone.deep, lineWidth: 1) }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .popover(isPresented: $showsWhy, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 8) {
                Text(say("이럴 때 안 켜져요")).type(13, .semibold).foregroundStyle(Tone.text)
                ForEach([
                    say("Mac 을 막 켰다면 1분쯤 걸려요."), say("시스템 설정의 로그인 항목에서 plop 을 꺼 두었다면 다시 켜 주세요."), say("그래도 안 되면 Mac 을 다시 시작해 보세요."),
                ], id: \.self) { Text($0).type(13).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true) }
            }
            .padding(16)
            .frame(width: 300, alignment: .leading)
        }
    }

    private func retry() {
        isTrying = true
        Task {
            await keeper?.restart()
            for _ in 0..<8 where plop.reach != .live {
                plop.wake(isNewPath: true)
                try? await Task.sleep(for: .seconds(2.5))
            }
            isTrying = false
            if plop.reach != .live { plop.remark(say("아직 안 켜졌어요. 무엇이 문제인지 보기를 눌러 보세요")) }
        }
    }
}

public extension Plop {
    /// 본체에 닿지 않아 보여 줄 것이 없다. 잇는 중이어도 받아 둔 것이 있으면 그것을 보인다.
    var isOut: Bool { reach == .away || reach == .joining && !isTold }
}
#endif
