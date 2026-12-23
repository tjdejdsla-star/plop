/// 몸짓을 읽던 자리. 몸짓은 걸음마다 처음부터 다시 읽히고 끝난 대목은 건너뛴다.
/// 그래서 몸짓을 위에서 아래로 그대로 적을 수 있고, 걸음마다 새로 만드는 것이 없다.
nonisolated struct Cursor: Sendable {
    private var line = 0, reading = 0
    private var clock = 0.0, hasEntered = false, tick = 0.0
    private var notes = InlineArray<64, Double>(repeating: 0), written = 0, recalled = 0
    /// 바로 앞의 `looping` 이 마지막으로 준 시간.
    private(set) var lasted = 0.0

    /// 다시 처음부터 읽는다. tick 은 이번 걸음에 흐르는 시간.
    mutating func open(tick: Double) { self.tick = tick; reading = 0; recalled = 0 }

    private mutating func isHere() -> Bool { defer { reading += 1 }; return reading == line }
    private mutating func leave() { line += 1; clock = 0; hasEntered = false }

    /// 이만큼 이어지는 대목. 하는 동안은 간 만큼(0~1)과 지난 시간을, 끝났으면 nil.
    mutating func during(_ length: Double) -> (part: Double, time: Double)? {
        guard isHere() else { return nil }
        if hasEntered { clock += tick } else { hasEntered = true }
        guard clock < length else { leave(); return nil }
        return (clock / length, clock)
    }
    /// 그냥 기다린다. 기다리는 동안 참.
    mutating func waits(_ length: Double) -> Bool { during(length) != nil }

    /// 한 번만 하는 대목.
    mutating func once() -> Bool {
        guard isHere() else { return false }
        leave()
        return true
    }

    /// 참인 동안(길어도 most 까지) 이어지는 대목. 지난 시간을 준다.
    mutating func holding(while isTrue: @autoclosure () -> Bool, atMost most: Double = .infinity) -> Double? {
        guard isHere() else { return nil }
        guard clock < most, isTrue() else { leave(); return nil }
        clock += Tuning.dt
        return clock
    }

    /// 적어도 least 만큼, 그 뒤로는 참인 동안 이어지는 대목. 시간은 0 부터.
    mutating func looping(while isTrue: @autoclosure () -> Bool, atLeast least: Double) -> Double? {
        guard isHere() else { return nil }
        if hasEntered { clock += Tuning.dt } else { hasEntered = true }
        guard clock < least || isTrue() else { lasted = max(0, clock - Tuning.dt); leave(); return nil }
        return clock
    }

    /// 여기에 처음 왔을 때의 값. 다음부터는 다시 셈하지 않는다. `once` 안에서는 쓰지 않는다(차례가 어긋난다).
    mutating func note(_ value: @autoclosure () -> Double) -> Double {
        defer { recalled += 1 }
        if recalled < written { return notes[recalled] }
        let made = value()
        if recalled < notes.count { notes[recalled] = made; written += 1 }
        return made
    }
    mutating func note(_ value: @autoclosure () -> Int) -> Int { Int(note(Double(value()))) }
}
