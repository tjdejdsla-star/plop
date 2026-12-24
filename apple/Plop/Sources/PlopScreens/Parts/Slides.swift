import PlopDesign
import SwiftUI

/// 줄을 왼쪽으로 밀면 나오는 단추 하나.
struct SlideAct: Identifiable {
    let title: String
    let icon: Icon
    /// 지우는 일. 판이 먹색이다.
    let isDanger: Bool
    let action: () -> Void
    var id: String { title }

    init(_ title: String, _ icon: Icon, isDanger: Bool = false, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.isDanger = isDanger
        self.action = action
    }
}

extension View {
    /// 줄을 옆으로 밀면 나오는 것(아이폰. 아이패드는 길게 누르는 메뉴로만). name 은 줄이 비켜난 동안 왼쪽에 남는 이름이다. `Lines` 안의 줄에 붙인다.
    /// Mac 의 목록에는 미는 손짓이 없는데 붙여 두기만 해도 줄마다 시간이 들어서, 거기서는 아무것도 하지 않는다.
    ///
    /// inset 은 줄이 화면 끝에서 들어와 있는 만큼. end 는 단추들의 오른쪽 여백을 따로 정할 때.
    ///
    ///     Row(…).slides(row.title) { [SlideAct(say("보관"), .archive) { … }] }
    @ViewBuilder func slides(_ name: String, inset: CGFloat = Space.small, end: CGFloat? = nil, _ acts: () -> [SlideAct]) -> some View {
        #if os(iOS)
        if isPhone { modifier(SlideRow(name: name, inset: inset, end: end ?? 10 - inset, acts: acts())) } else { self }
        #else
        self
        #endif
    }

    /// 두 줄로 놓인 칸을 미는 것. 칸이 단추에 밀려 그대로 비켜나고 이름은 남지 않는다.
    @ViewBuilder func tileSlides(_ acts: () -> [SlideAct]) -> some View {
        #if os(iOS)
        if isPhone { modifier(SlideRow(name: nil, inset: 0, end: 4, acts: acts())) } else { self }
        #else
        self
        #endif
    }

    /// 밀 수 있는 줄이 든 화면에 한 번. 밀려 있는 줄이 하나뿐이고, 굴리면 닫힌다.
    @ViewBuilder func slideRoom() -> some View {
        #if os(iOS)
        modifier(SlideRoom())
        #else
        self
        #endif
    }
}

#if os(iOS)
private var isPhone: Bool { UIDevice.current.userInterfaceIdiom == .phone }

/// 단추가 나와 있는 줄. 목록에 하나뿐이라 다른 줄을 밀거나 목록을 굴리면 닫힌다.
@Observable final class SlideDesk {
    var open: UUID?
}

extension EnvironmentValues {
    @Entry var slideDesk: SlideDesk?
}

private struct SlideRoom: ViewModifier {
    @State private var desk = SlideDesk()

    func body(content: Content) -> some View {
        content
            .environment(\.slideDesk, desk)
            .onScrollPhaseChange { _, phase in if phase == .interacting { desk.open = nil } }
    }
}

private struct SlideRow: ViewModifier {
    /// 없으면 두 줄로 놓인 칸이다.
    let name: String?
    let inset: CGFloat
    let end: CGFloat
    let acts: [SlideAct]
    @State private var id = UUID()
    /// 단추가 나온 만큼.
    @State private var shift: CGFloat = 0
    @State private var isOpen = false
    @Environment(\.slideDesk) private var desk

    private var cell: CGFloat { name == nil ? 54 : acts.count > 2 ? 60 : 68 }
    private var reach: CGFloat { cell * CGFloat(acts.count) + (name == nil ? 4 : 10) }
    private var part: CGFloat { min(1, shift / reach) }
    private static let move = Animation.smooth(duration: 0.2)

    func body(content: Content) -> some View {
        if acts.isEmpty { content } else { sliding(content) }
    }

    private func sliding(_ content: Content) -> some View {
        content
            .offset(x: name == nil ? -shift : -shift * 0.24)
            // 줄의 글이 다 사라진 뒤에 이름이 나온다. 함께 보이면 두 글이 겹쳐 읽힌다
            .opacity(name == nil ? 1 : max(0, 1 - 2 * part))
            .overlay { if isOpen { Color.clear.contentShape(Rectangle()).onTapGesture(perform: close).accessibilityHidden(true) } }
            .overlay(alignment: .leading) { if shift > 0, let name { title(name) } }
            .overlay(alignment: .trailing) { if shift > 0 { buttons } }
            .modifier(SlideEdge(isOn: name == nil && shift > 0))
            .gesture(SlidePan(isOpen: isOpen, moved: moved, ended: ended))
            .onChange(of: desk?.open) { _, open in if isOpen, open != id { close() } }
            .accessibilityActions { ForEach(acts) { act in Button(act.title, action: act.action) } }
    }

