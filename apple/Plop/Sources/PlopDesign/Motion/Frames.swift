import SwiftUI

/// 화면 한 장.
public nonisolated struct Frame: Sendable {
    /// 이 장이 보일 시각. 기기가 켜진 뒤로 흐른 초.
    public let time: TimeInterval
    /// 앞 장과의 사이. 첫 장은 0.
    public let step: TimeInterval
}

/// 보이는 동안 화면의 가장 빠른 속도로 다시 그린다(아이폰 프로 120Hz). 멈추거나 덮이면 쉰다.
/// `Frames { time in Circle().offset(y: sin(time * 3) * 4) }`
/// `TimelineView(.animation)` 은 아이폰에서 60 으로 묶여 쓰지 않는다.
public struct Frames<Content: View>: View {
    private let running: Bool
    private let content: (TimeInterval) -> Content
    @State private var time: TimeInterval = 0

    /// time 은 움직인 시간만 센다. 쉬었다 다시 가도 건너뛰지 않는다.
    public init(_ running: Bool = true, @ViewBuilder content: @escaping (_ time: TimeInterval) -> Content) {
        self.running = running
        self.content = content
    }

    public var body: some View {
        content(time).onFrame(running) { time += $0.step }
    }
}

public extension EnvironmentValues {
    /// 다른 화면에 덮였으면 참. 안쪽의 모든 되풀이 움직임이 쉰다.
    @Entry var resting = false
}

public extension View {
    /// 보이는 동안 화면이 그려질 때마다 부른다. Metal 이나 층을 스스로 움직일 때 쓴다.
    func onFrame(_ running: Bool = true, _ act: @escaping (Frame) -> Void) -> some View {
        modifier(FrameModifier(running: running, act: act))
    }

    /// 값이 바뀐 뒤 잠깐 화면에 높은 주사율을 부탁한다. SwiftUI 의 움직임은 부탁하는 것이 없으면 아이폰에서 60 으로 내려간다.
    func lively<T: Equatable>(_ trigger: T, for seconds: Double = 0.6) -> some View {
        modifier(LivelyChange(trigger: trigger, seconds: seconds))
    }

    /// 구르는 동안 높은 주사율을 부탁한다. ScrollView 나 List 에 붙인다.
    /// 아이폰의 화면은 굴러도 옆에 막대를 보이지 않는다. 첫 화면의 줄만 `bar` 로 보인다.
    func livelyScroll(bar: Bool = false) -> some View { modifier(LivelyScroll(bar: bar)) }
}

private struct Pulse: View {
    let running: Bool
    let act: ((Frame) -> Void)?

    var body: some View { Beat(running: running, act: act).frame(width: 1, height: 1).accessibilityHidden(true) }
}

private struct FrameModifier: ViewModifier {
    let running: Bool
    let act: (Frame) -> Void
    @Environment(\.resting) private var resting

    func body(content: Content) -> some View {
        content.background { Pulse(running: running && !resting, act: act) }
    }
}

private struct LivelyChange<T: Equatable>: ViewModifier {
    let trigger: T
    let seconds: Double
    @State private var round = 0
    @State private var moving = false

    func body(content: Content) -> some View {
        if isMac {
            content
        } else {
            content
                .background { Pulse(running: moving, act: nil) }
                .onChange(of: trigger) {
                    round += 1
                    moving = true
                }
                .task(id: round) {
                    guard moving else { return }
                    try? await Task.sleep(for: .seconds(seconds))
                    if !Task.isCancelled { moving = false }
                }
        }
    }
}

private struct LivelyScroll: ViewModifier {
    let bar: Bool
    @State private var moving = false

    func body(content: Content) -> some View {
        if isMac {
            content
        } else {
            content
                .scrollIndicators(bar ? .automatic : .hidden)
                .background { Pulse(running: moving, act: nil) }
                .onScrollPhaseChange { _, phase in moving = phase != .idle }
        }
    }
}
