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
        case .codex: Color(Shade.rgb(0x10A37F))
        default: Tone.trace
        }
    }

    fileprivate static let google = AngularGradient(
        colors: [0x4285F4, 0xEA4335, 0xFBBC05, 0x34A853, 0x4285F4].map { Color(Shade.rgb($0)) }, center: .center
    )
}

/// AI 하나를 나타내는 점. `EngineDot(.claude)`
public struct EngineDot: View {
    private let engine: Engine
    private let side: CGFloat

    public init(_ engine: Engine, side: CGFloat = 8) {
        self.engine = engine
        self.side = side
    }

    public var body: some View {
        ZStack {
            switch engine {
            case .gemini: Circle().fill(Engine.google)
            case .auto: Circle().strokeBorder(Tone.muted, lineWidth: max(1.25, side * 0.14))
            default: Circle().fill(engine.color)
            }
        }
        .frame(width: side, height: side)
        .accessibilityElement()
        .accessibilityLabel(engine.name)
    }
}

/// 함께 일하는 AI 여럿. 셋까지 보인다.
public struct EngineDots: View {
    private let engines: [Engine]

    public init(_ engines: [Engine]) { self.engines = Array(engines.prefix(3)) }

    public var body: some View {
        HStack(spacing: 4) {
            ForEach(engines, id: \.self) { EngineDot($0, side: 7) }
        }
    }
}
