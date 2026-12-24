#if os(macOS)
import PlopData
import PlopDesign
import SwiftUI

/// 때를 고르는 창에서 고르고 있는 것.
nonisolated struct WhenDraft: Equatable {
    enum Kind: CaseIterable, Sendable {
        case day, week, days, month, every, once

        var name: String {
            switch self {
            case .day: say("매일")
            case .week: say("평일")
            case .days: say("요일")
            case .month: say("매달")
            case .every: say("간격")
            case .once: say("한 번")
            }
        }

        fileprivate var plain: Rhythm.Kind {
            switch self {
            case .day: .daily
            case .week, .days: .weekly
            case .month: .monthly
            case .every: .every
            case .once: .once
            }
        }
    }

    private static let workdays: Set<Int> = [0, 1, 2, 3, 4]

    /// 격주처럼 이 창으로 나타낼 수 없는 때면 nil. 짐작해서 채우면 저장할 때 그 되풀이를 잃는다.
    var kind: Kind?
    var rhythm: Rhythm

    init() { (kind, rhythm) = (.day, .first) }

    init(_ booking: Booking) {
        guard booking.weeks == 1, let now = Rhythm(booking) else {
            (kind, rhythm) = (nil, .first)
            return
        }
        rhythm = now
        kind = switch now.kind {
        case .daily: .day
        case .weekly: now.weekdays == Self.workdays ? .week : .days
        case .monthly: .month
        case .every: .every
        case .once: .once
        }
    }

    /// 본체가 읽는 말. 고를 것이 비었으면 nil.
    var words: String? {
        guard let kind else { return nil }
        var now = rhythm
        now.kind = kind.plain
        if kind == .week { now.weekdays = Self.workdays }
        return now.words
    }

    /// 말이 때뿐이면 본체에 보낼 때의 말. "7시 반으로 바꿔 줘"처럼 시각만 말했으면 되풀이는 그대로 둔다. 때가 아니면 nil.
    func heard(_ text: String) -> String? {
        let said = text.replacing(/\s*(으로|로)?\s*(바꿔|고쳐|옮겨|해)?\s*(줘|주세요)?[.!]?$/, with: "").trimmingCharacters(in: .whitespaces)
        if said.firstMatch(of: /^(매일|평일|주말|매주|매달|매월|\d+\s*시간마다)/) != nil {
            if said.firstMatch(of: /\d\s*시/) != nil { return said }
            guard kind != .every, let clock = Rhythm(.daily, at: rhythm.at).words?.dropFirst("매일".count) else { return nil }
            return said + clock
        }
        guard let kind, kind != .every, let match = said.wholeMatch(of: /(오전|오후|아침|저녁|밤|낮|새벽)?\s*(\d{1,2})시\s*(반|(\d{1,2})분)?/) else { return nil }
        let calendar = Calendar.current, part = match.1.map(String.init) ?? ""
        let minute = match.3 == "반" ? 30 : match.4.map { Int($0) ?? 60 } ?? 0
        guard var hour = Int(match.2), hour <= 24, minute < 60 else { return nil }
        hour %= 24
        // 오전인지 오후인지 말하지 않았으면 지금 때를 따른다
        let isLate = part.isEmpty ? calendar.component(.hour, from: rhythm.at) >= 12 : ["오후", "저녁", "밤", "낮"].contains(part)
        if hour < 12, isLate { hour += 12 } else if hour == 12, ["오전", "새벽", "밤"].contains(part) { hour = 0 }
        guard let at = calendar.date(bySettingHour: hour, minute: minute, second: 0, of: rhythm.at) else { return nil }
        var next = self
        next.rhythm.at = at
        return next.words
    }
}

/// "언제" 줄. 누르면 때를 고르는 창이 뜬다.
struct WhenRow: View {
    let words: String
    let now: WhenDraft
    /// 고른 때를 받는다. 됐으면 참을 돌려주어 창을 닫는다.
    let save: (WhenDraft) async -> Bool
    @State private var isOpen = false

    var body: some View {
        Button { isOpen = true } label: {
            DeskFact(say("언제")) {
                HStack(spacing: 8) {
                    Text(words).lineLimit(1)
                    Glyph(.down, 10, .medium)
                }
            }
        }
        .buttonStyle(DeskStyle(radius: 0, ink: Tone.text))
        .popover(isPresented: $isOpen, arrowEdge: .bottom) { WhenPanel(draft: now, save: save) { isOpen = false } }
    }
}

