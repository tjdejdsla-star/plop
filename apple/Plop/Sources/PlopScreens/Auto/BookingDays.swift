import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 예약을 달력에서. 날을 누르면 그날 할 것이 아래에 보인다.
struct BookingDays: View {
    @Environment(Plop.self) private var plop
    @State private var month = MonthGrid(.now)
    @State private var picked = MonthGrid.id(.now)
    @State private var todos: [String: [DayTodo]] = [:]

    var body: some View {
        // 몸으로 가는 약속은 본체가 날마다 적어 준다. plop 이 할 일은 예약의 때에서 헤아린다
        let shelf = plop.auto.days(from: month.from, to: month.to)
        VStack(alignment: .leading, spacing: Space.large) {
            Card(pad: Space.medium) {
                VStack(spacing: Space.small) {
                    head
                    grid
                }
            }
            DayTodos(date: month.weeks.joined().first { $0.id == picked }?.date, todos: todos[picked] ?? [])
        }
        .task(id: month) { await shelf.watch() }
        .onChange(of: plop.auto.bookings, initial: true) { gather(shelf.value) }
        .onChange(of: shelf.value) { gather(shelf.value) }
        .onChange(of: month) { gather(shelf.value) }
    }

    private func gather(_ days: [Day]?) { todos = DayTodo.all(plop.auto.bookings, days ?? [], in: month) }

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

    private var grid: some View {
        VStack(spacing: 2) {
            HStack(spacing: 0) {
                ForEach(MonthGrid.names.indices, id: \.self) { Text(MonthGrid.names[$0]).type(.tag).foregroundStyle(Tone.faint).frame(maxWidth: .infinity) }
            }
            .accessibilityHidden(true)
            ForEach(month.weeks.indices, id: \.self) { week in
                HStack(spacing: 0) { ForEach(month.weeks[week]) { cell($0, todos[$0.id] ?? []) } }
            }
        }
    }

    private func cell(_ spot: MonthGrid.Spot, _ todos: [DayTodo]) -> some View {
        let isPicked = spot.id == picked
        let dots = min(todos.count { !$0.isEveryDay }, 3)
        return Button { picked = spot.id } label: {
            VStack(spacing: 3) {
                Text("\(spot.number)")
                    .type(.sub, spot.isToday || isPicked ? .semibold : .regular)
                    .foregroundStyle(!spot.isInside ? Tone.trace : isPicked ? Tone.inverse : Tone.text)
                    .frame(width: 26, height: 26)
                    .background { if isPicked { Circle().fill(Tone.strong) } else if spot.isToday { Circle().fill(Tone.chosen) } }
                HStack(spacing: 3) { ForEach(0..<dots, id: \.self) { _ in Circle().fill(Tone.muted).frame(width: 4, height: 4) } }.frame(height: 4)
            }
            .frame(maxWidth: .infinity, minHeight: Extent.touch + 8)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("\(spot.said), \(todos.count)개"))
        .accessibilityAddTraits(isPicked ? .isSelected : [])
    }
}

/// 그날 할 것 하나.
struct DayTodo: Identifiable, Equatable {
    let id: String
    let title: String
    let sub: String?
    /// "08:00"
    let time: String?
    let booking: Int?
    let isEveryDay: Bool

    /// 날의 이름표마다 시각 차례로.
    static func all(_ bookings: [Booking], _ days: [Day], in month: MonthGrid) -> [String: [DayTodo]] {
        guard let first = month.weeks.first?.first?.date, let last = month.weeks.last?.last?.date else { return [:] }
        var out: [String: [DayTodo]] = [:]
        for day in days {
            out[day.id] = day.events.map { DayTodo(id: $0.id, title: $0.title, sub: $0.from, time: $0.time, booking: $0.booking, isEveryDay: false) }
        }
        for booking in bookings where booking.event == nil {
            let time = booking.time ?? (booking.rule == .once ? booking.nextAt.map(clock) : nil)
            let todo = DayTodo(
                id: "\(booking.id)", title: booking.title, sub: booking.time == nil && booking.rule != .once ? booking.when : booking.project, time: time,
                booking: booking.id, isEveryDay: booking.isEveryDay)
            for day in booking.days(from: first, through: last) { out[MonthGrid.id(day), default: []].append(todo) }
        }
        return out.mapValues { $0.sorted { ($0.time ?? "") < ($1.time ?? "") } }
    }

    private static func clock(_ date: Date) -> String {
        let d = Calendar.current.dateComponents([.hour, .minute], from: date)
        return String(format: "%02d:%02d", d.hour ?? 0, d.minute ?? 0)
    }
}

/// 고른 날에 할 것.
private struct DayTodos: View {
    let date: Date?
    let todos: [DayTodo]
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            if let date { SectionHead(Moment.day(date)) }
            if todos.isEmpty {
                Hint(say("이날은 할 것이 없어요"))
            } else {
                Rows { ForEach(todos) { row($0) } }
            }
        }
    }

    private func row(_ todo: DayTodo) -> some View {
        Row(todo.title, sub: todo.sub, note: todo.time, action: todo.booking.map { id in { go(.booking(id)) } })
    }
}

/// 한 달을 여섯 줄까지의 칸으로.
struct MonthGrid: Equatable {
    struct Spot: Identifiable, Equatable {
        /// "2026-12-24"
        let id: String
        let date: Date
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
                id: Self.id(day), date: day, number: calendar.component(.day, from: day), isInside: calendar.component(.month, from: day) == month,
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
