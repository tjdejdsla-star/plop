import PlopDesign
import SwiftUI

/// 가져오지 못한 자리에만 놓는 한 줄. 화면의 나머지는 그대로 둔다.
struct MissedLine: View {
    private let again: () async -> Void
    @State private var isTrying = false

    init(again: @escaping () async -> Void) { self.again = again }

    var body: some View {
        Button(action: retry) {
            HStack(spacing: 6) {
                Text(say("불러오지 못했어요"))
                Text(verbatim: "·").foregroundStyle(Tone.trace)
                Text(say("다시")).fontWeight(.semibold).foregroundStyle(Tone.text)
            }
            .type(.value)
            .foregroundStyle(Tone.faint)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
            .opacity(isTrying ? 0.4 : 1)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("불러오지 못했어요. 다시 불러오기"))
    }

    private func retry() {
        guard !isTrying else { return }
        isTrying = true
        Task {
            await again()
            isTrying = false
        }
    }
}

/// 파일을 열지 못한 자리. 크게 볼 때는 까닭을, 대화 옆의 살펴보기 칸에서는 짧은 말만 보인다.
struct StageFault: View {
    let words: String
    var icon = Icon.retry
    let again: () async -> Void
    #if os(macOS)
    @Environment(\.leafFoot) private var foot
    #endif

    var body: some View {
        #if os(macOS)
        if foot != nil {
            DeskEmpty(say("미리보기 불가"), .noteSide, say("다시 시도")) { Task { await again() } }
        } else {
            whole
        }
        #else
        whole
        #endif
    }

    private var whole: some View {
        Blank(words, icon) { GlassButton(say("다시 해 보기"), .retry) { Task { await again() } } }
    }
}
