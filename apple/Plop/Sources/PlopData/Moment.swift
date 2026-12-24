import Foundation

/// 때를 부르는 말. 그리는 동안 부르지 말고, 값을 만들 때 한 번만 부른다.
public enum Moment {
    /// 날짜 구분선: 오늘, 어제, 12월 21일 월요일.
    public static func day(_ date: Date, now: Date = .now) -> String {
        near(date, now) ?? date.formatted(isSameYear(date, now) ? .dateTime.month(.wide).day().weekday(.wide) : .dateTime.year().month(.wide).day())
    }

    /// 목록의 꼬리: 방금, 5분 전, 3시간 전, 어제, 12월 21일.
    public static func ago(_ date: Date, now: Date = .now) -> String {
        let minutes = Int(now.timeIntervalSince(date) / 60)
        if minutes < 1 { return say("방금") }
        if minutes < 60 { return say("\(minutes)분 전") }
        if minutes < 24 * 60, Calendar.current.isDate(date, inSameDayAs: now) { return say("\(minutes / 60)시간 전") }
        return near(date, now) ?? short(date, now: now)
    }

    /// 앞으로 올 때: 오늘 오후 8:00, 내일 오전 9:00, 12월 28일 오전 9:00.
    public static func next(_ date: Date, now: Date = .now) -> String {
        let calendar = Calendar.current
        let isTomorrow = calendar.date(byAdding: .day, value: 1, to: now).map { calendar.isDate(date, inSameDayAs: $0) } ?? false
        let day = calendar.isDate(date, inSameDayAs: now) ? say("오늘") : isTomorrow ? say("내일") : short(date, now: now)
        return "\(day) \(time(date))"
    }

    /// 찾은 말의 때: 오늘 14:08, 12월 21일(월) 09:05.
    public static func stamp(_ date: Date, now: Date = .now) -> String {
        let clock = Date.VerbatimFormatStyle(
            format: "\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits)", timeZone: .current, calendar: .current)
        return "\(self.date(date, now: now)) \(date.formatted(clock))"
    }

    public static func time(_ date: Date) -> String { date.formatted(.dateTime.hour().minute()) }

    /// 대화 사이의 때: 오늘 9:10, 10월 14일(수) 11:10. 지난 대화에서는 시각을 두 자리로 맞춘다(09:10).
    public static func mark(_ date: Date, isPadded: Bool = false, now: Date = .now) -> String {
        let day = near(date, now) ?? say("\(short(date, now: now))(\(date.formatted(.dateTime.weekday(.abbreviated))))")
        return "\(day) \(isPadded ? clock(date) : hour(date))"
    }

    /// 앞의 0 을 뺀 시각: 9:05, 21:00.
    public static func hour(_ date: Date) -> String {
        let time = clock(date)
        return time.hasPrefix("0") ? String(time.dropFirst()) : time
    }

    private static func near(_ date: Date, _ now: Date) -> String? {
        let calendar = Calendar.current
        if calendar.isDate(date, inSameDayAs: now) { return say("오늘") }
        guard let yesterday = calendar.date(byAdding: .day, value: -1, to: now) else { return nil }
        return calendar.isDate(date, inSameDayAs: yesterday) ? say("어제") : nil
    }

    /// 요일 없는 날: 12월 21일. 다른 해면 해까지.
    public static func short(_ date: Date, now: Date = .now) -> String {
        date.formatted(isSameYear(date, now) ? .dateTime.month().day() : .dateTime.year().month().day())
    }

    private static func isSameYear(_ a: Date, _ b: Date) -> Bool { Calendar.current.isDate(a, equalTo: b, toGranularity: .year) }
}

/// 날이 바뀌는 자리를 찾는다. 달력은 날이 바뀔 때만 들춰서 긴 대화도 금방 훑는다.
public struct DayLine: Sendable {
    private var span: DateInterval?

    public init() {}

    /// 앞의 것과 다른 날이면 그날의 이름.
    public mutating func turn(to date: Date?) -> String? {
        guard let date else { return nil }
        if let span, date >= span.start, date < span.end { return nil }
        span = Calendar.current.dateInterval(of: .day, for: date)
        return Moment.day(date)
    }
}
