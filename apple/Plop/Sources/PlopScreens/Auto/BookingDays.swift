import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 예약을 달력에서. 날을 누르면 그날 할 것이 아래에 보인다.
struct BookingDays: View {
    @Environment(Plop.self) private var plop
    @State private var month = MonthGrid(.now)
    @State private var picked = MonthGrid.id(.now)

    var body: some View {
        VStack(alignment: .leading, spacing: Space.large) {
            Card(pad: Space.medium) {
                VStack(spacing: Space.small) {
                    head
                    Loaded(plop.auto.days(from: month.from, to: month.to)) { grid($0) } wait: { grid([]) }
                }
            }
            if let day { DayEvents(day: day) }
        }
    }

    private var day: Day? { plop.auto.days(from: month.from, to: month.to).value?.first { $0.id == picked } }

    private var head: some View {
        HStack {
            Text(month.name).type(.row, .semibold).foregroundStyle(Tone.strong).padding(.leading, Space.small)
            Spacer(minLength: 0)
            GlassRow {
                GlassButton(.back, say("지난달"), size: .small) { turn(-1) }
                GlassButton(.next, say("다음 달"), size: .small) { turn(1) }
            }
        }
    }

    private func turn(_ by: Int) {
        month = month.moved(by)
        picked = month.holds(.now) ? MonthGrid.id(.now) : month.first
    }

    private func grid(_ days: [Day]) -> some View {
        let known = Dictionary(days.map { ($0.id, $0) }) { first, _ in first }
        return VStack(spacing: 2) {
            HStack(spacing: 0) {
                ForEach(MonthGrid.names.indices, id: \.self) { Text(MonthGrid.names[$0]).type(.tag).foregroundStyle(Tone.faint).frame(maxWidth: .infinity) }
            }
            .accessibilityHidden(true)
            ForEach(month.weeks.indices, id: \.self) { week in
                HStack(spacing: 0) { ForEach(month.weeks[week]) { cell($0, known[$0.id]) } }
            }
        }
    }

    private func cell(_ spot: MonthGrid.Spot, _ day: Day?) -> some View {
        let isPicked = spot.id == picked
        let count = day?.events.count ?? 0
        return Button { picked = spot.id } label: {
            VStack(spacing: 3) {
                Text("\(spot.number)")
                    .type(.sub, spot.isToday || isPicked ? .semibold : .regular)
                    .foregroundStyle(!spot.isInside ? Tone.trace : isPicked ? Tone.inverse : Tone.text)
                    .frame(width: 26, height: 26)
                    .background { if isPicked { Circle().fill(Tone.strong) } else if spot.isToday { Circle().fill(Tone.chosen) } }
                HStack(spacing: 3) { ForEach(0..<min(count, 3), id: \.self) { _ in Circle().fill(Tone.muted).frame(width: 4, height: 4) } }.frame(height: 4)
            }
            .frame(maxWidth: .infinity, minHeight: Extent.touch + 8)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("\(spot.said), \(count)개"))
        .accessibilityAddTraits(isPicked ? .isSelected : [])
    }

    /// 목록의 끝에 적는 날: 오늘, 내일, 10월 19일.
    static func near(_ date: Date) -> String {
        let calendar = Calendar.current
        if calendar.isDateInToday(date) { return say("오늘") }
        return calendar.isDateInTomorrow(date) ? say("내일") : date.formatted(.dateTime.month().day())
    }
}

/// 고른 날에 할 것.
private struct DayEvents: View {
    let day: Day
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(day.date.map { Moment.day($0) } ?? day.id)
            if day.events.isEmpty {
                Hint(say("이날은 할 것이 없어요"))
            } else {
                Rows {
                    ForEach(day.events) { event in
                        Row(event.title, sub: event.from, note: event.time, opens: event.booking != nil, action: event.booking.map { id in { go(.booking(id)) } })
                    }
                }
            }
        }
    }
}

/// 한 달을 여섯 줄까지의 칸으로.
struct MonthGrid: Equatable {
    struct Spot: Identifiable, Equatable {
        /// "2026-12-24"
        let id: String
        let number: Int
        let isInside: Bool
        let isToday: Bool
        let said: String
    }

    let start: Date
    let weeks: [[Spot]]

    var from: String { weeks.first?.first?.id ?? "" }
    var to: String { weeks.last?.last?.id ?? "" }
    var first: String { Self.id(start) }
    var name: String { start.formatted(.dateTime.year().month(.wide)) }

    init(_ date: Date) {
        let calendar = Calendar.current
        start = calendar.dateInterval(of: .month, for: date)?.start ?? date
        let lead = (calendar.component(.weekday, from: start) - calendar.firstWeekday + 7) % 7
        let count = calendar.range(of: .day, in: .month, for: start)?.count ?? 30
        let (origin, month) = (start, calendar.component(.month, from: start))
        let spots = (0..<((lead + count + 6) / 7 * 7)).compactMap { i -> Spot? in
            guard let day = calendar.date(byAdding: .day, value: i - lead, to: origin) else { return nil }
            return Spot(
                id: Self.id(day), number: calendar.component(.day, from: day), isInside: calendar.component(.month, from: day) == month,
                isToday: calendar.isDateInToday(day), said: day.formatted(.dateTime.month(.wide).day()))
        }
        weeks = stride(from: 0, to: spots.count, by: 7).map { Array(spots[$0..<min($0 + 7, spots.count)]) }
    }

    func moved(_ by: Int) -> MonthGrid { MonthGrid(Calendar.current.date(byAdding: .month, value: by, to: start) ?? start) }
    func holds(_ date: Date) -> Bool { Calendar.current.isDate(date, equalTo: start, toGranularity: .month) }

    static func id(_ date: Date) -> String {
        let d = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", d.year ?? 0, d.month ?? 0, d.day ?? 0)
    }

    static var names: [String] {
        let calendar = Calendar.current
        let all = calendar.veryShortWeekdaySymbols
        return (0..<7).map { all[($0 + calendar.firstWeekday - 1) % 7] }
    }
}
