#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 왼쪽 목록 칸에 놓이는 기록: 날마다 묶은 모든 스레드, 맨 아래에 plop 과 나눈 대화.
public struct RecordDesk: View {
    private let openTalk: () -> Void
    @State private var days: [Day] = []
    @State private var hand = Hand()
    @Environment(Plop.self) private var plop
    @Environment(\.here) private var here

    private struct Day: Identifiable, Equatable {
        let id: String
        let isToday: Bool
        var rows: [Bench]
    }

    public init(openTalk: @escaping () -> Void) { self.openTalk = openTalk }

    public var body: some View {
        VStack(spacing: 0) {
            DeskListHead(say("기록"))
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(days) { day in
                        DeskCap(day.id)
                        ForEach(day.rows) { RecordRow(row: $0, isToday: day.isToday, hand: hand) }
                    }
                    talk
                }
                .padding(.bottom, 20)
            }
            .scrollIndicators(.never)
        }
        .padding(.leading, 4)
        .task { await plop.threads.bench.watch() }
        .onChange(of: plop.threads.bench.value, initial: true) { days = Self.all(plop.threads.bench.value ?? []) }
    }

    private var talk: some View {
        Button(action: openTalk) {
            HStack(spacing: 10) {
                Glyph(.talk, 13).frame(width: 18)
                Text(say("plop 과 나눈 대화")).type(13, .medium)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10)
            .frame(height: 36)
        }
        .buttonStyle(DeskStyle(chosen: here == .record, radius: 10))
        .padding(.top, 14)
    }

    private static func all(_ rows: [Bench]) -> [Day] {
        var line = DayLine(), days: [Day] = []
        for row in rows.sorted(by: { ($0.updated ?? .distantPast) > ($1.updated ?? .distantPast) }) {
            guard let at = row.updated else { continue }
            if line.turn(to: at) != nil { days.append(Day(id: name(at), isToday: Calendar.current.isDateInToday(at), rows: [])) }
            days[days.count - 1].rows.append(row)
        }
        return days
    }

    private static func name(_ date: Date) -> String {
        if Calendar.current.isDateInToday(date) { return say("오늘") }
        if Calendar.current.isDateInYesterday(date) { return say("어제") }
        return date.formatted(.dateTime.month(.wide).day())
    }
}

private struct RecordRow: View {
    let row: Bench
    let isToday: Bool
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.apart) private var apart

    var body: some View {
        if hand.deed(on: row.id) == .rename {
            RenameField(row.title, done: hand.drop) { plop.rename(thread: row.id, $0) }
        } else {
            DeskThreadRow(
                title: row.title, sub: row.project ?? row.line, ai: row.worker?.ai,
                time: row.updated.map { isToday ? Moment.brief($0) : Moment.clock24($0) }, mark: row.phase.treeMark, chosen: here?.thread == row.id
            ) { go(.thread(row.id)) }
            .heldMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart, picks: false).groups }
            .popup(hand.isOpen(on: row.id)) { ThreadPanel(row: row, deed: hand.deed(on: row.id)) }
        }
    }
}
#endif
