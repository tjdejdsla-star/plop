#if os(macOS)
import SwiftUI

/// Mac 창의 유리 없는 단추. 평소에는 바탕이 없고, 손이 닿으면 옅은 판, 고르거나 누르면 한 단계 짙은 판이 깔린다.
public struct DeskStyle: ButtonStyle {
    private let chosen: Bool
    private let radius: CGFloat
    private let ink: Color

    public init(chosen: Bool = false, radius: CGFloat = 8, ink: Color = Tone.muted) {
        self.chosen = chosen
        self.radius = radius
        self.ink = ink
    }

    public func makeBody(configuration: Configuration) -> some View {
        DeskFace(chosen: chosen, pressed: configuration.isPressed, radius: radius, ink: ink, label: configuration.label)
    }
}

private struct DeskFace<Label: View>: View {
    let chosen: Bool
    let pressed: Bool
    let radius: CGFloat
    let ink: Color
    let label: Label
    @State private var over = false
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        label
            .foregroundStyle(chosen || over && enabled ? Tone.strong : ink)
            .contentShape(Rectangle())
            .background(plate, in: RoundedRectangle(cornerRadius: radius, style: .continuous))
            .opacity(enabled ? 1 : 0.36)
            .onHover { over = $0 }
    }

    private var plate: Color { chosen || pressed ? Tone.chosen : over && enabled ? Tone.hover : .clear }
}

/// 유리 없는 그림 단추. `DeskButton(.back, "뒤로", size: 12, side: 27) { … }`
public struct DeskButton: View {
    private let icon: Icon
    private let words: String
    private let chosen: Bool
    private let size: CGFloat
    private let side: CGFloat
    private let keys: String?
    private let action: () -> Void

    public init(
        _ icon: Icon, _ words: String, chosen: Bool = false, size: CGFloat = 14, side: CGFloat = 30, keys: String? = nil,
        action: @escaping () -> Void
    ) {
        self.icon = icon
        self.words = words
        self.chosen = chosen
        self.size = size
        self.side = side
        self.keys = keys
        self.action = action
    }

    public var body: some View {
        Button(action: action) { DeskMark(icon: icon, size: size, side: side, chosen: chosen) }
            .buttonStyle(DeskStyle(chosen: chosen))
            .accessibilityLabel(words)
            .tip(words, keys)
    }
}

/// 누르면 시스템의 메뉴가 열리는 유리 없는 단추.
public struct DeskMenu<Face: View>: View {
    private let words: String
    private let radius: CGFloat
    private let groups: () -> [[MenuItem]]
    private let face: Face

    public init(_ words: String, radius: CGFloat = 8, _ groups: @escaping () -> [[MenuItem]], @ViewBuilder face: () -> Face) {
        self.words = words
        self.radius = radius
        self.groups = groups
        self.face = face()
    }

    public var body: some View {
        Menu { MenuLines(groups()) } label: { face }
            .menuStyle(.button)
            .buttonStyle(DeskStyle(radius: radius))
            .menuIndicator(.hidden)
            .accessibilityLabel(words)
            .help(words)
    }
}

public extension DeskMenu where Face == DeskMark {
    /// 그림 하나로 된 것.
    init(_ icon: Icon, _ words: String, size: CGFloat = 14, side: CGFloat = 29, _ groups: @escaping () -> [[MenuItem]]) {
        self.init(words, groups) { DeskMark(icon: icon, size: size, side: side) }
    }
}

/// 판 없이 그림만 있는 메뉴: 제목 막대의 화면 구성과 탭 줄의 "…". 너비는 그림만큼이다.
public struct BareMenu<Lines: View>: View {
    private let icon: Icon
    private let words: String
    private let lines: Lines

    public init(_ icon: Icon, _ words: String, @ViewBuilder lines: () -> Lines) {
        self.icon = icon
        self.words = words
        self.lines = lines()
    }

    public var body: some View {
        Menu { lines } label: {
            // 이름을 그림에도 단다. 밖에만 달면 시스템이 점 셋 그림의 제 이름("더 보기")을 읽을 때가 있다
            Glyph(icon, 14).foregroundStyle(Tone.text).frame(width: 29, height: 29).accessibilityElement(children: .ignore).accessibilityLabel(words)
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(words)
    }
}

public struct DeskMark: View {
    let icon: Icon
    let size: CGFloat
    let side: CGFloat
    var chosen = false

    /// 손이 올라가면 판만 깔리고 그림의 색은 그대로다.
    public var body: some View { Glyph(icon, size).foregroundStyle(chosen ? Tone.strong : Tone.muted).frame(width: side, height: side) }
}

public extension Tone {
    /// 만든 화면을 띄워 보이는 바탕.
    static let inset = Color(Shade.gray(0xEF, 0x12))
}

public extension View {
    /// 칸 머리의 한 줄. 아래에 가는 선이 있다.
    func deskHead(_ height: CGFloat = 46) -> some View {
        frame(maxWidth: .infinity, minHeight: height, maxHeight: height, alignment: .leading)
            .overlay(alignment: .bottom) { Rectangle().fill(Tone.line).frame(height: 1) }
    }

    /// 읽고 만지는 큰 칸의 판. on 이 거짓이면 바닥에 바로 놓인다(칸을 새로 짓지 않아 굴린 자리가 남는다).
    func deskPane(_ on: Bool = true) -> some View {
        frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(on ? Tone.page : .clear)
            .clipShape(RoundedRectangle(cornerRadius: on ? 14 : 0, style: .continuous))
            .overlay { RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Tone.line, lineWidth: 0.5).opacity(on ? 1 : 0).allowsHitTesting(false) }
    }
}
#endif
