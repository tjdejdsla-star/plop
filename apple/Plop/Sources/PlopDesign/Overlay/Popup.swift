import SwiftUI

public extension View {
    /// 창이나 화면의 맨 바깥에 한 번. 안에서 연 작은 메뉴가 이 위에 뜬다.
    func popups() -> some View {
        overlayPreferenceValue(PopupKey.self, alignment: .topLeading) { PopupLayer(popup: $0) }
            .transformPreference(PopupKey.self) { $0 = nil }
    }

    /// 누른 단추 바로 옆에 작은 판을 띄운다. 바깥을 누르거나 esc 로 닫힌다.
    /// `GlassButton(.dots, "더 보기") { open = true }.popup($open) { MenuList([…]) }`
    func popup<Content: View>(_ open: Binding<Bool>, _ way: PopupWay = .beside, @ViewBuilder _ content: @escaping () -> Content) -> some View {
        modifier(PopupSource(open: open, way: way, content: content))
    }
}

/// 판이 펴지는 꼴.
public enum PopupWay {
    /// 단추의 바로 옆.
    case beside
    /// 단추를 덮으며 위로. 작성칸의 더하기.
    case over
    /// 화면의 그 자리(단추)에서 유리 방울로 맺혀, 붙인 곳의 위에 그 너비로 커진다. 작성칸의 폴더 찾기.
    case bloom(from: CGRect)
    /// 붙인 곳의 바로 위에 그 너비로, 이만큼 띄워. 쓰는 동안 뜨는 고르기라 바깥도 그대로 쓸 수 있다. 위 막대나 물방울이 가리지 않는다.
    case above(CGFloat)

    var gap: CGFloat? { if case .above(let gap) = self { gap } else { nil } }
    var isOver: Bool { if case .over = self { true } else { false } }
    var seed: CGRect? { if case .bloom(let spot) = self { spot } else { nil } }
}

struct Popup {
    let id: UUID
    let anchor: Anchor<CGRect>
    let way: PopupWay
    let content: AnyView
    let close: () -> Void
}

nonisolated struct PopupKey: PreferenceKey {
    static var defaultValue: Popup? { nil }
    static func reduce(value: inout Popup?, nextValue: () -> Popup?) { value = nextValue() ?? value }
}

private struct PopupSource<Panel: View>: ViewModifier {
    @Binding var open: Bool
    let way: PopupWay
    let content: () -> Panel
    @State private var id = UUID()

    func body(content view: Content) -> some View {
        // 한 단추에 판이 둘 붙어도 닫힌 쪽이 열린 쪽을 지우지 않게, 열렸을 때만 올린다
        view.transformAnchorPreference(key: PopupKey.self, value: .bounds) { shown, anchor in
            if open { shown = Popup(id: id, anchor: anchor, way: way, content: AnyView(content()), close: { open = false }) }
        }
    }
}

/// 판 안에서 스스로 닫을 때 부른다. `@Environment(\.closePopup) private var close`
public struct PopupClose: Equatable {
    var id: UUID?
    var act: () -> Void = {}
    public func callAsFunction() { act() }
    public static func == (left: PopupClose, right: PopupClose) -> Bool { left.id == right.id }
}

public extension EnvironmentValues {
    @Entry var closePopup = PopupClose()
}

