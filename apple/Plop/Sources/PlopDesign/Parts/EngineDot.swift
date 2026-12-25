import SwiftUI

/// 일을 맡는 AI. 화면에서는 색 점으로만 나타내고, 점 옆에 이름을 또 적지 않는다.
public enum Engine: String, CaseIterable, Sendable {
    case claude, gemini, codex, local, auto

    /// 모르는 이름은 이 컴퓨터의 AI 로 본다. 빈 이름은 알아서 고르기.
    public init(_ name: String) {
        self = name.isEmpty ? .auto : Engine(rawValue: name.lowercased()) ?? .local
    }

    /// 화면 읽기에 쓰는 이름.
    public var name: String {
        switch self {
        case .claude: "Claude"
        case .gemini: "Gemini"
        case .codex: "Codex"
        case .local: String(localized: "이 컴퓨터의 AI", bundle: .module)
        case .auto: String(localized: "알아서", bundle: .module)
        }
    }

    fileprivate var color: Color {
        switch self {
        case .claude: Color(Shade.rgb(0xD97757))
        case .gemini: Color(Shade.rgb(0x7D8CF6))
        case .codex: Color(Shade.rgb(0x10A37F))
        default: Color(Shade.rgb(0x9A9A9A))
        }
    }
}

/// AI 하나를 나타내는 점. `EngineDot(.claude)`
public struct EngineDot: View {
    private let engine: Engine
    private let side: CGFloat
    private let isFlat: Bool

    /// `isFlat` 은 반사 없이. 계정 줄과 작성칸의 큰 점만 이렇다.
    public init(_ engine: Engine, side: CGFloat = 7, isFlat: Bool = false) {
        self.engine = engine
        self.side = side
        self.isFlat = isFlat
    }

    public var body: some View {
        ZStack {
            switch engine {
            case .auto: Circle().strokeBorder(Tone.faint, lineWidth: min(1.5, max(1.25, side * 0.14)))
            default: Circle().fill(engine.color)
            }
        }
        .frame(width: side, height: side)
        .overlay { if engine != .auto, !isFlat { Sheen() } }
        .accessibilityElement()
        .accessibilityLabel(engine.name)
    }
}

/// 채운 점 위에 얹는 반사. 위가 밝고 아래가 조금 어둡다. `Circle().fill(…).overlay { Sheen() }`
public struct Sheen: View {
    public init() {}

    public var body: some View {
        Circle()
            .fill(LinearGradient(
                stops: [
                    .init(color: .white.opacity(0.32), location: 0), .init(color: .white.opacity(0), location: 0.28),
                    .init(color: .black.opacity(0), location: 0.72), .init(color: .black.opacity(0.15), location: 1),
                ], startPoint: .top, endPoint: .bottom))
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// 함께 일하는 AI 여럿. 셋까지 보인다.
public struct EngineDots: View {
    private let engines: [Engine]

    public init(_ engines: [Engine]) { self.engines = Array(engines.prefix(3)) }

    public var body: some View {
        HStack(spacing: 4) {
            ForEach(engines, id: \.self) { EngineDot($0, side: 6) }
        }
    }
}
