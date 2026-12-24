import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 예약들을 두 줄의 카드로. 켜 둔 것을 다음에 할 차례대로, 꺼 둔 것은 뒤에 흐리게.
struct BookingList: View {
    let isCalendar: Bool
    @Environment(Plop.self) private var plop
    @State private var shown: [Booking] = []
    @State private var going: Booking?
    @State private var isAsking = false

    var body: some View {
        Group {
            if isCalendar, !shown.isEmpty {
                BookingDays().padding(.top, Space.large)
            } else if Taste.isMac {
                Rows { ForEach(shown) { BookingRow(booking: $0) } }.padding(.top, Space.large)
                if shown.isEmpty { Hint(say("plop 에게 “매일 7시에 날씨 알려 줘”처럼 말하면 생겨요")).padding(Space.card) }
            } else if plop.auto.bookings.isEmpty, plop.reach == .joining {
                LazyVGrid(columns: Self.columns, spacing: 10) {
                    ForEach(0..<4, id: \.self) { _ in Skeleton(height: BookingTile.height, radius: 24) }
                }
                .padding(.top, 22)
            } else {
                LazyVGrid(columns: Self.columns, spacing: 10) {
                    ForEach(shown) { BookingTile(booking: $0) }
                    AddTile(isFirst: shown.isEmpty)
                }
                .padding(.top, 22)
            }
        }
        .onChange(of: plop.auto.bookings, initial: true) { _, all in sort(all) }
        .environment(\.dropBooking, DropBooking { (going, isAsking) = ($0, true) })
        .alert(say("예약을 삭제할까요?"), isPresented: $isAsking) {
            Button(say("취소"), role: .cancel) {}
            Button(say("삭제"), role: .destructive) { if let going { plop.press(booking: going.id, .cancel) } }
        } message: { Text(going?.title ?? "") }
    }

    private static let columns = Array(repeating: GridItem(.flexible(), spacing: 10), count: 2)

    /// 몸으로 가는 약속은 달력에만 보인다. plop 이 하는 일이 아니다.
    private func sort(_ all: [Booking]) {
        shown = all.filter { $0.event == nil }.sorted { one, other in
            if one.isOn != other.isOn { return one.isOn }
            return (one.nextAt ?? .distantFuture) < (other.nextAt ?? .distantFuture)
        }
    }
}

/// Mac 의 줄: 이름과 때, 스위치.
private struct BookingRow: View {
    let booking: Booking
    @Environment(Plop.self) private var plop
    @Environment(\.dropBooking) private var drop
    @Environment(\.here) private var here
    @Environment(\.go) private var go

    var body: some View {
        KnobRow(
            booking.title, sub: booking.when, chosen: here == .booking(booking.id),
            Binding { booking.isOn } set: { plop.press(booking: booking.id, $0 ? .resume : .pause) }, isBusy: booking.health == .running, opens: false
        ) { go(.booking(booking.id)) }
        .opacity(booking.isOn ? 1 : 0.5)
        .modifier(BookingMenu(booking: booking))
        .slides(booking.title) { [SlideAct(say("삭제"), .trash, isDanger: true) { drop(booking) }] }
    }
}

private nonisolated struct DropBooking: Sendable {
    let run: @MainActor (Booking) -> Void

    init(_ run: @escaping @MainActor (Booking) -> Void) { self.run = run }

    @MainActor func callAsFunction(_ booking: Booking) { run(booking) }
}

private extension EnvironmentValues {
    /// 줄을 밀어 지우려 할 때. 잘못 밀 수 있어 한 번 묻는다.
    @Entry var dropBooking = DropBooking { _ in }
}

private struct BookingMenu: ViewModifier {
    let booking: Booking
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    func body(content: Content) -> some View {
        content.heldMenu {
            [[
                MenuItem(say("지금 하기"), .play) { plop.press(booking: booking.id, .run) },
                MenuItem(say("고치기"), .rename) { go(.booking(booking.id)) },
                MenuItem(say("예약 지우기"), .trash, isDanger: true) { plop.press(booking: booking.id, .cancel) },
            ]]
        }
    }
}

/// 예약 하나: 큰 시각과 스위치, 얼마나 자주, 이름, 다음 때.
private struct BookingTile: View {
    static let height: CGFloat = 168

    let booking: Booking
    @Environment(Plop.self) private var plop
    @Environment(\.dropBooking) private var drop
    @Environment(\.go) private var go

