import SwiftUI

public extension View {
    /// 창이나 화면의 맨 바깥에 한 번. 안에서 연 작은 메뉴가 이 위에 뜬다.
    func popups() -> some View {
        overlayPreferenceValue(PopupKey.self, alignment: .topLeading) { PopupLayer(popup: $0) }
            .transformPreference(PopupKey.self) { $0 = nil }
    }

    /// 누른 단추 바로 옆에 작은 판을 띄운다. 바깥을 누르거나 esc 로 닫힌다.
    /// `GlassButton(.dots, "더 보기") { open = true }.popup($open) { MenuList([…]) }`
    /// over 이면 단추 옆이 아니라 단추를 덮으며 위로 펴진다. 작성칸의 더하기가 그렇다.
    func popup<Content: View>(_ open: Binding<Bool>, over: Bool = false, @ViewBuilder _ content: @escaping () -> Content) -> some View {
        modifier(PopupSource(open: open, over: over, content: content))
    }
}

struct Popup {
    let id: UUID
    let anchor: Anchor<CGRect>
    let over: Bool
    let content: AnyView
    let close: () -> Void
}

nonisolated struct PopupKey: PreferenceKey {
    static var defaultValue: Popup? { nil }
    static func reduce(value: inout Popup?, nextValue: () -> Popup?) { value = nextValue() ?? value }
}

private struct PopupSource<Panel: View>: ViewModifier {
    @Binding var open: Bool
    let over: Bool
    let content: () -> Panel
    @State private var id = UUID()

    func body(content view: Content) -> some View {
        // 한 단추에 판이 둘 붙어도 닫힌 쪽이 열린 쪽을 지우지 않게, 열렸을 때만 올린다
        view.transformAnchorPreference(key: PopupKey.self, value: .bounds) { shown, anchor in
            if open { shown = Popup(id: id, anchor: anchor, over: over, content: AnyView(content()), close: { open = false }) }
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
                if let popup {
                    Color.black.opacity(popup.over ? 0.045 : 0)
                        .contentShape(Rectangle())
                        .onTapGesture(perform: popup.close)
                        .ignoresSafeArea()
                        .accessibilityLabel(String(localized: "닫기", bundle: .module))
                        .accessibilityAddTraits(.isButton)
                    let spot = space[popup.anchor]
                    BesideLayout(spot: spot, over: popup.over) { panel(popup) }
                        .transition(calm || isMac ? .opacity : .scale(scale: popup.over ? 0.78 : 0.86, anchor: corner(spot, in: space.size)).combined(with: .opacity))
                        .id(popup.id)
                }
            }
            // 닫힌 판이 사라지는 사이에 남아 다음 누르기를 삼키지 않게
            .allowsHitTesting(popup != nil)
            .animation(pick(.easeOut(duration: 0.1), Move.small), value: popup?.id)
            .lively(popup?.id)
        }
    }

    private func panel(_ popup: Popup) -> some View {
        popup.content
            .environment(\.closePopup, PopupClose(id: popup.id, act: popup.close))
            .glass(RoundedRectangle(cornerRadius: popup.over ? 32 : Round.large, style: .continuous))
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