private struct WhenPanel: View {
    @State var draft: WhenDraft
    let save: (WhenDraft) async -> Bool
    let close: () -> Void
    @State private var isSaving = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(say("언제")).type(12, .medium).foregroundStyle(Tone.faint).padding(.bottom, 10)
            DeskPicks($draft.kind, WhenDraft.Kind.allCases.map { Choice($0, $0.name) }, isWide: true)
            detail
            if let kind = draft.kind, kind != .every { clock }
            HStack(spacing: 6) {
                Spacer()
                DeskPill(say("취소"), action: close).keyboardShortcut(.cancelAction)
                DeskPill(say("저장"), isMain: true, action: keep).disabled(isSaving).keyboardShortcut(.defaultAction)
            }
            .padding(.top, 18)
        }
        .padding(16)
        .frame(width: 360)
        .background(Tone.page.padding(-60))
        .foregroundStyle(Tone.text)
        .type(14)
        .tint(Tone.strong)
    }

    @ViewBuilder private var detail: some View {
        switch draft.kind {
        case .days: weekdays.padding(.top, 12)
        case .month:
            row(say("날")) { menu(say("날"), $draft.rhythm.day, (1...31).map { ($0, say("\($0)일")) } + [(-1, say("마지막 날"))]) }
        case .every:
            row(say("간격")) { menu(say("간격"), $draft.rhythm.minutes, gaps) }
        case .once:
            row(say("날짜")) {
                DatePicker(say("날짜"), selection: $draft.rhythm.at, in: Calendar.current.startOfDay(for: .now)..., displayedComponents: .date)
                    .labelsHidden().datePickerStyle(.field)
            }
        default: EmptyView()
        }
    }

    private var gaps: [(Int, String)] {
        Set([1, 2, 3, 4, 6, 8, 12].map { $0 * 60 } + [draft.rhythm.minutes]).sorted()
            .map { ($0, $0 % 60 == 0 ? say("\($0 / 60)시간마다") : say("\($0)분마다")) }
    }

    private var weekdays: some View {
        HStack(spacing: 6) {
            ForEach(0..<7, id: \.self) { day in
                let isOn = draft.rhythm.weekdays.contains(day)
                Button {
                    if !isOn { draft.rhythm.weekdays.insert(day) } else if draft.rhythm.weekdays.count > 1 { draft.rhythm.weekdays.remove(day) }
                } label: {
                    // 달력은 일요일부터, 본체는 월요일부터 센다
                    Text(Calendar.current.veryShortWeekdaySymbols[(day + 1) % 7]).type(13, isOn ? .semibold : .regular)
                        .foregroundStyle(isOn ? Tone.page : Tone.text)
                        .frame(maxWidth: .infinity)
                        .frame(height: 34)
                        .background(isOn ? Tone.strong : Tone.chosen, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                }
                .buttonStyle(DimStyle())
                .accessibilityLabel(Calendar.current.weekdaySymbols[(day + 1) % 7])
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
        }
    }

    // MARK: 시각

    private var clock: some View {
        row(say("시각")) {
            DeskPicks(part(\.isLate), [Choice(false, say("오전")), Choice(true, say("오후"))])
            menu(say("시"), part(\.hour), (1...12).map { ($0, say("\($0)시")) })
            menu(say("분"), part(\.minute), Set(stride(from: 0, to: 60, by: 5)).union([Clock(draft.rhythm.at).minute]).sorted().map { ($0, say("\(String(format: "%02d", $0))분")) })
        }
    }

    /// 열두 시간으로 나눈 시각.
    private struct Clock {
        var isLate: Bool
        var hour: Int
        var minute: Int

        init(_ date: Date) {
            let d = Calendar.current.dateComponents([.hour, .minute], from: date)
            isLate = (d.hour ?? 0) >= 12
            hour = (d.hour ?? 0) % 12 == 0 ? 12 : (d.hour ?? 0) % 12
            minute = d.minute ?? 0
        }

        func on(_ day: Date) -> Date { Calendar.current.date(bySettingHour: hour % 12 + (isLate ? 12 : 0), minute: minute, second: 0, of: day) ?? day }
    }

    private func part<Value>(_ path: WritableKeyPath<Clock, Value>) -> Binding<Value> {
        Binding { Clock(draft.rhythm.at)[keyPath: path] } set: { new in
            var clock = Clock(draft.rhythm.at)
            clock[keyPath: path] = new
            draft.rhythm.at = clock.on(draft.rhythm.at)
        }
    }

    private func row(_ name: String, @ViewBuilder tail: () -> some View) -> some View {
        HStack(spacing: 6) {
            Text(name).type(13).foregroundStyle(Tone.muted)
            Spacer(minLength: 8)
            tail()
        }
        .frame(height: 36)
        .padding(.top, 10)
    }

    private func menu(_ name: String, _ value: Binding<Int>, _ all: [(id: Int, title: String)]) -> some View {
        Picker(name, selection: value) { ForEach(all, id: \.id) { Text($0.title).tag($0.id) } }.labelsHidden().pickerStyle(.menu).fixedSize()
    }

    private func keep() {
        guard draft.words != nil else { return close() }
        isSaving = true
        Task {
            if await save(draft) { close() }
            isSaving = false
        }
    }
}
#endif