    var body: some View {
        card
            .accessibilityHint(say("길게 누르면 지금 하기, 예약 지우기"))
            .overlay(alignment: .topTrailing) {
                Knob(booking.title, Binding { booking.isOn } set: { plop.press(booking: booking.id, $0 ? .resume : .pause) })
                    .padding(.top, 16).padding(.trailing, 12)
            }
            .opacity(booking.isOn ? 1 : 0.5)
            .animation(.easeOut(duration: 0.3), value: booking.isOn)
            .modifier(BookingMenu(booking: booking))
            .tileSlides {
                [
                    SlideAct(say("지금 실행"), .play) { plop.press(booking: booking.id, .run) },
                    SlideAct(say("삭제"), .trash, isDanger: true) { drop(booking) },
                ]
            }
    }

    @ViewBuilder private var card: some View {
        if Novel.tile.isIn {
            Button { go(.booking(booking.id)) } label: { face }.buttonStyle(DimStyle())
        } else {
            face.accessibilityElement(children: .combine)
        }
    }

    private var face: some View {
        VStack(alignment: .leading, spacing: 0) {
            // 켜고 끄기의 자리를 비운다. 좁은 화면에서는 시각이 그만큼 작아진다
            clock.frame(height: 41).padding(.trailing, 62)
            Text(often).type(.sub).foregroundStyle(Tone.faint).lineLimit(1).padding(.top, 4)
            Spacer(minLength: 18)
            Text(booking.title).tracking(-0.3).type(.value, .semibold, tight: true).foregroundStyle(Tone.strong).lineLimit(2)
            HStack(spacing: Space.tight) {
                if booking.health == .running, Novel.health.isIn { PlopDesign.Mark.running.frame(width: 14, height: 14) }
                Text(next).type(.sub).foregroundStyle(Tone.faint).lineLimit(1)
            }
            .padding(.top, 3)
        }
        .multilineTextAlignment(.leading)
        .padding(16)
        .frame(maxWidth: .infinity, minHeight: Self.height, alignment: .topLeading)
        .background(Tone.card, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
        .contentShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
    }

    /// 때가 없는 것(파일이나 메일을 지켜보는 것)은 그림으로.
    @ViewBuilder private var clock: some View {
        if let time {
            Text(time).type(.number, .light).foregroundStyle(Tone.strong).lineLimit(1).minimumScaleFactor(0.7)
        } else {
            Glyph(booking.isReminder ? .bell : booking.watch != nil ? .file : .auto, 26, .light).foregroundStyle(Tone.strong)
        }
    }

    /// 본체가 준 시각이 먼저다. 한 번만 하는 것은 그날의 시각.
    private var time: String? {
        if let time = booking.time { return time }
        return booking.watch == nil ? booking.nextAt.map(Moment.clock) : nil
    }

    /// 시각은 위의 큰 숫자가 말하니 뺀다.
    private var often: String { booking.time == nil && booking.nextAt == nil ? booking.when : booking.often }

    private var next: String {
        if !booking.isOn { return say("꺼 둠") }
        if booking.health == .failed, Novel.health.isIn { return say("지난번에는 안 됐어요") }
        return booking.nextAt.map { Moment.soon($0) } ?? say("다음 차례를 기다려요")
    }
}

/// 마지막 칸. 누르면 아래 쓰는 칸에 보기를 채워 둔다.
private struct AddTile: View {
    let isFirst: Bool
    @Environment(Plop.self) private var plop
    @State private var taps = 0

    var body: some View {
        Button {
            taps += 1
            let pen = plop.pens[.new(project: nil)]
            if pen.isEmpty { pen.put(say("매일 아침 7시에 날씨 알려 줘")) } else { pen.isTyping = true }
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                Glyph(.plus, 22, .light).foregroundStyle(Tone.faint)
                Spacer(minLength: 18)
                if isFirst { Text(say("plop 에게 “매일 7시에 날씨 알려 줘”처럼 말하면 생겨요")).type(.sub).foregroundStyle(Tone.muted) }
            }
            .multilineTextAlignment(.leading)
            .padding(16)
            .frame(maxWidth: .infinity, minHeight: BookingTile.height, alignment: .topLeading)
            .overlay { RoundedRectangle(cornerRadius: 24, style: .continuous).strokeBorder(Tone.deep, lineWidth: 1.5) }
            .contentShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
        }
        .buttonStyle(PressStyle())
        .feel(taps)
        .accessibilityLabel(say("새 예약 만들기. plop 에게 말로 맡기기"))
    }
}
