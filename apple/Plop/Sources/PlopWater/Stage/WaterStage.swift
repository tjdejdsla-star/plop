import SwiftUI

/// 물방울이 사는 화면. 화면의 내용을 그대로 두고 그 위에 물을 그린다. 물 뒤의 내용은 누를 수 있다.
///
///     WaterStage(water) {
///         VStack {
///             WaterHome(radius: 62)
///             WaterAnswer { id in Text(answers[id]) }
///             …
///         }
///     }
///     .onAppear { water.appear() }
public struct WaterStage<Content: View>: View {
    @Environment(\.accessibilityReduceMotion) private var isCalm
    private let water: WaterDirector, paper: Color?, light: Double, isIn: Bool, isParting: Bool, content: Content

    /// paper 는 물 뒤의 바탕 색. 흰색이나 검정이면 적지 않아도 된다. light 를 낮추면 물만 흐려진다.
    /// isIn 이 거짓이면 물이 바로 없어지고, 참이 되면 제자리에서 나타난다. isParting 은 떠나려고 누르고 있는 동안.
    public init(
        _ water: WaterDirector, paper: Color? = nil, light: Double = 1, isIn: Bool = true, isParting: Bool = false, @ViewBuilder content: () -> Content
    ) {
        (self.water, self.paper, self.light, self.isIn, self.isParting) = (water, paper, light, isIn, isParting)
        self.content = content()
    }

    public var body: some View {
        content
            .environment(water)
            .background { Color.clear.contentShape(Rectangle()).onTapGesture(coordinateSpace: .named(Space.name)) { water.tap(at: $0) } }
            .overlay {
                FlyingLetters(water: water).allowsHitTesting(false).accessibilityHidden(true)
                WaterCanvas(water: water, paper: paper)
                    .opacity(light)
                    .opacity(isParting ? 0.2 : 1)
                    .animation(isCalm ? nil : .easeOut(duration: isParting ? 0.11 : 0.15), value: isParting)
                    .opacity(isIn ? 1 : 0)
                    .animation(isCalm || !isIn ? nil : .easeOut(duration: 0.2), value: isIn)
                    .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Space.name)) } action: { water.place(stage: $0) }
                    .ignoresSafeArea()
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
            .coordinateSpace(.named(Space.name))
            .onChange(of: isCalm, initial: true) { water.isCalm = isCalm }
    }
}

/// 물과 화면이 함께 쓰는 자리의 기준.
nonisolated enum Space { static let name = "water" }

/// 큰 물방울이 쉬는 자리. 만지고 끄는 손짓과 VoiceOver 의 이름도 여기 붙는다.
public struct WaterHome: View {
    @Environment(WaterDirector.self) private var water
    @GestureState private var hand: CGPoint?
    private let radius: Double

    public init(radius: Double = 62) { self.radius = radius }

    public var body: some View {
        Color.clear
            .frame(width: radius * 2, height: radius * 2)
            .contentShape(Circle().inset(by: -Mind.around))
            #if os(macOS)
            .allowsWindowActivationEvents(true)
            #endif
            .onGeometryChange(for: CGPoint.self) { frame in
                let place = frame.frame(in: .named(Space.name))
                return CGPoint(x: place.midX, y: place.midY)
            } action: { water.place(home: $0, radius: radius) }
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { water.frame = $0 }
            .gesture(
                DragGesture(minimumDistance: 0, coordinateSpace: .named(Space.name))
                    .updating($hand) { now, place, _ in place = now.location }
                    .onEnded { water.release(at: $0.location) }
            )
            .onChange(of: hand) { old, new in
                // 손짓이 도중에 끊기면 onEnded 가 오지 않는다.
                guard let new else { return water.release(at: nil) }
                if old == nil { water.press(new) } else { water.pull(to: new) }
            }
            .accessibilityElement()
            .accessibilityLabel(Text("plop 물방울", bundle: .module))
            .accessibilityHint(hint)
            .accessibilityAddTraits(.isButton)
            .accessibilityIdentifier("plop.drop")
            .accessibilityAction { water.tap() }
    }

    private var hint: Text {
        water.answer == nil ? Text("최근 답을 꺼내요. 답이 없으면 물방울이 갈라져요.", bundle: .module) : Text("보이는 답을 물방울에 넣어요.", bundle: .module)
    }
}

/// 답이 놓이는 자리. 보일 답이 없으면 자리를 차지하지 않는다. 글은 물이 깔린 만큼만 보인다.
public struct WaterAnswer<Content: View>: View {
    @Environment(WaterDirector.self) private var water
    @State private var place: CGRect?
    private let width: CGFloat?
    private let content: (Int) -> Content

    /// 답의 번호로 그 안에 놓을 것을 만든다. width 는 글이 정말로 차지한 폭: 안에서 구르는 글은 자리를 다 쓰므로, 짧은 답의 말풍선이 글만큼만 넓으려면 알려 주어야 한다.
    public init(width: CGFloat? = nil, @ViewBuilder content: @escaping (Int) -> Content) { (self.width, self.content) = (width, content) }

