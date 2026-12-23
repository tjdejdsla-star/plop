import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 때를 손으로 고르는 줄들: 얼마나 자주, 무슨 요일이나 며칠, 몇 시.
struct RhythmPick: View {
    @Binding var rhythm: Rhythm

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Chooser($rhythm.kind, Rhythm.Kind.allCases.map { Choice($0, $0.name) })
            if rhythm.kind == .weekly { weekdays }
            if rhythm.kind != .every { time }
        }
        .padding(.horizontal, Space.card)
        .padding(.vertical, Space.medium)
        if rhythm.kind == .monthly {
            ValueRow(say("며칠"), $rhythm.day, (1...31).map { Choice($0, say("\($0)일")) } + [Choice(-1, say("마지막 날"))])
        }
        if rhythm.kind == .every {
            ValueRow(say("얼마마다"), $rhythm.minutes, Self.steps(rhythm.minutes).map { Choice($0, Self.name($0)) })
        }
    }

    private var time: some View {
        DatePicker(say("시각"), selection: $rhythm.at, displayedComponents: rhythm.kind == .once ? [.date, .hourAndMinute] : .hourAndMinute)
            .datePickerStyle(.compact)
            .type(.row)
            .foregroundStyle(Tone.text)
    }

    private var weekdays: some View {
        HStack(spacing: 6) {
            ForEach(0..<7, id: \.self) { day in
                let isOn = rhythm.weekdays.contains(day)
                Button { if isOn { rhythm.weekdays.remove(day) } else { rhythm.weekdays.insert(day) } } label: {
                    Text(Self.letter(day))
                        .type(.sub, isOn ? .semibold : .regular)
                        .foregroundStyle(isOn ? Tone.inverse : Tone.muted)
                        .frame(maxWidth: .infinity, minHeight: Extent.touch)
                        .background(isOn ? Tone.strong : Tone.fill, in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Self.whole(day))
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
        }
    }

    // 달력은 일요일부터, 본체는 월요일부터 센다
    private static func letter(_ day: Int) -> String { Calendar.current.veryShortWeekdaySymbols[(day + 1) % 7] }
    private static func whole(_ day: Int) -> String { Calendar.current.weekdaySymbols[(day + 1) % 7] }

    private static func steps(_ now: Int) -> [Int] { Set([10, 15, 30, 60, 120, 180, 360, 720] + [now]).sorted() }
    private static func name(_ minutes: Int) -> String { minutes % 60 == 0 ? say("\(minutes / 60)시간마다") : say("\(minutes)분마다") }
}

extension Rhythm.Kind {
    var name: String {
        switch self {
        case .once: say("한 번")
        case .daily: say("매일")
        case .weekly: say("매주")
        case .monthly: say("매달")
        case .every: say("일정한 사이")
        }
    }
}

/// 때와 할 일 말고 더 정할 수 있는 것.
struct BookingMore: Equatable {
    var project: String?
    var engine: String?
    var isQuiet = false
    var keepsThread = false
    var most = 0
    var ends = false
    var until = Calendar.current.date(byAdding: .month, value: 1, to: .now) ?? .now

    func fill(_ form: inout API.BookingForm) {
        if let project { form.project = project }
        if let engine { form.engine = engine }
        if isQuiet { form.isQuiet = true }
        if keepsThread { form.keepsThread = true }
        if most > 0 { form.most = most }
        if ends { form.until = MonthGrid.id(until) }
    }
}

struct BookingMoreRows: View {
    @Binding var more: BookingMore
    /// 맡는 AI 는 처음 만들 때만 정할 수 있다.
    let picksEngine: Bool
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("더 정하기"), hint: say("컴퓨터가 꺼져 때를 놓치면, 한 번 할 일은 지금 할지 묻고 되풀이하는 일은 다음 차례에 해요")) {
            ValueRow(sayOne("프로젝트"), $more.project, [Choice(nil, say("없음"))] + (plop.projects.cards.value ?? []).map { Choice($0.name, $0.name) })
            if picksEngine {
                ValueRow(say("맡을 AI"), $more.engine, [Choice(nil, say("알아서"))] + engines.map { Choice($0.id, $0.name) })
            }
            SwitchRow(say("조용히 하기"), $more.isQuiet, sub: say("알릴 것이 없으면 알림을 보내지 않아요"))
            SwitchRow(say("한 스레드에 이어서"), $more.keepsThread, sub: say("차례마다 새 스레드를 만들지 않아요"))
            ValueRow(say("몇 번까지"), $more.most, Self.counts(more.most).map { Choice($0, $0 == 0 ? say("계속") : say("\($0)번")) })
            SwitchRow(say("끝나는 날 정하기"), $more.ends)
            if more.ends {
                DatePicker(say("끝나는 날"), selection: $more.until, in: Date.now..., displayedComponents: .date)
                    .datePickerStyle(.compact)
                    .type(.row)
                    .foregroundStyle(Tone.text)
                    .padding(.horizontal, Space.card)
                    .padding(.vertical, Space.small)
            }
        }
    }

    private var engines: [PlopData.Engine] { plop.settings.engines.value?.all.filter(\.canWork) ?? [] }
    private static func counts(_ now: Int) -> [Int] { Set([0, 1, 3, 5, 10, 30, 100] + [now]).sorted() }
}
