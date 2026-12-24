import Foundation
import Metal
import Observation
import SwiftUI

/// 화면과 물 사이의 말. 화면은 무슨 일이 있었는지 알리고, 물이 하고 있는 일을 여기서 읽는다.
@Observable
public final class WaterDirector: Pool {
    /// 지금 글을 놓아야 할 답. `WaterAnswer` 가 읽는다.
    public private(set) var answer: Int?
    /// 말풍선에서 글이 보이는 만큼.
    public private(set) var bubble = WaterBubble()
    /// 방울이 앉아 있는 줄. `WaterSeat` 가 읽는다.
    public private(set) var seated: Set<Int> = []
    /// 하고 있는 몸짓.
    public private(set) var doing: Gesture?
    /// 누르면 나올 답을 품고 있다.
    public private(set) var isHolding = false
    /// 맡긴 글의 글자가 나는 동안 장면마다 는다. 날지 않으면 nil.
    private(set) var flight: Int?

    @ObservationIgnored var mind: Mind
    /// 쉬는 자리(창에서).
    @ObservationIgnored var frame: CGRect?
    /// 줄에 앉는 방울의 반지름(포인트). 정하지 않으면 큰 물방울의 크기를 따라간다.
    @ObservationIgnored public var seatRadius: Double? { didSet { if seatRadius != oldValue { fitSeats() } } }
    /// 다시 그려야 할 때 부른다.
    @ObservationIgnored var onChange: () -> Void = {}
    @ObservationIgnored private let tilt = Tilt()
    @ObservationIgnored private let sounds = Sounds()
    @ObservationIgnored private let haptics = Haptics()
    /// 큰 물방울의 쉬는 반지름(엔진 단위). 화면에서의 크기가 달라도 움직임은 같다.
    private static let rest = 57.12
    /// 한 엔진 단위의 포인트 수.
    @ObservationIgnored private(set) var unit = 1.0
    @ObservationIgnored var isCalm = false { didSet { if isCalm != oldValue { changed() } } }
    /// 아직 움직이지 못한 시간과, 화면을 떠난 때.
    @ObservationIgnored private var late = 0.0
    @ObservationIgnored private var leftAt: ContinuousClock.Instant?
    @ObservationIgnored private var sleptAt: ContinuousClock.Instant?
    /// 글 칸에 있던 글자 수와, 받은 답의 글.
    @ObservationIgnored private var length = 0
    @ObservationIgnored private var words: [Int: String] = [:]
    @ObservationIgnored private var field = CGRect.zero
    @ObservationIgnored private var writing = Writing()
    @ObservationIgnored private var flying = Flying()
    @ObservationIgnored private var sheet = CGRect.zero
    @ObservationIgnored var sights = Sights()

    /// 씨앗이 같으면 같은 차례로 움직인다.
    public init(seed: Int = .random(in: 1...1_000_000)) {
        mind = Mind(seed: seed)
        #if os(iOS)
        mind.canFall = true
        #endif
    }

    // MARK: 화면이 알리는 것

    /// 물방울이 있는 화면이 보인다. atOnce 면 맺히는 몸짓 없이 처음부터 제자리에 있다.
    public func appear(atOnce: Bool = false) {
        guard !mind.isWanted else { return }
        let gone = leftAt.map { $0.duration(to: .now) }
        mind.isBrief = gone.map { $0 < .seconds(30) } ?? false
        if let gone { mind.passed(gone / .seconds(1)) }
        mind.isSettled = atOnce || WaterOpening.isCovering
        mind.isWanted = true
        WaterOpening.shown = self
        changed()
    }
    /// 다른 화면으로 넘어간다. 물방울은 제자리에서 스러진다.
    public func leave() {
        guard mind.isWanted else { return }
        leftAt = .now
        mind.isWanted = false
        changed()
    }

    /// 앱이 뒤로 갔거나 돌아왔다.
    public func rest(_ isResting: Bool) {
        if isResting { sleptAt = sleptAt ?? .now } else if let from = sleptAt {
            sleptAt = nil
            mind.passed(from.duration(to: .now) / .seconds(1))
            changed()
        }
    }

    /// 한 줄을 맡겼다. 글이 방울로 모여 물방울에 들어간다.
    public func sent(_ text: String) {
        length = 0
        guard !isCalm else { return }
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        flying = Flying(text, size: writing.size, in: field.inset(by: writing.edges), unit: unit)
        mind.sent(flying.letters)
        flight = mind.letters == nil ? nil : 0   // 글 칸이 비는 바로 그 장면부터 글자가 보여야 한다.
        changed()
    }
    /// 글 칸의 글이 바뀔 때마다. 물방울이 귀 기울인다.
    public func heard(_ text: String) {
        defer { length = text.count }
        guard text.count > length, !isCalm else { return }
        mind.heard()
        changed()
    }
    /// 듣고 있는 목소리의 크기(0~1).
    public func heard(loudness: Double) {
        mind.water.voice = isCalm ? 0 : loudness.capped
        changed()
    }

