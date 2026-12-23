import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 있는 예약 하나: 켜고 끄기, 지금 하기, 할 일과 때를 고치기, 지난 기록.
struct BookingPage: View {
    let booking: Booking
    @Environment(Plop.self) private var plop
    @State private var text = ""
    @State private var isTyping = false
    @State private var byHand = false
    @State private var rhythm = Rhythm.first
    @State private var why: String?
    @State private var isSaving = false

    var body: some View {
        Column(width: Extent.reading, gap: Space.group) {
            BookingTop(booking: booking, why: why)
            edit
            options
            BookingRuns(booking: booking)
        }
        .onAppear {
            text = saved
            rhythm = Rhythm(booking) ?? .first
        }
        .onChange(of: saved) { old, new in if text == old { text = new } }
        .task(id: booking.health) { why = booking.isOn && booking.health != .failed ? nil : await plop.auto.why(booking.id) }
    }

    /// 알림의 말에는 본체가 때를 덧붙여 둔다. 고칠 것은 이름뿐이다.
    private var saved: String { booking.isReminder ? booking.title : booking.asked ?? booking.title }

    // MARK: 고치기

    private var edit: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(booking.isReminder ? say("알려 줄 것") : say("할 일")).padding(.horizontal, Space.card)
            BookingWords(text: $text, isTyping: $isTyping, hint: say("무엇을 할까요"))
            Rows {
                SwitchRow(say("때 바꾸기"), $byHand, sub: booking.when)
                if byHand { RhythmPick(rhythm: $rhythm) }
            }
            if isChanged {
                HStack(spacing: Space.small) {
                    Spacer(minLength: 0)
                    GlassButton(say("그대로 두기"), size: .small, action: reset)
                    GlassButton(isSaving ? say("저장하는 중") : say("저장"), nil, .main, size: .small, action: save).disabled(isSaving || said.isEmpty)
                }
                .transition(.opacity)
            }
        }
        .animation(Move.small, value: isChanged)
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isChanged: Bool { said != saved || byHand && rhythm.words != Rhythm(booking)?.words }

    private func reset() { (text, byHand, rhythm) = (saved, false, Rhythm(booking) ?? .first) }

    private func save() {
        isSaving = true
        Task {
            if await plop.edit(booking: booking.id, API.BookingForm(said, when: byHand ? rhythm.words : nil)) != nil { byHand = false }
            isSaving = false
        }
    }

    // MARK: 바로 바뀌는 것

    private var options: some View {
        SettingGroup(say("더 정하기"), hint: missed) {
            ValueRow(sayOne("프로젝트"), change(\.project, booking.project ?? ""), projects)
            SwitchRow(say("조용히 하기"), change(\.isQuiet, booking.isQuiet), sub: say("알릴 것이 없으면 알림을 보내지 않아요"))
            ValueRow(say("몇 번 더"), change(\.most, booking.left.map { $0 + booking.runs } ?? 0), counts)
            if let until = booking.until {
                Row(say("끝나는 날"), note: until, action: nil) { EmptyView() } tail: {
                    GlassButton(.close, say("끝나는 날 없애기"), size: .small) { send { $0.until = "" } }
                }
            }
            if let worker = booking.worker { Row(say("맡은 AI"), note: worker.name, action: nil) { EmptyView() } tail: { EmptyView() } }
        }
    }

    /// 컴퓨터가 꺼져 있어 때를 놓치면 어떻게 되는지.
    private var missed: String {
        if booking.isReminder { return say("컴퓨터가 꺼져 때를 놓치면 켜졌을 때 바로 알려 줘요") }
        return booking.rule == .once ? say("컴퓨터가 꺼져 때를 놓치면 켜졌을 때 지금 할지 물어봐요") : say("컴퓨터가 꺼져 때를 놓치면 다음 차례에 해요")
    }

    private var projects: [Choice<String>] {
        [Choice("", say("없음"))] + (plop.projects.cards.value ?? []).map { Choice($0.name, $0.name) }
    }

    /// 본체는 처음부터 센 수를 받는다. 고르는 말은 앞으로 몇 번인지로 적는다.
    private var counts: [Choice<Int>] {
        let left = Set([1, 3, 5, 10, 30] + [booking.left].compactMap(\.self)).sorted()
        return [Choice(0, say("계속"))] + left.map { Choice($0 + booking.runs, say("\($0)번")) }
    }

    private func change<Value>(_ path: WritableKeyPath<API.BookingForm, Value?>, _ now: Value) -> Binding<Value> {
        Binding { now } set: { new in send { $0[keyPath: path] = new } }
    }

    private func send(_ edit: (inout API.BookingForm) -> Void) {
        var form = API.BookingForm(saved)
        edit(&form)
        Task { _ = await plop.edit(booking: booking.id, form) }
    }
}

