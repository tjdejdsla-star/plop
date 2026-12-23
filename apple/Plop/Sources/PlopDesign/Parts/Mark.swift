import SwiftUI

/// 줄 앞의 표시. 언제나 같은 칸을 차지해 글이 흔들리지 않는다.
public enum Mark: View, Sendable {
    /// 내 차례. 개나리 점.
    case turn
    /// 하는 중. 도는 고리.
    case running
    /// 안 본 결과. 검은 점.
    case fresh
    /// 기다림. 회색 점.
    case waiting
    /// 본 것. 자리만 남는다.
    case none

    /// 표시가 차지하는 칸. 그림이 놓이는 칸과 같아 섞여 있어도 글이 한 줄로 선다.
    public static let slot: CGFloat = pick(20, 22)

    public var body: some View {
        ZStack {
            switch self {
            case .turn: dot(Tone.turn).overlay { Circle().strokeBorder(Color.black.opacity(0.14), lineWidth: 0.5).padding(6) }
            case .running: LoopMark(.ring(side: 10, width: 1.5, color: Shade.strong)).transition(.opacity)
            case .fresh: dot(Tone.strong)
            case .waiting: dot(Tone.trace)
            case .none: Color.clear
            }
        }
        .frame(width: Self.slot, height: Self.slot)
        .animation(Move.small, value: self)
        .accessibilityElement()
        .accessibilityLabel(words)
        .accessibilityHidden(self == .none)
    }

    private func dot(_ color: Color) -> some View {
        Circle().fill(color).frame(width: 8, height: 8).transition(.scale(scale: 0.3).combined(with: .opacity))
    }

    private var words: String {
        switch self {
        case .turn: String(localized: "내 차례", bundle: .module)
        case .running: String(localized: "하는 중", bundle: .module)
        case .fresh: String(localized: "새 결과", bundle: .module)
        case .waiting: String(localized: "기다림", bundle: .module)
        case .none: ""
        }
    }
}
