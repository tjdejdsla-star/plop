import Foundation
import Testing
@testable import PlopWater

/// 승인된 움직임을 찍어 둔 기록. 한 판에 몸짓 하나이고, 240 걸음째에 시작한다.
nonisolated struct Reference: Sendable, CustomTestStringConvertible {
    struct Felt: Sendable { let step: Int, cue: String, strength: Double }
    /// body 는 자리(x, y, 깊이)와 반지름, shape 는 겉면의 결 아홉과 빛, 물결의 세기.
    struct Moment: Sendable { let step: Int, body: [Double], shape: [Double], drops: [[Double]] }

    let name: String, seconds: Double
    var felt: [Felt] = [], moments: [Moment] = []
    var testDescription: String { name }

    static let all = load()

    private static func load() -> [Reference] {
        guard let url = Bundle.module.url(forResource: "reference", withExtension: "txt"),
              let text = try? String(contentsOf: url, encoding: .utf8) else { return [] }
        var all: [Reference] = []
        for line in text.split(separator: "\n") {
            let words = line.split(separator: " ").map(String.init)
            let numbers = words.compactMap(Double.init)
            switch words[0] {
            case "#": all.append(Reference(name: words[1], seconds: numbers[0]))
            case "!": all[all.count - 1].felt.append(Felt(step: Int(numbers[0]), cue: words[2], strength: numbers[1]))
            default:
                let drops = stride(from: 17, to: numbers.count, by: 5).map { Array(numbers[$0..<$0 + 5]) }
                all[all.count - 1].moments.append(
                    Moment(step: Int(numbers[0]), body: Array(numbers[1..<5]), shape: Array(numbers[5..<17]), drops: drops)
                )
            }
        }
        return all
    }
}

/// 기록을 찍을 때와 같은 자리에서, 같은 때에 같은 일을 시킨다.
nonisolated struct Rehearsal {
    static let start = 240
    var engine: Engine
    let gesture: Gesture?, ear: Ear.Kind?, bead: Engine.Return?, isTrail: Bool, isQuick: Bool, isRing: Bool
    private var script = Cursor()

    init(_ name: String, seed: Int = 1234) {
        engine = Engine(seed: seed)
        isRing = name == "chaseRing"
        gesture = isRing ? .chase : Gesture(rawValue: name)
        ear = Ear.Kind.allCases.first { "\($0)" == name }
        bead = Engine.Return.allCases.first { "\($0)" == name }
        isTrail = name.hasPrefix("trail")
        isQuick = name == "trailQuick"
        let amount = pow(engine.stage.rowRadius / engine.stage.rest, 2)
        for i in 0..<3 {
            let at = Point(36, 260 + 38 * Double(i))
            let drop = engine.send(amount, from: at, now: amount, speed: .zero) { $0.isOurs = false; $0.put(at) }
            engine.rows.append(Row(at: at, drop: drop))
        }
    }

    mutating func step(_ i: Int) {
        if gesture == .chase { work(Double(i - Self.start) / 240) }
        if i == Self.start { begin() }
        if isTrail { drag(i) }
        if gesture?.situation == .touching {
            if i == 120 { engine.touch(Point(0.4, -0.3), isSilent: true) }
            if i == 168 { engine.letGo() }
        }
        guard i >= Self.start, let ear else { return engine.step() }
        // 기록에서는 듣는 일이 걸음 안에서 일어나, 뒤따르는 움직임이 다음 걸음부터 돈다.
        let waiting = engine.nextSides
        engine.nextSides.removeAll()
        listen(ear)
        let late = engine.nextSides
        engine.nextSides = waiting
        engine.step()
        engine.nextSides.insert(contentsOf: late, at: 0)
    }

    private mutating func begin() {
        if let bead { engine.take(bead, from: Point(195, 268), radius: 18, speed: Point(0, -90), jolt: 0.9) }
        guard let gesture else { return }
        engine.touched = Point(0.4, -0.3)
        engine.situation = gesture.situation
        engine.act = Act(gesture: gesture, isTidy: false)
        guard gesture.situation == .splitting else { return }
        for row in engine.rows { if let id = row.drop { engine[id].goal = 0; engine[id].flow = 12 } }
    }

    /// 고리로 시작하는 것은 6초에 꼬리물기로, 24초에 다시 고리로 넘어간다. 꼬리물기로 시작하는 것은 20초부터 3초 동안 고리가 된다.
    private mutating func work(_ t: Double) {
        engine.isWorking = t < 27
        engine.isPondering = isRing ? t < 6 || t > 24 : t > 20 && t < 23
    }

    private mutating func drag(_ i: Int) {
        let t = Double(i - Self.start) / 240
        if (Self.start..<528).contains(i) { engine.drag(to: isQuick ? Point(170 * sin(t * 6), 150 * t) : Point(70 * sin(t * 4), 90 * t)) }
        if i == 528 { engine.letGo() }
    }

    private mutating func listen(_ kind: Ear.Kind) {
        script.open(tick: Tuning.dt * (1 + Tuning.Breath.pace * drift((engine.time + Tuning.dt) * 0.9, 7)))
        if script.once() { engine.startHearing(kind) }
        if script.waits(kind == .perk ? 0.35 : 0) { return }
        for letter in "ab cde f ghij kl" {
            if script.once() { engine.hearLetter(isSpace: letter == " ") }
            if script.waits(letter == " " ? 0.20 : 0.11) { return }
        }
        if script.once() { engine.stopHearing() }
    }
}
