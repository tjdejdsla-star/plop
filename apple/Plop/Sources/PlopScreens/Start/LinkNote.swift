import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 이어지지 않을 때만 위에 조용히 뜨는 한 줄. 누르면 까닭을 펼치고, 오른쪽에서 바로 다시 잇는다.
/// 잠깐 끊긴 것은 저절로 이어지므로 3초가 지나야 보인다.
public struct LinkNote: View {
    private let links: Links
    @State private var isLate = false
    @State private var isOpen = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ links: Links) { self.links = links }

    public var body: some View {
        ZStack {
            if isLate, isCut { note }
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
        return switch links.state {
        case .connected, .resting: false
        case .connecting, .apart: true
        }
    }

    private var note: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            HStack(spacing: Space.small) {
                Circle().fill(trouble == nil ? Tone.trace : Tone.strong).frame(width: 6, height: 6)
                Text(words).type(.sub, .medium).foregroundStyle(Tone.text)
                if plop.reach == .unpaired {
                    GlassButton(say("다시 잇기"), size: .small) { go(.pair) }
                } else if trouble != nil {
                    GlassButton(say("다시 잇기"), size: .small) { links.retry() }
                }
            }
            if isOpen, let trouble { Text(trouble.say).type(.sub).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true) }
        }
        .padding(.leading, Space.large)
        .padding(.trailing, trouble == nil && plop.reach != .unpaired ? Space.large : Space.small)
        .padding(.vertical, 6)
        .frame(minHeight: 36)
        .glass(RoundedRectangle(cornerRadius: Round.large))
        .contentShape(Rectangle())
        .onTapGesture { withAnimation(Move.small) { isOpen.toggle() } }
        .padding(.horizontal, Space.large)
        .padding(.vertical, Space.small)
        .transition(.opacity.combined(with: .offset(y: -8)))
        .accessibilityElement(children: .combine)
        .accessibilityHint(trouble == nil ? "" : say("누르면 까닭을 보여요"))
    }

    private var trouble: Trouble? { if case .apart(let trouble) = links.state { trouble } else { nil } }

    private var words: String {
        if plop.reach == .unpaired { return say("컴퓨터에서 연결을 끊었어요") }
        return trouble?.short ?? say("컴퓨터에 잇는 중")
    }
}
