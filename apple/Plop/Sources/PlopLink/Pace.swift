import Foundation

/// 기다리고 쉬는 시간들. 시험에서는 짧게 바꿔 쓴다.
struct Pace: Sendable {
    /// 같은 Wi-Fi 를 먼저 두드리고 중계를 부르기까지
    var lead = Duration.milliseconds(250)
    /// 붙는 데와 인사하는 데 저마다 기다리는 시간
    var direct = Duration.seconds(4), relay = Duration.seconds(10)

    /// 이만큼 말하지 않았으면 살아 있는지 묻는다. 컴퓨터도 폰이 오래 조용하면 끊기 때문에 받기만 하는 동안에도 묻는다
    var quiet = Duration.seconds(20)
    /// 답을 기다리는 동안에는 더 일찍 묻는다
    var anxious = Duration.seconds(4)
    /// 묻고도 이만큼 조용하면 끊긴 것이다
    var deaf = Duration.seconds(6)
    /// 이만큼 조용했던 줄로는 바꾸는 요청을 보내기 전에 먼저 묻는다
    var stale = Duration.seconds(8)
    /// 망이 사라진 줄을 두고 보는 시간
    var shaky = Duration.seconds(4)
    /// 읽지 않는 답이 줄을 막고 있어도 되는 시간
    var stuck = Duration.seconds(2)

    /// 끊긴 뒤 다시 이을 때까지. 끝에 가면 마지막 것을 되풀이한다
    var rests: [Duration] = [.zero, .seconds(1), .seconds(2), .seconds(4), .seconds(8), .seconds(15), .seconds(30)]
    /// 방금 안 됐으면 요청이 몰려와도 이만큼은 다시 걸지 않는다
    var breath = Duration.seconds(1)
    /// 망이 오락가락할 때 요청이 새 줄을 기다려 주는 시간
    var hope = Duration.seconds(3)
    /// 이만큼 이어져 있었으면 처음부터 다시 센다
    var steady = Duration.seconds(5)
    /// 중계로 이어진 뒤 같은 Wi-Fi 로 옮겨 보는 때
    var climbs: [Duration] = [.zero, .seconds(2), .seconds(6), .seconds(20)]
    /// 쉬는 동안 잠깐 이은 줄을 요청이 끝난 뒤 두는 시간
    var linger = Duration.seconds(3)
    /// 앱이 쉴 때 하던 요청을 마저 기다리는 시간
    var grace = Duration.seconds(5)
}

/// 이만큼만 기다린다. 넘으면 하던 일을 그만두게 하고 error 를 던진다.
func limit<T: Sendable>(_ time: Duration, or error: any Error, _ work: @escaping @Sendable () async throws -> T) async throws -> T {
    try await withThrowingTaskGroup(of: T.self) { group in
        group.addTask { try await work() }
        group.addTask {
            try await Task.sleep(for: time)
            throw error
        }
        defer { group.cancelAll() }
        guard let first = try await group.next() else { throw error }
        return first
    }
}
