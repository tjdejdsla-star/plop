#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 자동화 목록: 예약, 내 기능, 지켜보기를 스위치와 함께 한 줄기로.
struct AutoDesk: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.lands) private var lands

    var body: some View {
        let bookings = plop.auto.bookings.filter { $0.event == nil }
        let addons = plop.auto.addons.value?.filter { !$0.isBuiltIn } ?? []
        let signals = plop.auto.signals.value?.shown ?? []
        VStack(spacing: 0) {
            DeskListHead(say("자동화")) {
                if Novel.dots.isIn {
                    DeskMenu(.dots, say("더 보기")) {
                        [[
                            MenuItem(say("달력으로 보기"), .calendar) { go(.calendar) },
                            MenuItem(say("기능 붙이기"), .plus) { go(.plan(PlanView.new)) },
                        ]]
                    }
                }
                DeskButton(.plus, say("새 자동화"), chosen: here == .booking(nil)) { go(.booking(nil)) }
            }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if !bookings.isEmpty { DeskCap(sayOne("예약")) }
                    ForEach(bookings) { BookingDeskRow(booking: $0) }
                    DeskCap(say("내 기능"))
                    DeskItem(say("나를 기억하기"), chosen: here?.isMemory == true) { go(.memory()) }
                    ForEach(addons) { AddonDeskRow(addon: $0) }
                    if !signals.isEmpty { DeskCap(say("지켜보기")) }
                    ForEach(signals) { SignalDeskRow(signal: $0) }
                    if plop.auto.brains.value?.contains(where: \.isUsed) == true {
                        DeskItem(say("plop 의 AI 를 쓰는 프로그램"), chosen: here == .brains) { go(.brains) }.padding(.top, 14)
                    }
                }
                .padding(.bottom, 24)
            }
        }
        .padding(.leading, 4)
        .task { await plop.auto.addons.watch() }
        .task { await plop.auto.signals.watch() }
        .task { await plop.auto.brains.watch() }
        .picks(among: bookings.map { .booking($0.id) } + [.memory()] + addons.map { .addon($0.id) } + signals.map { .watch($0.id) }, when: plop.isTold)
    }
}

private struct BookingDeskRow: View {
    let booking: Booking
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        DeskItem(booking.title, sub: booking.when, chosen: here == .booking(booking.id), isDim: !booking.isOn) {
            go(.booking(booking.id))
        } tail: {
            Knob(booking.title, Binding { booking.isOn } set: { plop.press(booking: booking.id, $0 ? .resume : .pause) })
        }
        .heldMenu {
            [
                booking.isOn ? [MenuItem(say("지금 하기"), .play) { plop.press(booking: booking.id, .run) }] : [],
                [MenuItem(say("지우기"), .trash, isDanger: true) { plop.press(booking: booking.id, .cancel) }],
            ]
        }
    }
}

private struct AddonDeskRow: View {
    let addon: Addon
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        let isBroken = addon.error != nil
        DeskItem(addon.name, sub: isBroken ? say("멈췄어요") : addon.when, chosen: here == .addon(addon.id), isDim: !addon.isOn && !isBroken) {
            go(.addon(addon.id))
        } tail: {
            if addon.isBusy { PlopDesign.Mark.running }
            // 고장 난 기능은 켜고 끌 수 없다
            if !isBroken { Knob(addon.name, Binding { addon.isOn } set: { plop.set(addon: addon.id, on: $0) }) }
        }
        .heldMenu {
            [
                addon.canRun ? [MenuItem(say("지금 하기"), .play) { plop.press(addon: addon.id, .run) }] : [],
                addon.canRemove ? [MenuItem(say("지우기"), .trash, isDanger: true) { plop.press(addon: addon.id, .delete) }] : [],
            ]
        }
    }
}

private struct SignalDeskRow: View {
    let signal: Signal
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        DeskItem(signal.name, sub: signal.error == nil ? nil : say("연결을 확인해 주세요"), chosen: here == .watch(signal.id), isDim: !signal.isOn) {
            go(.watch(signal.id))
        } tail: {
            Knob(signal.name, Binding { signal.isOn } set: { plop.set(signal: signal.id, on: $0) })
        }
    }
}

private extension Place {
    var isMemory: Bool { if case .memory = self { true } else { false } }
}

private extension SignalPage {
    /// 지켜볼 서버가 하나도 없고 지켜볼 만한 것도 없으면 그 줄은 숨긴다.
    var shown: [Signal] { sources.filter { !$0.isEmpty || $0.id == "server" && !found.isEmpty } }
}

