import Foundation

extension Booking {
    /// 날마다 하는 것. 달력에 점을 찍으면 모든 날이 같아 보인다.
    public var isEveryDay: Bool {
        switch rule {
        case .daily, .every: true
        case .once, .weekly, .monthly, .nth: false
        }
    }

    /// 다음 차례부터 헤아려 이 사이에 하는 날들. 꺼 두었거나 남은 번수가 다하면 거기까지.
    public func days(from start: Date, through end: Date, _ calendar: Calendar = .current) -> [Date] {
        guard isOn, let nextAt else { return [] }
        let first = calendar.startOfDay(for: nextAt)
        var (day, left, out) = (first, left ?? .max, [Date]())
        while day <= end, left > 0, ends.map({ day <= $0 }) ?? true {
            if falls(on: day, from: first, calendar) {
                if day >= start { out.append(day) }
                // 하루에 여러 번 하는 것은 남은 번수로 며칠인지 알 수 없다
                if case .every = rule {} else { left -= 1 }
            }
            guard rule != .once, let next = calendar.date(byAdding: .day, value: 1, to: day) else { break }
            day = next
        }
        return out
    }

    private func falls(on day: Date, from first: Date, _ calendar: Calendar) -> Bool {
        // 달력은 일요일이 1, 본체는 월요일이 0
        let weekday = (calendar.component(.weekday, from: day) + 5) % 7
        switch rule {
        case .once, .daily, .every: return true
        case .weekly(let days):
            guard days.contains(weekday) else { return false }
            let monday = { (date: Date) in calendar.date(byAdding: .day, value: -((calendar.component(.weekday, from: date) + 5) % 7), to: date) ?? date }
            let gap = calendar.dateComponents([.day], from: monday(first), to: monday(day)).day ?? 0
            return (gap / 7) % max(weeks, 1) == 0
        case .monthly(let date):
            let last = calendar.range(of: .day, in: .month, for: day)?.count ?? 31
            return calendar.component(.day, from: day) == (date < 0 ? last : date)
        case .nth(let n, let wanted): return weekday == wanted && calendar.component(.weekdayOrdinal, from: day) == n
        }
    }
}