    /// AI 가 생각하는 동안.
    public var isThinking: Bool { get { mind.isThinking } set { mind.isThinking = newValue; changed() } }
    /// 내 답을 기다리는 일이 있는 동안.
    public var isAsking: Bool { get { mind.isAsking } set { mind.isAsking = newValue; changed() } }
    /// 지금 놓인 일의 줄들. 새 줄에는 방울이 가서 앉고, 끝난 줄의 방울은 돌아온다.
    /// 줄이 드나드는 까닭이 여럿이면 new 와 done 으로 방울이 오갈 줄만 가린다. isRunning 은 그 가운데 도는 일이 있나.
    public func working(_ rows: [Int], new: Set<Int>? = nil, done: Set<Int>? = nil, isRunning: Bool? = nil) {
        mind.hasWork = isRunning
        mind.working(rows, new: new, done: done)
        changed()
    }

    /// 답이 왔다. waits 가 참이면 품고 있다가 누를 때 내쉰다. 아직 쓰이는 중이면 isGrowing 으로 내쉬고 늘 때마다 `grow` 로 알린다.
    public func answer(_ text: String, id: Int, waits: Bool = false, isGrowing: Bool = false) {
        words[id] = text
        let answer = Mind.Answer(id: id, letters: text.count, isGrowing: isGrowing)
        if waits { mind.kept = answer } else { mind.breatheOut(answer) }
        changed()
    }
    /// 쓰이는 중인 답의 글이 늘었거나 다 쓰였다. 다 쓰일 때까지는 저절로 거두지 않는다.
    public func grow(_ text: String, id: Int, isDone: Bool) {
        guard words[id] != nil else { return }
        words[id] = text
        mind.grow(id, letters: text.count, isDone: isDone)
        changed()
    }
    /// 보이는 답을 거둔다.
    public func takeBack() {
        mind.takeBack(isQuiet: false)
        changed()
    }
    /// 품고 있던 답을 거둔다. 다른 곳에서 이미 읽었다.
    public func forget() {
        mind.kept = nil
        changed()
    }
    /// 물방울을 톡 친 것과 같다.
    public func tap() {
        mind.tap(mind.water.body.at)
        changed()
    }

    /// 물소리. 물방울이 보일 때만 난다.
    public var sound: WaterSound { get { sounds.setting } set { sounds.setting = newValue } }
    /// 손끝의 톡. 설정에서 껐으면 거짓.
    @ObservationIgnored public var touches = 1.0

    // MARK: 손

    func press(_ place: CGPoint) { mind.press(point(place)); changed() }
    func pull(to place: CGPoint) { mind.pull(to: point(place)) }
    /// place 는 손을 뗀 자리. 손짓이 도중에 끊겼으면 nil 이고, 그때는 톡 친 것으로 치지 않는다.
    func release(at place: CGPoint?) {
        if mind.grip == nil { return tap(at: place) }
        if place == nil { mind.grip?.isDragging = true }
        mind.release()
        changed()
    }
    /// 물방울이 없는 곳을 톡 치면 그쪽으로 작은 방울 하나가 다녀온다.
    func tap(at place: CGPoint?) {
        guard let place, !isCalm else { return }
        mind.tap(point(place))
        changed()
    }
    /// 답을 만지거나 읽는 동안은 거두지 않는다. 놓으면 읽는 시간을 처음부터 다시 센다.
    public var isRead: Bool { get { mind.isRead } set { mind.isRead = newValue } }
    /// 답을 잡아끌기 시작했거나, 놓으면 들어갈 만큼(isPast) 밀었다.
    public func tug(isPast: Bool = false) {
        mind.tug(isPast: isPast)
        changed()
    }
    /// 말을 보내지 못했다.
    public func refuse() {
        mind.refuse()
        changed()
    }
    /// 글이 다 스미고, 답도 다 나왔고, 방울도 제 줄에 앉았다.
    public var isSettled: Bool {
        guard mind.letters == nil, mind.next == nil, mind.rows.isStill else { return false }
        switch mind.saying {
        case .nothing: return !mind.isBusy
        case .shown: return mind.bubble?.isOpen != false
        case .placing, .pouring, .closing, .taking: return false
        }
    }
    func text(of id: Int) -> String { words[id] ?? "" }

    // MARK: 자리

    func place(home: CGPoint, radius: Double) {
        if unit != radius / Self.rest {
            unit = radius / Self.rest
            fitSeats()
            place(stage: sheet)
            if field != .zero { place(field: field, writing) }
        }
        mind.water.stage.rest = Self.rest
        mind.water.stage.home = point(home)
        changed()
    }
    func place(row id: Int, at place: CGPoint?) {
        mind.rows.places[id] = place.map(point)
        changed()
    }
    func place(answer frame: CGRect) {
        mind.plot = Bubble.Plot(at: point(frame.origin), size: Point(frame.width, frame.height) / unit)
        changed()
    }
    func place(field frame: CGRect, _ writing: Writing) {
        if field != .zero { mind.letters?.move(by: Point(frame.minX - field.minX, frame.minY - field.minY) / unit) }
        (field, self.writing) = (frame, writing)
        mind.water.stage.fieldTop = frame.minY / unit
        mind.water.stage.walls.bottom = frame.minY / unit
        mind.water.stage.field = Point(frame.midX, frame.midY) / unit
    }
    /// 물을 그리는 판. 글과 줄이 놓인 자리보다 넓을 수 있다(화면 맨 위까지).
    func place(stage frame: CGRect) {
        sheet = frame
        mind.water.stage.sky = frame.minY / unit
        mind.water.stage.walls = Stage.Walls(left: frame.minX / unit, right: frame.maxX / unit, top: frame.minY / unit,
                                             bottom: (field == .zero ? frame.maxY : field.minY) / unit)
        if field == .zero { mind.water.stage.fieldTop = frame.maxY / unit }
        changed()
    }
    /// 줄에 앉은 방울의 반지름(포인트).
    var rowRadius: Double { mind.water.stage.rowRadius * unit }
    private func fitSeats() { if let seatRadius, unit > 0 { mind.water.stage.rowRadius = seatRadius / unit } }
    private func point(_ place: CGPoint) -> Point { Point(place.x, place.y) / unit }

