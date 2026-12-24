import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 이어지지 않을 때만 서랍의 이름 아래에 놓이는 한 줄: 까닭과 다시 잇기.
/// 잠깐 끊긴 것은 저절로 이어지므로 3초가 지나야 보인다.
struct LinkNote: View {
    @State private var isLate = false
    @Environment(Plop.self) private var plop
    @Environment(Links.self) private var links: Links?
    @Environment(\.go) private var go

    var body: some View {
        ZStack {
            if isLate, isCut { note.transition(.opacity) }
        }
        .animation(Move.small, value: isLate)
        .task(id: isCut) {
            guard isCut else { return isLate = false }
            if plop.reach != .unpaired { try? await Task.sleep(for: .seconds(3)) }
            if !Task.isCancelled { isLate = true }
        }
    }

    /// 줄이 끊긴 것은 가게보다 줄이 먼저 안다.
    private var isCut: Bool {
        guard plop.reach == .live else { return true }
        return switch links?.state {
        case .connected, .resting, nil: false
        case .connecting, .apart: true
        }
    }

    private var note: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
            Text(words).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if plop.reach == .unpaired {
                GlassButton(say("다시 잇기"), size: .small) { go(.pair) }
            } else if trouble != nil {
                GlassButton(say("다시 잇기"), size: .small) { links?.retry() }
            }
        }
        .padding(.vertical, Space.small)
        .accessibilityElement(children: .combine)
    }

    private var trouble: Trouble? { if case .apart(let trouble) = links?.state { trouble } else { nil } }

    private var words: String {
        if plop.reach == .unpaired { return say("컴퓨터에서 연결을 끊었어요") }
        return trouble?.say ?? say("컴퓨터에 잇는 중")
    }
}
