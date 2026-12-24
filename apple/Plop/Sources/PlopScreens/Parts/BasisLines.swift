import PlopData
import PlopDesign
import SwiftUI

/// 맡길 때 고른 원본과 참고 폴더, 권한. `isSmall` 은 Mac 의 좁은 칸에서.
public struct BasisLines: View {
    private let basis: Basis
    private let isSmall: Bool

    public init(_ basis: Basis, isSmall: Bool = false) { (self.basis, self.isSmall) = (basis, isSmall) }

    private var size: CGFloat { isSmall ? 12 : 13 }

    public var body: some View {
        VStack(alignment: .leading, spacing: isSmall ? 7 : 10) {
            if let folder = basis.folder { part(say("원본"), [folder]) }
            if !basis.refs.isEmpty { part(say("참고 폴더"), basis.refs) }
            if let level = basis.level { Text(say("권한 · \(level.name)")).type(size, .medium) }
        }
        .type(size)
        .foregroundStyle(Tone.text)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .contain)
    }

    @ViewBuilder private func part(_ name: String, _ paths: [String]) -> some View {
        Text(name).type(size, .semibold)
        ForEach(paths, id: \.self) { Text($0).foregroundStyle(Tone.faint).textSelection(.enabled) }
    }
}

/// 끊겨서 다른 AI 가 이어받은 일: 끊긴 AI 의 점에서 이어받은 AI 의 점으로. 아직이면 빈 고리.
struct HandoffLine: View {
    let handoff: Handoff

    var body: some View {
        HStack(spacing: 7) {
            HStack(spacing: 4) {
                EngineDot(handoff.from?.dot ?? .auto)
                Glyph(.hand, 8.5, .bold).foregroundStyle(Tone.trace)
                if let to = handoff.to { EngineDot(to.dot) } else { Circle().strokeBorder(Tone.trace, lineWidth: 1.2).frame(width: 7, height: 7) }
            }
            Text(handoff.line).type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(2).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.horizontal, 11)
        .padding(.vertical, 7)
        .background(Tone.well, in: Capsule())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(handoff.spoken)
    }
}
