import PlopDesign
import PlopScreens
import PlopWater
import SwiftUI

/// 앱을 새로 켤 때 한 번 나오는 장면. 떨어진 방울이 표식이 되고, 그 표식이 첫 화면의 큰 물방울이 된다. 누르면 건너뛴다.
struct Opening: View {
    let done: () -> Void
    @State private var time = 0.0
    /// 첫 화면을 짓느라 멈칫하는 동안 떨어지면 끊겨 보인다. 장이 고르게 이어지면 시작한다.
    @State private var steady = 0
    @State private var waited = 0.0
    @State private var seat: CGRect?
    @State private var isOver = false
    @Environment(\.colorScheme) private var look
    @Environment(\.accessibilityReduceMotion) private var isCalm

    var body: some View {
        GeometryReader { space in
            let word = WaterOpening.word(in: space.size), letters = WaterOpening.letters(at: time)
            paper.opacity(1 - part(from: WaterOpening.turn + 0.03, in: 0.3))
            if let seat { cover(seat) }
            WaterOpening(time: time, seat: seat)
            BrandWord(height: word.height, rise: letters.rise, set: letters.set).position(x: word.midX, y: word.midY)
        }
        .foregroundStyle(look == .dark ? .white : Color(white: 0.047))
        .ignoresSafeArea()
        .contentShape(Rectangle())
        .onTapGesture { finish(fades: true) }
        .onFrame(!isCalm && !isOver) { step(min($0.step, 0.05)) }
        .sensoryFeedback(.impact(flexibility: .soft, intensity: 0.6 * Taste.touches), trigger: time >= WaterOpening.hit) { $1 && Taste.touches > 0 }
        .sensoryFeedback(.impact(flexibility: .soft, intensity: 0.3 * Taste.touches), trigger: time >= WaterOpening.settled) { $1 && Taste.touches > 0 }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in finish(fades: true) }
        .task { await rest() }
        .onDisappear { Self.isDone = true }
        .accessibilityElement()
        .accessibilityLabel(say("plop 시작 화면"))
        .accessibilityHint(say("누르면 건너뛰어요"))
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { finish(fades: true) }
    }

    private var paper: Color { look == .dark ? .black : .white }
    private func part(from start: Double, in length: Double) -> Double { min(1, max(0, (time - start) / length)) }

    /// 밑에 있는 큰 물방울을 덮어 두었다가 제때에 걷는다. 밝은 화면은 그림자가 오른쪽 아래로 길다.
    private func cover(_ seat: CGRect) -> some View {
        let r = seat.width / 2, isDark = look == .dark, reach = r * (isDark ? 1.32 : 1.62) * 1.3, gone = part(from: WaterOpening.clears, in: 0.18)
        return RadialGradient(stops: [.init(color: paper, location: 1 / 1.3), .init(color: paper.opacity(0), location: 1)], center: .center, startRadius: 0, endRadius: reach)
            .frame(width: reach * 2, height: reach * 2)
            .position(x: seat.midX + (isDark ? 0 : r * 0.32), y: seat.midY + (isDark ? 0 : r * 0.36))
            .opacity(1 - gone * gone * (3 - 2 * gone))
    }

    // MARK: 때

    private func step(_ length: Double) {
        if time == 0 {
            waited += length
            steady = length > 0 && length < 0.025 ? steady + 1 : 0
            guard steady >= 3 || waited > 0.3 else { return }
        }
        #if DEBUG
        if let still = Trial.opening.flatMap(Double.init) { return hold(at: still) }
        #endif
        time += length
        guard time >= WaterOpening.turn else { return }
        guard let home else { return finish(fades: true) }
        // 그사이 자리가 바뀌면 튀지 않게 옮겨 간다
        if let from = seat { seat = from.moved(to: home, by: 1 - exp(-length * 24)) } else { seat = home }
        if time >= WaterOpening.clears { WaterOpening.isCovering = false }
        if time >= WaterOpening.end { finish(fades: false) }
    }

    /// 첫 화면의 큰 물방울이 화면 안에 있으면 그 자리.
    private var home: CGRect? {
        WaterOpening.home.flatMap { place in
            let window = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
            return window?.bounds.contains(place) == true ? place : nil
        }
    }

    private func rest() async {
        if isCalm {
            // 움직임을 줄인 화면에서는 멈춘 표식만 잠깐 보인다
            time = WaterOpening.turn - 0.001
            try? await Task.sleep(for: .milliseconds(700))
            return finish(fades: false)
        }
        try? await Task.sleep(for: .seconds(7))
        #if DEBUG
        if Trial.opening.flatMap(Double.init) != nil { return }
        #endif
        if !Task.isCancelled { finish(fades: true) }
    }

    private func finish(fades: Bool) {
        guard !isOver else { return }
        isOver = true
        WaterOpening.isCovering = false
        withAnimation(fades ? .easeOut(duration: 0.25) : nil, done)
    }

    #if DEBUG
    private func hold(at still: Double) {
        time = still
        if still >= WaterOpening.turn { seat = home }
    }
    #endif

    // MARK: 언제 나오나

    private static var isDone = false
    /// 앱을 새로 켰을 때만. 뒤에서 깨어났으면 나오지 않는다.
    static func claim() -> Bool {
        let isWanted = !isDone && UIApplication.shared.applicationState != .background && isAllowed
        WaterOpening.isCovering = isWanted
        return isWanted
    }
    private static var isAllowed: Bool {
        #if DEBUG
        Trial.opening != nil
        #else
        true
        #endif
    }
}

private extension CGRect {
    func moved(to other: CGRect, by part: Double) -> CGRect {
        CGRect(x: minX + (other.minX - minX) * part, y: minY + (other.minY - minY) * part, width: width + (other.width - width) * part, height: height + (other.height - height) * part)
    }
}
