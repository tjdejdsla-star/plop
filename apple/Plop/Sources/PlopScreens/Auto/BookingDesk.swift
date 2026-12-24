#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 예약 하나: 언제, 하는 일, 지난 기록, 말로 고치기.
struct BookingDesk: View {
    private let id: Int
    @Environment(Plop.self) private var plop

    init(_ id: Int) { self.id = id }

    var body: some View {
        Group {
            if let booking = plop.auto.bookings.first(where: { $0.id == id }) {
                BookingDeskPage(booking: booking)
            } else {
                DeskBlank(plop.reach == .joining ? say("불러오는 중이에요") : say("지운 자동화예요"))
            }
        }
        .task { await plop.projects.cards.watch() }
    }
}

private struct BookingDeskPage: View {
    let booking: Booking
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var why: String?

    var body: some View {
        DeskDoc(booking.title) {
            if booking.isOn { DeskRun(isBusy: booking.health == .running) { plop.press(booking: booking.id, .run) } }
            DeskMore {
                [
                    booking.thread.map { id in [MenuItem(say("스레드 보기"), .talk) { go(.thread(id)) }] } ?? [],
                    [MenuItem(say("지우기"), .trash, isDanger: true) { plop.press(booking: booking.id, .cancel) }],
                ]
            }
        } main: {
            facts
            DeskDuty(saved) { await change(say("저장했어요")) { [new = $0] in $0.text = new } }
            if Novel.desk.isIn {
                DeskFold(say("더 정하기")) { BookingDeskMore(booking: booking) { edit in Task { await change(nil, edit) } } }
            }
            DeskRows(say("지난 기록")) {
                ForEach(plop.auto.runs(booking.id).value?.prefix(8) ?? []) { run in
                    DeskPast(at: run.at, text: words(run), thread: run.health == .skipped ? nil : run.thread)
                }
            }
        } dock: {
            DeskAsk(say("7시 반으로 바꿔 줘"), send: hear)
        }
        .task(id: booking.id) { await plop.auto.runs(booking.id).watch() }
        .task(id: booking.health) { why = booking.isOn && booking.health != .failed ? nil : await plop.auto.why(booking.id) }
    }

    /// 알림의 말에는 본체가 때를 덧붙여 둔다. 고칠 것은 이름뿐이다.
    private var saved: String { booking.isReminder ? booking.title : booking.asked ?? booking.title }

    private var facts: some View {
        DeskRows {
            WhenRow(words: booking.when, now: WhenDraft(booking)) { new in await change(say("바꿨어요")) { $0.when = new.words } }
            DeskFact(say("다음"), booking.isOn ? booking.nextAt.map { Moment.whole($0) } ?? booking.next ?? "" : say("꺼 둠"))
            if let watching { DeskFact(say("보고 있다가"), watching) }
            if let project = booking.project, !project.isEmpty { DeskFact(sayOne("프로젝트"), project) }
            if let worker = booking.worker { DeskFact(say("맡는 AI")) { DeskAgent(ai: worker) } }
            if booking.health == .failed, let why { DeskTell(say("문제"), why) }
        }
    }

    private var watching: String? {
        guard let watch = booking.watch else { return nil }
        if watch.isMail { return say("새 메일이 왔을 때만") }
        return watch.web ?? watch.file.map { ($0 as NSString).lastPathComponent }
    }

    private func words(_ run: Booking.Run) -> String {
        switch run.health {
        case .skipped: say("건너뛰었어요")
        case .failed: say("끝내지 못했어요")
        case .running: say("하는 중")
        case .ok: run.note ?? run.title ?? say("했어요")
        }
    }

    // MARK: 고치기

    /// `done` 은 되었을 때의 한마디. 안 됐을 때의 말은 가게가 알린다.
    @discardableResult private func change(_ done: String?, _ edit: (inout API.BookingForm) -> Void) async -> Bool {
        var form = API.BookingForm(saved)
        edit(&form)
        guard await plop.edit(booking: booking.id, form) != nil else { return false }
        if let done { plop.remark(done) }
        return true
    }

    /// 때만 말했으면 그대로 바꾸고, 아니면 plop 이 읽고 고친다.
    private func hear(_ text: String) async -> Bool {
        if let when = WhenDraft(booking).heard(text) { return await change(say("바꿨어요")) { $0.when = when } }
        plop.send(Line("\(booking.id)번 예약 \(text)"))
        plop.remark(say("말씀대로 고칠게요"))
        return true
    }
}

/// 드물게 바꾸는 것들. 고르면 바로 바뀐다.
private struct BookingDeskMore: View {
    let booking: Booking
    let change: (@escaping (inout API.BookingForm) -> Void) -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        DeskChoice(sayOne("프로젝트"), bind(\.project, booking.project ?? ""), projects)
        DeskSwitch(say("조용히 하기"), bind(\.isQuiet, booking.isQuiet), note: say("알릴 것이 없으면 알림을 보내지 않아요"))
        DeskChoice(say("몇 번 더"), bind(\.most, booking.left.map { $0 + booking.runs } ?? 0), counts)
        if let until = booking.until {
            DeskFact(say("끝나는 날"), note: until) { DeskPill(say("빼기")) { change { $0.until = "" } } }
        }
        DeskTell(missed).foregroundStyle(Tone.muted)
    }

    private func bind<Value>(_ path: WritableKeyPath<API.BookingForm, Value?> & Sendable, _ now: Value) -> Binding<Value> {
        Binding { now } set: { new in change { $0[keyPath: path] = new } }
    }

    private var projects: [Choice<String>] {
        [Choice("", say("없음"))] + (plop.projects.cards.value ?? []).map { Choice($0.name, $0.name) }
    }

    /// 본체는 처음부터 센 수를 받는다. 고르는 말은 앞으로 몇 번인지로 적는다.
    private var counts: [Choice<Int>] {
        let left = Set([1, 3, 5, 10, 30] + [booking.left].compactMap(\.self)).sorted()
        return [Choice(0, say("계속"))] + left.map { Choice($0 + booking.runs, say("\($0)번")) }
    }

    /// 컴퓨터가 꺼져 있어 때를 놓치면 어떻게 되는지.
    private var missed: String {
        if booking.isReminder { return say("컴퓨터가 꺼져 때를 놓치면 켜졌을 때 바로 알려 줘요") }
        return booking.rule == .once ? say("컴퓨터가 꺼져 때를 놓치면 켜졌을 때 지금 할지 물어봐요") : say("컴퓨터가 꺼져 때를 놓치면 다음 차례에 해요")
    }
}
#endif