    public var body: some View {
        if let id = water.answer {
            content(id)
                .modifier(InBubble(water: water))
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Space.name)) } action: { place = $0 }
                .onChange(of: Plot(place: place, width: width)) { if let frame = $1.frame { water.place(answer: frame) } }
                .id(id)
        }
    }
}

/// 말풍선이 놓일 네모.
private struct Plot: Equatable {
    let place: CGRect?, width: CGFloat?

    var frame: CGRect? {
        place.map { CGRect(origin: $0.origin, size: CGSize(width: min($0.width, width ?? $0.width), height: $0.height)) }
    }
}

public extension WaterAnswer where Content == WaterWords {
    /// `answer(_:id:)` 로 받은 글을 그대로 보인다.
    init() { self.init { WaterWords(id: $0) } }
}

/// 말풍선 속의 글.
public struct WaterWords: View {
    @Environment(WaterDirector.self) private var water
    let id: Int

    public var body: some View {
        Text(water.text(of: id)).font(.system(size: 16)).lineSpacing(6).padding(.horizontal, 10).padding(.vertical, 7)
    }
}

/// 이 뷰만 장면마다 다시 셈한다. 안의 글은 다시 만들지 않는다.
private struct InBubble: ViewModifier {
    let water: WaterDirector

    func body(content: Content) -> some View {
        content
            .mask(alignment: .topLeading) { Rectangle().frame(width: water.bubble.size.width, height: water.bubble.size.height) }
            .opacity(water.bubble.ink)
    }
}

/// 일하는 중인 줄에 앉은 작은 방울. 물방울에서 갈라져 나온 방울이 와서 앉고, 일이 끝나면 돌아간다.
public struct WaterSeat: View {
    @Environment(WaterDirector.self) private var water
    private let id: Int, radius: Double?

    /// radius 는 앉은 방울의 반지름. 주지 않으면 다른 줄과 같다(`WaterDirector.seatRadius`).
    public init(_ id: Int, radius: Double? = nil) { (self.id, self.radius) = (id, radius) }

    public var body: some View {
        WaterDrop(radius: radius ?? water.rowRadius)
            .opacity(water.seated.contains(id) ? 1 : 0)
            .onGeometryChange(for: CGPoint.self) { frame in
                let place = frame.frame(in: .named(Space.name))
                return CGPoint(x: place.midX, y: place.midY)
            } action: { water.place(row: id, at: $0) }
            .onDisappear { water.place(row: id, at: nil) }
            .accessibilityHidden(true)
    }
}

public extension View {
    /// 맡길 글을 적는 칸. 보낸 글의 글자들이 제자리에서 떠올라 이 위에서 방울로 모인다. edges 와 size 는 칸 안에서 글이 놓인 자리와 글자 크기.
    func waterField(edges: EdgeInsets = EdgeInsets(top: 14, leading: 16, bottom: 14, trailing: 16), size: Double = 17) -> some View {
        modifier(FieldPlace(writing: Writing(edges: edges, size: size)))
    }

    /// 물방울이 위로 지나갈 때 물속에 휘어 비친다. id 는 보이는 것이 달라지면 함께 달라져야 한다.
    func seenThroughWater(_ id: some Hashable) -> some View { seenThroughWater(id, as: self) }
    /// 유리나 글 칸처럼 그림으로 뜰 수 없는 것은 비칠 모습을 따로 준다.
    func seenThroughWater(_ id: some Hashable, as look: some View) -> some View { modifier(SeenThrough(id: AnyHashable(id), look: look)) }
}

private struct FieldPlace: ViewModifier {
    @Environment(WaterDirector.self) private var water: WaterDirector?
    let writing: Writing

    func body(content: Content) -> some View {
        content.onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Space.name)) } action: { water?.place(field: $0, writing) }
    }
}

private struct SeenThrough<Look: View>: ViewModifier {
    private struct Stamp: Equatable { let id: AnyHashable, isDark: Bool, type: DynamicTypeSize, scale: CGFloat }

    @Environment(\.self) private var around
    @Environment(WaterDirector.self) private var water: WaterDirector?
    @State private var key = UUID()
    @State private var size = CGSize.zero
    let id: AnyHashable, look: Look

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Space.name)) } action: { frame in
                size = frame.size
                water?.sights.move(key, to: frame)
            }
            .onChange(of: Stamp(id: id, isDark: around.colorScheme == .dark, type: around.dynamicTypeSize, scale: around.displayScale), initial: true) {
                let look = look.environment(\.self, around), scale = around.displayScale
                water?.sights.set(key) {
                    let page = ImageRenderer(content: look.frame(width: size.width, height: size.height))
                    page.scale = scale
                    return page.cgImage
                }
            }
            .onDisappear { water?.sights.remove(key) }
    }
}