    private func title(_ name: String) -> some View {
        Text(name)
            .type(.value, .semibold).foregroundStyle(Tone.strong).lineLimit(2)
            .padding(.leading, 16 - inset).padding(.trailing, reach)
            .opacity(max(0, 2 * part - 1))
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }

    private var buttons: some View {
        HStack(spacing: 0) {
            ForEach(acts) { act in
                Button { press(act) } label: { SlideFace(act: act).frame(width: cell) }.buttonStyle(DimStyle())
            }
        }
        .padding(.trailing, end)
        .offset(x: max(0, reach - shift))
    }

    private func press(_ act: SlideAct) {
        close()
        act.action()
    }

    private func moved(_ x: CGFloat) {
        // 다 나온 뒤로는 더 따라오지 않는다
        shift = min(reach, max(0, (isOpen ? reach : 0) - x))
        if desk?.open != id { desk?.open = id }
    }

    private func ended(_ speed: CGFloat) {
        let stays = isOpen ? speed < 480 && part > 0.65 : speed < -480 || part > 0.35 && speed < 480
        if stays { settle(true) } else { close() }
    }

    private func close() {
        settle(false)
        if desk?.open == id { desk?.open = nil }
    }

    private func settle(_ open: Bool) {
        isOpen = open
        withAnimation(Self.move) { shift = open ? reach : 0 }
    }
}

/// 비켜난 칸이 옆의 칸을 덮지 않게 제 자리에서 자른다.
private struct SlideEdge: ViewModifier {
    let isOn: Bool
    func body(content: Content) -> some View { content.mask { Rectangle().padding(isOn ? 0 : -400) } }
}

private struct SlideFace: View {
    let act: SlideAct

    var body: some View {
        VStack(spacing: 3) {
            Glyph(act.icon, 17, .medium).frame(height: 20)
            Text(act.title).type(.tag).lineLimit(1).minimumScaleFactor(0.8)
        }
        .foregroundStyle(act.isDanger ? Tone.inverse : Tone.strong)
        .frame(maxWidth: .infinity)
        .frame(height: 46)
        .background(act.isDanger ? Tone.strong : Tone.fill, in: RoundedRectangle(cornerRadius: 15, style: .continuous))
        .padding(.horizontal, 2.5)
        .contentShape(Rectangle())
        .dynamicTypeSize(...DynamicTypeSize.xLarge)
    }
}

/// 옆으로 미는 손짓. 화면을 넘기는 손짓과 목록을 굴리는 손짓이 이것의 판정을 기다린다.
private struct SlidePan: UIGestureRecognizerRepresentable {
    let isOpen: Bool
    let moved: (CGFloat) -> Void
    let ended: (_ speed: CGFloat) -> Void

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Judge { Judge() }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pan = UIPanGestureRecognizer()
        pan.maximumNumberOfTouches = 1
        pan.delegate = context.coordinator
        context.coordinator.isOpen = isOpen
        return pan
    }

    func updateUIGestureRecognizer(_ pan: UIPanGestureRecognizer, context: Context) { context.coordinator.isOpen = isOpen }

    func handleUIGestureRecognizerAction(_ pan: UIPanGestureRecognizer, context: Context) {
        switch pan.state {
        case .began, .changed: moved(pan.translation(in: pan.view).x)
        case .ended: ended(pan.velocity(in: pan.view).x)
        case .cancelled, .failed: ended(0)
        default: break
        }
    }

    final class Judge: NSObject, UIGestureRecognizerDelegate {
        var isOpen = false

        func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
            guard let pan = gesture as? UIPanGestureRecognizer else { return false }
            let speed = pan.velocity(in: pan.view)
            // 닫힌 줄을 오른쪽으로 미는 것은 옆 화면이나 뒤로 가는 손짓이다
            return abs(speed.x) > abs(speed.y) * 1.2 && (isOpen || speed.x < 0)
        }

        func gestureRecognizer(_ gesture: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool {
            other is UIPanGestureRecognizer
        }
    }
}
#endif
