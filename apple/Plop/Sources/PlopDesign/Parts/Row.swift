import SwiftUI

/// 줄 하나. 앞에 표시나 그림, 가운데 제목과 둘째 줄, 오른쪽에 시각이나 값.
/// `Row("작은 전시회", sub: "초대장 문구를 다듬는 중", mark: .running, note: "2분", chosen: true) { open() }`
public struct Row<Lead: View, Tail: View>: View {
    private let title: String
    private let sub: String?
    private let note: String?
    private let chosen: Bool
    private let opens: Bool
    private let action: (() -> Void)?
    private let lead: Lead
    private let tail: Tail
    @Environment(\.rowRoom) private var room
    @Environment(\.rowInk) private var ink
    @Environment(\.rowDot) private var dot
    @Environment(\.dynamicTypeSize) private var textSize

    /// opens 는 오른쪽에 꺾쇠를 붙인다. action 이 없으면 누를 수 없는 줄이다.
    public init(
        _ title: String, sub: String? = nil, note: String? = nil, chosen: Bool = false, opens: Bool = false,
        action: (() -> Void)? = nil, @ViewBuilder lead: () -> Lead, @ViewBuilder tail: () -> Tail
    ) {
        self.title = title
        self.sub = sub
        self.note = note
        self.chosen = chosen
        self.opens = opens
        self.action = action
        self.lead = lead()
        self.tail = tail()
    }

    public var body: some View {
        if let action {
            Button(action: action) { face }
                .buttonStyle(RowStyle(chosen: chosen))
                .spot(chosen)
                .accessibilityAddTraits(chosen ? .isSelected : [])
        } else {
            face.foregroundStyle(Tone.text)
        }
    }

    private var face: some View {
        HStack(spacing: room.gap) {
            lead
            VStack(alignment: .leading, spacing: pick(2, 4)) {
                Text(title)
                    .type(.row, chosen ? .semibold : room.weight)
                    .foregroundStyle(ink ?? (chosen ? Tone.strong : Tone.text))
                    .hangs(dot)
                if let sub { under(sub).foregroundStyle(room.sub).lineLimit(textSize.isAccessibilitySize ? 4 : room.lines) }
            }
            .lineLimit(textSize.isAccessibilitySize ? 3 : room.titleLines)
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            if let note { Text(note).type(room.note, .regular).foregroundStyle(Tone.faint).lineLimit(1).layoutPriority(1) }
            tail
            if opens { Glyph(.next, pick(10, 13), .semibold).foregroundStyle(Tone.trace) }
        }
        .padding(.horizontal, room.side)
        .padding(.vertical, room.lines > 1 && !(isMac && sub == nil) ? pick(10, 8) : 6)
        .frame(minHeight: sub == nil ? room.height : room.tall)
        .contentShape(Rectangle())
    }

    @ViewBuilder private func under(_ words: String) -> some View {
        if room.isFine { Text(words).type(12) } else { Text(words).type(.sub) }
    }
}

public extension Row where Lead == Mark?, Tail == EmptyView {
    /// 표시가 있는 줄. 스레드와 일의 목록.
    init(
        _ title: String, sub: String? = nil, mark: Mark? = nil, note: String? = nil, chosen: Bool = false,
        opens: Bool = false, action: (() -> Void)? = nil
    ) {
        self.init(title, sub: sub, note: note, chosen: chosen, opens: opens, action: action) { mark } tail: { EmptyView() }
    }
}

public extension Row where Lead == RowIcon {
    /// 그림이 있는 줄. 메뉴와 설정.
    init(
        _ title: String, _ icon: Icon, sub: String? = nil, note: String? = nil, chosen: Bool = false,
        opens: Bool = false, action: (() -> Void)? = nil, @ViewBuilder tail: () -> Tail = { EmptyView() }
    ) {
        self.init(title, sub: sub, note: note, chosen: chosen, opens: opens, action: action) {
            RowIcon(icon, chosen: chosen)
        } tail: { tail() }
    }
}

/// 줄 앞의 그림. 고르면 속이 찬다.
public struct RowIcon: View {
    private let icon: Icon
    private let chosen: Bool

    public init(_ icon: Icon, chosen: Bool = false) {
        self.icon = icon
        self.chosen = chosen
    }

    @Environment(\.rowRoom) private var room

    public var body: some View {
        if !isMac || room != .card {
            Glyph(icon, filled: chosen)
                .foregroundStyle(chosen ? Tone.strong : Tone.muted)
                .frame(width: Mark.slot)
        } else if icon == .plus {
            // Mac 의 설정 줄에는 그림이 없다. 더하는 줄만 앞에 더하기가 있다
            Glyph(icon, 12, .semibold).foregroundStyle(Tone.muted).frame(width: 16)
        }
    }
}

/// 안을 스스로 그리는 줄. 누르는 느낌과 고른 판은 `Row` 와 같다. 여백은 안에서 준다.
/// `RowButton(chosen: true, action: open) { … }`
public struct RowButton<Label: View>: View {
    private let chosen: Bool
    private let action: () -> Void
    private let label: Label

    public init(chosen: Bool = false, action: @escaping () -> Void, @ViewBuilder label: () -> Label) {
        self.chosen = chosen
        self.action = action
        self.label = label()
    }

