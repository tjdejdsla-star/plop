import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 예약들. 켜 둔 것을 다음에 할 차례대로, 꺼 둔 것은 아래에.
struct BookingList: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var isCalendar = false
    @State private var on: [Booking] = []
    @State private var off: [Booking] = []

    var body: some View {
        Group {
            if plop.auto.bookings.isEmpty {
                if plop.reach == .joining { LinesWait() } else { none }
            } else if isCalendar {
                Column(gap: Space.large) {
                    turner
                    BookingDays()
                }
            } else {
                list
            }
        }
        .onChange(of: plop.auto.bookings, initial: true) { _, all in sort(all) }
    }

    private var turner: some View {
        GlassButton(isCalendar ? say("목록으로 보기") : say("달력으로 보기"), size: .small) { isCalendar.toggle() }
    }

    private var list: some View {
        Lines {
            turner.padding(.horizontal, Space.tight).padding(.bottom, Space.small)
            ForEach(on) { BookingRow(booking: $0) }
            if !off.isEmpty {
                SectionHead(say("꺼 둔 것")).padding(.horizontal, Space.medium).padding(.top, Space.large)
                ForEach(off) { BookingRow(booking: $0) }
            }
        }
    }

    /// 몸으로 가는 약속은 달력에만 보인다. plop 이 하는 일이 아니다.
    private func sort(_ all: [Booking]) {
        let mine = all.filter { $0.event == nil }
        on = mine.filter(\.isOn).sorted { ($0.nextAt ?? .distantFuture) < ($1.nextAt ?? .distantFuture) }
        off = mine.filter { !$0.isOn }
    }

    private var none: some View {
        Blank(say("아직 예약이 없어요"), .auto, sub: say("“매일 아침 7시에 날씨 알려 줘”처럼 적으면 그때마다 해 둬요")) {
            GlassButton(say("새 예약"), .plus, .main) { go(.booking(nil)) }
        }
        .frame(maxHeight: .infinity, alignment: .top)
    }
}

private struct BookingRow: View {
    let booking: Booking
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        KnobRow(booking.title, sub: sub, note: note, Binding { booking.isOn } set: { plop.press(booking: booking.id, $0 ? .resume : .pause) }) {
            go(.booking(booking.id))
        } lead: {
            if booking.health == .running { PlopDesign.Mark.running } else { RowIcon(booking.isReminder ? .bell : booking.watch != nil ? .file : .auto) }
        }
        .heldMenu {
            [[
                MenuItem(say("지금 한 번 하기"), .retry) { plop.press(booking: booking.id, .run) },
                MenuItem(say("고치기"), .rename) { go(.booking(booking.id)) },
                MenuItem(say("지우기"), .trash) { plop.press(booking: booking.id, .cancel) },
            ]]
        }
        .slides(.trailing) {
            Button { plop.press(booking: booking.id, .cancel) } label: { Label(say("지우기"), systemImage: "trash") }.tint(Color(white: 0.24))
        }
    }

    private var sub: String {
        [booking.when, booking.health == .failed ? say("지난번에는 안 됐어요") : nil, booking.project].compactMap(\.self).joined(separator: " · ")
    }

    /// 한 번 하는 것은 때가 이미 둘째 줄에 있다.
    private var note: String? { booking.isOn && booking.rule != .once ? booking.nextAt.map(BookingDays.near) : nil }
}