/// 이름, 언제, 다음은 언제, 켜고 끄기, 지금 하기.
private struct BookingTop: View {
    let booking: Booking
    let why: String?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            VStack(alignment: .leading, spacing: 6) {
                Text(booking.title).type(.title).foregroundStyle(Tone.strong).textSelection(.enabled).accessibilityAddTraits(.isHeader)
                Text(booking.when).type(.row).foregroundStyle(Tone.muted)
            }
            .padding(.top, Space.small)
            Rows {
                SwitchRow(say("켜 두기"), Binding { booking.isOn } set: { plop.press(booking: booking.id, $0 ? .resume : .pause) }, sub: next)
                Row(say("지금 한 번 하기"), action: { plop.press(booking: booking.id, .run) }) { EmptyView() } tail: {
                    if booking.health == .running { PlopDesign.Mark.running }
                }
                if let thread = booking.thread { Row(say("스레드 보기"), opens: true, action: { go(.thread(thread)) }) { EmptyView() } tail: { EmptyView() } }
            }
            if let watching { Hint(watching, .file) }
            if let why { Hint(why, .info) }
        }
    }

    private var next: String? { booking.isOn ? booking.next.map { say("다음은 \($0)") } : say("꺼 두면 그때가 되어도 하지 않아요") }

    private var watching: String? {
        guard let watch = booking.watch else { return nil }
        if watch.isMail { return say("새 메일이 왔을 때만 해요") }
        if let web = watch.web { return say("\(web) 이 바뀌었을 때만 해요") }
        return watch.file.map { say("\(($0 as NSString).lastPathComponent) 파일이 바뀌었을 때만 해요") }
    }
}

/// 지난 차례들.
private struct BookingRuns: View {
    let booking: Booking
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(say("지난 기록")).padding(.horizontal, Space.card)
            Loaded(plop.auto.runs(booking.id)) { runs in
                if runs.isEmpty {
                    Hint(say("아직 한 적이 없어요")).padding(.horizontal, Space.card)
                } else {
                    Rows(icons: true) { ForEach(runs) { row($0) } }
                }
            } wait: {
                Rows { SkeletonRows(3) }
            }
        }
    }

    private func row(_ run: Booking.Run) -> some View {
        Row(run.title ?? run.note ?? run.health.name, sub: run.title == nil ? nil : run.note, note: run.at.map { Moment.ago($0) }, opens: run.thread != nil, action: run.thread.map { id in { go(.thread(id)) } }) {
            sign(run.health)
        } tail: {
            EmptyView()
        }
    }

    @ViewBuilder private func sign(_ health: Booking.Health) -> some View {
        switch health {
        case .running: PlopDesign.Mark.running
        case .ok: RowIcon(.check).accessibilityLabel(health.name)
        case .failed: RowIcon(.report).accessibilityLabel(health.name)
        case .skipped: RowIcon(.next).accessibilityLabel(health.name)
        }
    }
}

extension Booking.Health {
    var name: String {
        switch self {
        case .ok: say("했어요")
        case .failed: say("안 됐어요")
        case .running: say("하는 중")
        case .skipped: say("건너뛰었어요")
        }
    }
}