    public var body: some View {
        Button(action: action) { label.contentShape(Rectangle()) }
            .buttonStyle(RowStyle(chosen: chosen))
            .spot(chosen)
            .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

private struct RowStyle: ButtonStyle {
    let chosen: Bool

    func makeBody(configuration: Configuration) -> some View {
        RowPlate(chosen: chosen, pressed: configuration.isPressed, label: configuration.label)
    }
}

private struct RowPlate<Label: View>: View {
    let chosen: Bool
    let pressed: Bool
    let label: Label
    @Environment(\.rowRoom) private var room
    @Environment(\.hasDrop) private var hasDrop
    @State private var over = false

    var body: some View {
        label
            .background {
                // 판이 없는 줄이 거의 모두라, 없을 때는 그림도 두지 않는다
                if let tone { RoundedRectangle(cornerRadius: room.radius, style: .continuous).fill(tone).padding(.horizontal, room.bleed) }
            }
            .onHover { over = $0 }
            .animation(pressed ? nil : Move.small, value: pressed)
    }

    private var tone: Color? {
        if chosen && !hasDrop { return Tone.chosen }
        return !chosen && (pressed || over) ? Tone.hover : nil
    }
}

/// 줄이 놓이는 자리의 치수.
struct RowRoom: Equatable {
    var side: CGFloat
    var height: CGFloat
    var tall: CGFloat
    var gap: CGFloat
    var radius: CGFloat
    var weight: Font.Weight
    /// 오른쪽 글. 목록에서는 시각이라 작고, 설정에서는 고른 값이라 읽는 크기다.
    var note: TypeStep
    /// 작은 글의 줄 수. 목록은 훑는 것이라 한 줄, 설정의 풀이말은 끝까지 읽혀야 한다.
    var lines = 1
    var titleLines = 1
    /// 둘째 줄의 색.
    var sub = Tone.faint
    /// 둘째 줄을 한 단계 작게.
    var isFine = false

    static let list = RowRoom(
        side: pick(10, 12), height: Extent.row, tall: Extent.rowTall, gap: pick(8, 14), radius: pick(Round.medium, 0),
        weight: pick(.medium, .regular), note: pick(.tag, .sub), titleLines: pick(1, 2), sub: pick(Tone.faint, Tone.muted)
    )
    static let card = RowRoom(
        side: Space.row, height: pick(41, 44), tall: pick(56, 60), gap: 14, radius: 0,
        weight: pick(.medium, .regular), note: pick(.sub, .value), lines: 2, titleLines: pick(1, 2), sub: pick(Tone.faint, Tone.muted), isFine: isMac
    )
    static let dense = RowRoom(
        side: list.side, height: pick(32, 44), tall: pick(46, 56), gap: list.gap, radius: pick(9, 14),
        weight: .regular, note: .tag
    )
}

private extension RowRoom {
    /// 아이폰의 줄은 누르면 화면 끝에서 끝까지 어두워진다.
    var bleed: CGFloat { isMac ? 0 : side - Space.side }
}

extension EnvironmentValues {
    @Entry var rowRoom = RowRoom.list
    @Entry var rowInk: Color?
    @Entry var rowDot: Engine?
}

extension ContainerValues {
    @Entry var rowLine: CGFloat?
    @Entry var rowLineHeight: CGFloat = 1
}

public extension View {
    /// `Rows` 안에서 이 줄 아래의 선이 시작할 자리와 굵기.
    func rowLine(from: CGFloat, height: CGFloat = 1) -> some View { containerValue(\.rowLine, from).containerValue(\.rowLineHeight, height) }

    /// 안의 줄을 낮고 촘촘하게. Mac 의 프로젝트 나무와 작은 메뉴에 쓴다.
    func denseRows() -> some View { environment(\.rowRoom, .dense) }

    /// 안의 줄 제목의 색. 프로젝트 방에서 스레드 이름을 파랗게 할 때만 쓴다.
    func rowInk(_ ink: Color) -> some View { environment(\.rowInk, ink) }

    /// 안의 줄 제목 왼쪽에 거는 AI 점. 글의 자리는 그대로다.
    func rowDot(_ engine: Engine?) -> some View { environment(\.rowDot, engine) }

    /// 글의 첫 줄 왼쪽 바깥에 AI 점 하나를 건다. `Row` 를 쓰지 않는 줄에 붙인다.
    func hangs(_ engine: Engine?) -> some View {
        overlay(alignment: .topLeading) { if let engine { EngineDot(engine, side: 6).frame(width: 20, height: 21).offset(x: -26) } }
    }
}

/// 한 묶음의 줄들. 사이에 가는 선을 저절로 넣는다. 설정에 쓴다.
/// Mac 은 테두리 상자 하나에 담고, 아이폰은 종이에 바로 놓아 선이 글에서 시작해 화면 끝까지 간다.
public struct Rows<Content: View>: View {
    private let inset: CGFloat
    private let isLined: Bool
    private let content: Content

    /// icons 가 참이면 선이 그림을 지나 글이 시작하는 자리에서 시작한다.
    public init(icons: Bool = false, isLined: Bool = true, @ViewBuilder content: () -> Content) {
        let room = RowRoom.card
        self.isLined = isLined
        inset = isMac ? 0 : room.side + (icons ? Mark.slot + room.gap : 0)
        self.content = content()
    }

    public var body: some View {
        VStack(spacing: 0) {
            Group(subviews: content) { rows in
                ForEach(rows) { row in
                    row
                    if isLined, row.id != rows.last?.id {
                        let height = row.containerValues.rowLineHeight
                        Hairline(from: row.containerValues.rowLine ?? inset, pick(Tone.rule, Tone.line), height: height)
                            .padding(.trailing, pick(0, -Space.side)).padding(.bottom, -height)
                    }
                }
            }
        }
        .environment(\.rowRoom, .card)
        #if os(macOS)
        .clipShape(box)
        .overlay { box.strokeBorder(Tone.rule, lineWidth: 1).allowsHitTesting(false) }
        .environment(\.glassRoom, .card)
        #endif
    }

    #if os(macOS)
    private var box: RoundedRectangle { RoundedRectangle(cornerRadius: 12, style: .continuous) }
    #endif
}