private struct PopupLayer: View {
    let popup: Popup?
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        GeometryReader { space in
            ZStack(alignment: .topLeading) {
                if let popup, let gap = popup.way.gap {
                    AboveLayout(spot: space[popup.anchor], gap: gap) { popup.content }.transition(calm ? .opacity : .opacity.combined(with: .offset(y: 6))).id(popup.id)
                } else if let popup {
                    Color.black.opacity(popup.way.isOver ? 0.045 : 0)
                        .contentShape(Rectangle())
                        .onTapGesture(perform: popup.close)
                        // 쓰던 중에 판을 열고 닫아도 글자판은 그대로 있다
                        .keepsKeys()
                        .ignoresSafeArea()
                        .accessibilityLabel(String(localized: "닫기", bundle: .module))
                        .accessibilityAddTraits(.isButton)
                    let spot = space[popup.anchor]
                    if let seed = popup.way.seed {
                        BloomLayout(bar: spot) { words(popup).modifier(Bloom(seed: seed, calm: calm)) }.transition(.bloom(calm: calm)).id(popup.id)
                    } else {
                        BesideLayout(spot: spot, over: popup.way.isOver) { panel(popup) }
                            .transition(calm || isMac ? .opacity : .scale(scale: popup.way.isOver ? 0.78 : 0.86, anchor: corner(spot, in: space.size)).combined(with: .opacity))
                            .id(popup.id)
                    }
                }
            }
            // 닫힌 판이 사라지는 사이에 남아 다음 누르기를 삼키지 않게
            .allowsHitTesting(popup != nil)
            .animation(motion, value: popup?.id)
            .lively(popup?.id)
        }
    }

    private var motion: Animation {
        guard let popup else { return .easeOut(duration: pick(0.1, 0.18)) }
        if popup.way.gap != nil { return .easeOut(duration: 0.15) }
        return pick(.easeOut(duration: 0.1), popup.way.isOver ? .smooth(duration: 0.32) : Move.small)
    }

    private func panel(_ popup: Popup) -> some View {
        words(popup).glass(RoundedRectangle(cornerRadius: popup.way.isOver ? 32 : Round.large, style: .continuous))
    }

    private func words(_ popup: Popup) -> some View {
        popup.content
            .environment(\.closePopup, PopupClose(id: popup.id, act: popup.close))
            .background {
                Button("", action: popup.close).keyboardShortcut(.cancelAction).opacity(0).accessibilityHidden(true)
            }
            // 묶음이라고 적어야 아이폰의 화면 읽기가 판 안의 줄을 읽는다. 없으면 바깥만 가려지고 판은 비어 있다
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
    }

    private func corner(_ spot: CGRect, in size: CGSize) -> UnitPoint {
        UnitPoint(x: spot.midX / max(size.width, 1), y: spot.midY / max(size.height, 1))
    }
}

/// 붙인 곳의 위에 그 너비로 놓는다. 위가 모자라면 그만큼 낮아진다.
private struct AboveLayout: Layout {
    let spot: CGRect
    let gap: CGFloat

    init(spot: CGRect, gap: CGFloat) {
        self.spot = spot
        self.gap = gap
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let panel = subviews.first else { return }
        let foot = spot.minY - gap
        let height = min(panel.sizeThatFits(ProposedViewSize(width: spot.width, height: nil)).height, max(80, foot - Space.small))
        panel.place(at: CGPoint(x: bounds.minX + spot.minX, y: bounds.minY + foot - height), proposal: ProposedViewSize(width: spot.width, height: height))
    }
}

/// 누른 자리의 아래에 놓고, 모자라면 위로, 옆이 넘치면 안쪽으로 민다.
private struct BesideLayout: Layout {
    let spot: CGRect
    let over: Bool
    private let gap: CGFloat = 6
    private let margin: CGFloat = pick(8, 12)

    init(spot: CGRect, over: Bool) {
        self.spot = spot
        self.over = over
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let panel = subviews.first else { return }
        if over {
            let room = CGSize(width: bounds.width - margin * 2, height: max(80, spot.maxY - margin))
            let wanted = panel.sizeThatFits(ProposedViewSize(width: room.width, height: nil))
            let size = CGSize(width: wanted.width, height: min(wanted.height, room.height))
            let left = min(max(spot.minX - 4, margin), max(margin, bounds.width - size.width - margin))
            panel.place(at: CGPoint(x: bounds.minX + left, y: bounds.minY + spot.maxY - size.height), proposal: ProposedViewSize(size))
            return
        }
        let below = bounds.height - spot.maxY - gap - margin
        let above = spot.minY - gap - margin
        let wanted = panel.sizeThatFits(ProposedViewSize(width: bounds.width - margin * 2, height: nil))
        let down = wanted.height <= below || below >= above
        let size = CGSize(width: wanted.width, height: min(wanted.height, max(down ? below : above, 80)))
        // 단추가 오른쪽 절반에 있으면 오른쪽 끝을 맞춘다
        let left = spot.midX > bounds.width / 2 ? spot.maxX - size.width : spot.minX
        let x = min(max(left, margin), max(margin, bounds.width - size.width - margin))
        let y = down ? spot.maxY + gap : spot.minY - gap - size.height
        panel.place(at: CGPoint(x: bounds.minX + x, y: bounds.minY + y), proposal: ProposedViewSize(size))
    }
}
