import Foundation

public extension Moment {
    /// 걸린 시간: 1분 안쪽, 4분, 1시간 20분.
    static func span(_ seconds: Int) -> String {
        let minutes = seconds / 60
        if minutes < 1 { return say("1분 안쪽") }
        if minutes < 60 { return say("\(minutes)분") }
        return minutes % 60 == 0 ? say("\(minutes / 60)시간") : say("\(minutes / 60)시간 \(minutes % 60)분")
    }

    /// 초까지 적는다: 11초, 1분 30초, 2시간 5분.
    static func exact(_ seconds: Int) -> String {
        let minutes = seconds / 60, rest = seconds % 60
        if minutes < 1 { return say("\(rest)초") }
        if minutes < 60 { return rest == 0 ? say("\(minutes)분") : say("\(minutes)분 \(rest)초") }
        return span(seconds)
    }

    /// 답을 기다리는 남은 시간: 42분 남음, 3시간 남음, 곧 지나가요. 지났으면 nil.
    static func left(until end: Date, now: Date = .now) -> String? {
        let seconds = Int(end.timeIntervalSince(now))
        if seconds <= 0 { return nil }
        // 오래 남았으면 분까지 세지 않는다
        if seconds >= 172_800 { return say("\(seconds / 86400)일 남음") }
        if seconds >= 7200 { return say("\(seconds / 3600)시간 남음") }
        return seconds < 60 ? say("곧 지나가요") : say("\(span(seconds)) 남음")
    }
}
