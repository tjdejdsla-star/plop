import PlopDesign
import PlopWater
import SwiftUI

/// 답을 잡아끄는 손. 고무줄처럼 덜 따라오고, 놓으면 출렁이며 제자리로 돌아간다. 물도 글을 따라가야 해서 장마다 스스로 옮긴다.
@Observable final class HomeTug {
    /// 제자리에서 벗어난 만큼.
    private(set) var at = CGSize.zero
    private(set) var isPulled = false
    private(set) var isMoving = false
    @ObservationIgnored private var goal = SIMD2<Double>.zero
    @ObservationIgnored private var place = SIMD2<Double>.zero
    @ObservationIgnored private var speed = SIMD2<Double>.zero
    /// 아무리 끌어도 이만큼은 넘지 않는다.
    private static let most = 96.0

    func pull(_ by: CGSize) {
        let far = hypot(by.width, by.height), part = Self.most * (1 - exp(-far / Self.most)) / max(far, 1)
        goal = SIMD2(by.width, by.height) * part
        if !isPulled { isPulled = true }
        if !isMoving { isMoving = true }
    }

    func letGo() {
        goal = .zero
        if isPulled { isPulled = false }
    }

    func step(_ seconds: Double) {
        let (stiff, drag) = isPulled ? (300.0, 28.0) : (170.0, 15.0), count = max(1, Int((min(seconds, 0.05) * 240).rounded()))
        for _ in 0..<count {
            speed += ((goal - place) * stiff - speed * drag) / 240
            place += speed / 240
        }
        let isDone = !isPulled && (place * place).sum() < 0.05 && (speed * speed).sum() < 1
        if isDone { (place, speed, isMoving) = (.zero, .zero, false) }
        at = CGSize(width: place.x, height: place.y)
    }
}

extension View {
    /// 답을 끌면 따라오고, 위로 넉넉히 밀거나 휙 튕기면 물방울이 삼킨다. 길어서 안에서 구르는 답은 끌려오지 않는다.
    func tugged(_ tug: HomeTug, rolls: Bool, isDone: Bool, isTouched: Binding<Bool>) -> some View {
        modifier(Tugged(tug: tug, rolls: rolls, isDone: isDone, isTouched: isTouched))
    }
}

private struct Tugged: ViewModifier {
    let tug: HomeTug
    let rolls: Bool
    let isDone: Bool
    @Binding var isTouched: Bool
    @State private var isPast = false
    @GestureState private var hand: CGSize?
    @Environment(WaterDirector.self) private var water

    /// 이만큼 밀면 놓는 순간 들어간다. 빠르게 튕기면 짧아도 된다.
    private static let far = 64.0, flick = 24.0, speed = 600.0

    func body(content: Content) -> some View {
        content
            .offset(tug.at)
            .onFrame(tug.isMoving) { tug.step($0.step) }
            .contentShape(Rectangle())
            .simultaneousGesture(drag, including: rolls ? .subviews : .all)
            .onChange(of: hand) { old, new in
                isTouched = new != nil
                guard let new else { return release() }
                move(new)
            }
    }

    private var drag: some SwiftUI.Gesture {
        DragGesture(minimumDistance: 0, coordinateSpace: .global)
            .updating($hand) { now, hand, _ in hand = now.translation }
            .onEnded { now in
                let by = now.translation
                guard isDone, water.bubble.ink > 0, by.height < -10, Self.isUp(by) else { return }
                if by.height < -Self.far || by.height < -Self.flick && now.velocity.height < -Self.speed { water.takeBack() }
            }
    }

    private static func isUp(_ by: CGSize) -> Bool { by.height < 0 && abs(by.height) > abs(by.width) * 1.4 }

    private func move(_ by: CGSize) {
        guard water.bubble.ink > 0 else { return }
        if !tug.isPulled {
            guard hypot(by.width, by.height) > 10 else { return }
            water.tug()
        }
        tug.pull(by)
        let past = Self.isUp(by) && by.height < -Self.far
        if past != isPast {
            isPast = past
            if past { water.tug(isPast: true) }
        }
    }

    private func release() {
        tug.letGo()
        isPast = false
    }
}