// MARK: 한 장에 함께 쓰는 것

/// "하는 일". 고칠 수 있으면 누른 자리에서 바로 고친다.
struct DeskDuty: View {
    private let text: String
    private let save: ((String) async -> Bool)?
    @State private var draft: String?
    @State private var isSaving = false
    @FocusState private var isTyping: Bool
    @Environment(Plop.self) private var plop

    /// `save` 가 nil 이면 읽기만 한다.
    init(_ text: String, save: ((String) async -> Bool)? = nil) {
        self.text = text
        self.save = save
    }

    var body: some View {
        DeskRows(say("하는 일")) {
            if let draft {
                field(draft)
            } else if save != nil {
                DeskGo(.rename) { draft = text } label: {
                    Text(text).lineSpacing(5).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                }
                .help(say("하는 일 고치기"))
            } else {
                DeskTell(text)
            }
        }
    }

    private func field(_ now: String) -> some View {
        VStack(alignment: .trailing, spacing: 10) {
            TextField(say("하는 일"), text: Binding { now } set: { draft = $0 }, axis: .vertical)
                .textFieldStyle(.plain).lineSpacing(5).lineLimit(2...12).focused($isTyping)
            HStack(spacing: 6) {
                DeskPill(say("취소")) { draft = nil }.keyboardShortcut(.cancelAction)
                DeskPill(say("저장"), isMain: true) { keep(now) }.disabled(isSaving).keyboardShortcut(.return, modifiers: .command)
            }
        }
        .padding(EdgeInsets(top: 13, leading: 16, bottom: 10, trailing: 16))
        .onAppear { isTyping = true }
    }

    private func keep(_ now: String) {
        let said = now.trimmingCharacters(in: .whitespacesAndNewlines)
        guard said.count > 1 else { return plop.remark(say("하는 일을 적어 주세요")) }
        guard let save, said != text else { return draft = nil }
        isSaving = true
        Task {
            if await save(said) { draft = nil }
            isSaving = false
        }
    }
}

/// 지난 기록 한 줄: 때와, 무엇을 했는지.
struct DeskPast: View {
    let at: Date?
    let text: String
    var thread: Int?
    @Environment(\.go) private var go

    var body: some View {
        if let thread {
            DeskGo { go(.thread(thread)) } label: { line }
        } else {
            line.frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 16).frame(minHeight: 46)
        }
    }

    private var line: some View {
        HStack(spacing: 0) {
            Text(at.map { Moment.whole($0) } ?? "").type(13).foregroundStyle(Tone.faint).lineLimit(1).frame(width: 146, alignment: .leading)
            Text(text).lineLimit(1)
        }
    }
}

/// "지금 하기". 하는 동안에는 눌리지 않는다.
struct DeskRun: View {
    let isBusy: Bool
    let run: () -> Void

    var body: some View { DeskPill(isBusy ? say("하는 중") : say("지금 하기"), action: run).disabled(isBusy) }
}

extension Moment {
    /// 날과 시각을 말로: "오늘 오전 8시", "12월 20일(일) 오후 6시 30분".
    static func whole(_ date: Date) -> String {
        let d = Calendar.current.dateComponents([.hour, .minute], from: date)
        let hour = d.hour ?? 0, minute = d.minute ?? 0
        let half = hour < 12 ? say("오전") : say("오후"), twelve = hour % 12 == 0 ? 12 : hour % 12
        return Moment.date(date) + " " + (minute == 0 ? say("\(half) \(twelve)시") : say("\(half) \(twelve)시 \(minute)분"))
    }
}

/// 예약을 달력에서.
struct DaysDesk: View {
    var body: some View { DeskDoc(say("달력")) { BookingDays().padding(.top, 16) } }
}

/// plop 의 AI 를 빌려 쓰는 다른 프로그램들.
struct BrainsDesk: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        DeskDoc(say("plop 의 AI 를 쓰는 프로그램")) {
            DeskRows {
                ForEach(plop.auto.brains.value ?? []) { one in
                    DeskFact(one.name.isEmpty ? say("이름 없는 프로그램") : one.name, note: note(one)) { if let ai = one.ai { DeskAgent(ai: ai) } }
                }
            }
        }
        .task { await plop.auto.brains.watch() }
    }

    private func note(_ one: Brain) -> String {
        [say("오늘 \(one.calls)번"), one.fails > 0 ? say("실패 \(one.fails)번") : nil].compactMap(\.self).joined(separator: " · ")
    }
}
#endif