    // MARK: 한 장

    /// 지난 시간만큼 나아간다. 밀린 시간은 버린다.
    func advance(_ seconds: Double) {
        if isCalm { mind.stand() } else {
            late += min(seconds, 0.05)
            let steps = Int((late * 240).rounded())
            late -= Double(steps) / 240
            for _ in 0..<steps { mind.step() }
            tilt.step(seconds)
        }
        publish()
    }
    private func publish() {
        let now = mind.bubble.map { WaterBubble(size: CGSize(width: $0.room.x * unit, height: $0.room.y * unit), ink: $0.ink, isLeaving: mind.isLeaving) } ?? WaterBubble()
        if bubble != now { bubble = now }
        if answer != mind.answer?.id { answer = mind.answer?.id }
        if seated != mind.rows.seated { seated = mind.rows.seated }
        if doing != mind.doing { doing = mind.doing }
        if isHolding != (mind.kept != nil) { isHolding = mind.kept != nil }
        if mind.letters != nil { flight = (flight ?? 0) + 1 } else if flight != nil { flight = nil }
        for item in mind.felt {
            if touches > 0 { haptics.play(item, touches) }
            sounds.play(item, pan: pan(of: item))
        }
        mind.felt.removeAll(keepingCapacity: true)
    }
    private func pan(of item: Mind.Felt) -> Double {
        if case .cue(_, _, let at, _, _, _) = item { (at.x - mind.water.body.at.x) / 120 } else { 0 }
    }
    private func changed() {
        if isCalm { advance(0) }
        onChange()
    }

    func drawLetters(ink: CGColor, on page: CGContext) {
        if let letters = mind.letters { flying.draw(letters, unit: unit, ink: ink, on: page) }
    }

    /// 더 그려도 달라질 것이 없다.
    var isStill: Bool { isCalm || (mind.presence == .gone && !mind.isWanted) }
    /// 가만히 숨만 쉰다.
    var isBreathing: Bool { mind.isHere && mind.water.isQuiet && mind.letters == nil && mind.bubble?.isOpen != false && mind.doing == nil }

    var ripples: Ripples? { mind.water.ripples }
    func watched(_ isWatched: Bool) { tilt.isOn = isWatched }

    func scene(size: CGSize, scale: Double, isDark: Bool, paper: SIMD3<Float>?) -> WaterScene {
        var scene = WaterScene(size: Point(size.width, size.height) / unit, pixels: scale * unit, isDark: isDark, paper: paper)
        scene.take(mind, tilt: isCalm ? .zero : tilt.value)
        scene.move(by: Point(-sheet.minX, -sheet.minY) / unit)
        return scene
    }
    /// 지금 물이 닿을 만한 곳의 뒤에 있는 것들.
    func glimpses(on device: any MTLDevice) -> [Glimpse] {
        let water = mind.water
        var low = water.body.at - water.stage.rest * 1.3, high = water.body.at + water.stage.rest * 1.3
        for drop in water.drops {
            low = pointwiseMin(low, drop.at - drop.radius)
            high = pointwiseMax(high, drop.at + drop.radius)
        }
        let reach = CGRect(x: low.x * unit, y: low.y * unit, width: (high.x - low.x) * unit, height: (high.y - low.y) * unit)
        return sights.near(reach.insetBy(dx: -40, dy: -40), from: sheet.origin, unit: unit, on: device)
    }
}

/// 글 칸에서 글이 놓인 자리와 글자 크기.
struct Writing { var edges = EdgeInsets(top: 14, leading: 16, bottom: 14, trailing: 16), size = 17.0 }

private extension CGRect {
    func inset(by edges: EdgeInsets) -> CGRect {
        CGRect(x: minX + edges.leading, y: minY + edges.top, width: max(0, width - edges.leading - edges.trailing), height: max(0, height - edges.top - edges.bottom))
    }
}

/// 말풍선에서 글이 보이는 만큼.
public struct WaterBubble: Equatable, Sendable {
    /// 글이 보일 수 있는 넓이.
    public var size = CGSize.zero
    /// 글의 진하기(0~1).
    public var ink = 0.0
    /// 곧 거둔다.
    public var isLeaving = false
}
