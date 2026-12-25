import Foundation

public extension Moment {
    /// 하루: 오늘, 내일, 어제, 12월 7일(월).
    static func date(_ date: Date, now: Date = .now) -> String {
        if let word = near(date, now, (say("어제"), say("오늘"), say("내일"))) { return word }
        return say("\(date.formatted(.dateTime.month().day()))(\(date.formatted(.dateTime.weekday(.abbreviated))))")
    }

    /// 다음 때: "오늘 낮 · 17분 뒤", 먼 것은 "12월 7일(월)".
    static func soon(_ date: Date, now: Date = .now) -> String {
        let hour = Calendar.current.component(.hour, from: date)
        let today: String, tomorrow: String
        switch hour {
        case ..<6: (today, tomorrow) = (say("오늘 새벽"), say("내일 새벽"))
        case ..<12: (today, tomorrow) = (say("오늘 아침"), say("내일 아침"))
        case ..<18: (today, tomorrow) = (say("오늘 낮"), say("내일 낮"))
        default: (today, tomorrow) = (say("오늘 밤"), say("내일 밤"))
        }
        let head = near(date, now, (say("어제"), today, tomorrow)) ?? Self.date(date, now: now)
        let seconds = Int(date.timeIntervalSince(now))
        guard seconds >= 0, seconds < 12 * 3600 else { return head }
        return "\(head) · \(say("\(span(max(60, seconds))) 뒤"))"
    }

    /// 한도가 풀리는 때: "2시간 59분 뒤 풀려요", 먼 것은 "토요일 오후 5:00에 풀려요".
    static func opens(_ date: Date, now: Date = .now) -> String {
        let left = Int(date.timeIntervalSince(now) / 60)
        guard (1..<720).contains(left) else { return say("\(weekday(date, now: now))에 풀려요") }
        let (hours, minutes) = left.quotientAndRemainder(dividingBy: 60)
        if hours == 0 { return say("\(minutes)분 뒤 풀려요") }
        return minutes == 0 ? say("\(hours)시간 뒤 풀려요") : say("\(hours)시간 \(minutes)분 뒤 풀려요")
    }

    /// 한도는 길어야 이레라 요일이 날짜보다 빨리 읽힌다: "토요일 오후 5:00".
    static func weekday(_ date: Date, now: Date = .now) -> String {
        "\(near(date, now, (say("어제"), say("오늘"), say("내일"))) ?? date.formatted(.dateTime.weekday(.wide))) \(time(date))"
    }

    /// 좁은 자리에 적는 때: 오늘이면 "18:29", 아니면 "목 18:29".
    static func brief(_ date: Date, now: Date = .now) -> String {
        let isToday = Calendar.current.isDate(date, inSameDayAs: now)
        return isToday ? clock(date) : "\(date.formatted(.dateTime.weekday(.abbreviated))) \(clock(date))"
    }

    /// 둥근 시계 없이 읽는 시각: 07:30, 21:00.
    static func clock(_ date: Date) -> String {
        let part = Calendar.current.dateComponents([.hour, .minute], from: date)
        return String(format: "%02d:%02d", part.hour ?? 0, part.minute ?? 0)
    }

    private static func near(_ date: Date, _ now: Date, _ words: (String, String, String)) -> String? {
        let calendar = Calendar.current
        for (step, word) in zip([-1, 0, 1], [words.0, words.1, words.2]) {
            if let day = calendar.date(byAdding: .day, value: step, to: now), calendar.isDate(date, inSameDayAs: day) { return word }
        }
        return nil
    }
}

public extension Booking {
    /// 얼마나 자주. 시각을 뺀 말이라 큰 시각 옆에 둔다: "평일", "매주 월요일".
    var often: String {
        let part = #"\s*(오전|오후|아침|낮|저녁|밤|새벽|at)?\s*"#
        let bare = [#"\d{1,2}시(\s*\d{1,2}분|\s*반)?(\s*에)?"#, #"\d{1,2}:\d{2}(\s*(AM|PM))?(\s*에)?"#].reduce(when) { words, time in
            words.replacingOccurrences(of: part + time, with: "", options: .regularExpression)
        }
        let words = bare.trimmingCharacters(in: CharacterSet(charactersIn: " ·,"))
        return words.isEmpty ? nextAt.map { Moment.date($0) } ?? say("한 번") : words
    }
}
