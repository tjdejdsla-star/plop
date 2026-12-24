import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 얼마나 썼고 언제 다시 차나. 한 겹 아래에 쓴 양이 있다.
struct UsagePage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        if at == "/spent" { SettingPage(say("쓴 양")) { SpentPart() } } else { UsageHome() }
    }
}

private struct UsageHome: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var turn = 0.0
    @State private var isAsking = false

    var body: some View {
        SettingPage(Place.Setting.usage.title) {
            if let usage = plop.settings.usage {
                UsagePlans(usage: usage)
                #if os(macOS)
                WeekBars(days: usage.days)
                #endif
                if !plop.settings.redo.isEmpty { RedoGroup(all: plop.settings.redo) }
                SettingFold(holding: ["read"]) {
                    SettingGroup {
                        Row(say("쓴 양"), opens: true, action: { go(.settings(.usage, at: "/spent")) })
                        SwitchRow(
                            say("사용량 읽어 오기"), Binding { !usage.isOff } set: { plop.readUsage($0) }, sub: say("끄면 한도에 닿기 전에 알 수 없어요")
                        )
                        .here("read")
                    }
                }
            } else {
                Rows { SkeletonRows(4) }.padding(.top, SettingGap.plain)
            }
        } tail: {
            #if os(macOS)
            SheetTool(.retry, 13, say("새로 고침"), action: refresh).rotationEffect(.degrees(turn)).frame(height: 22)
            #else
            BarButton(.retry, say("새로 고침"), action: refresh).rotationEffect(.degrees(turn))
            #endif
        }
    }

    private func refresh() {
        guard !isAsking else { return }
        isAsking = true
        withAnimation(.easeInOut(duration: 0.6)) { turn += 360 }
        Task {
            await plop.refreshUsage()
            isAsking = false
        }
    }
}

#if os(macOS)
/// 최근 이레 동안 끝난 일의 수.
private struct WeekBars: View {
    let days: [Int]

    var body: some View {
        let days = days.suffix(7), top = max(1, days.max() ?? 1), total = days.reduce(0, +)
        if total > 0 {
            SettingGroup(say("최근 7일 끝난 일")) {
                HStack(alignment: .bottom, spacing: 0) {
                    ForEach(Array(days.enumerated()), id: \.offset) { i, count in
                        VStack(spacing: 6) {
                            RoundedRectangle(cornerRadius: 3, style: .continuous)
                                .fill(i == days.count - 1 ? Tone.strong : Tone.muted.opacity(0.35))
                                .frame(width: 18, height: max(3, 56 * CGFloat(count) / CGFloat(top)))
                            Text(Self.day(back: days.count - 1 - i)).type(12).foregroundStyle(Tone.faint)
                        }
                        .frame(maxWidth: .infinity)
                        .help(say("\(count)개"))
                        .accessibilityElement(children: .combine)
                        .accessibilityValue(say("\(count)개"))
                    }
                }
                .frame(height: 84, alignment: .bottom)
                .padding(.horizontal, Space.row)
                .padding(.vertical, 14)
            } tail: {
                Text("\(total)").type(12).foregroundStyle(Tone.faint)
            }
        }
    }

    private static func day(back: Int) -> String {
        let day = Calendar.current.date(byAdding: .day, value: -back, to: .now) ?? .now
        return Calendar.current.veryShortWeekdaySymbols[Calendar.current.component(.weekday, from: day) - 1]
    }
}
#endif

/// 한도 때문에 다른 AI 가 대신 한 일들. 넷이 넘으면 셋만 보인다.
private struct RedoGroup: View {
    let all: [Redo]
    @Environment(Plop.self) private var plop
    @State private var showsAll = false

    var body: some View {
        SettingGroup(say("되풀이하는 일")) {
            ForEach(showsAll ? all : Array(all.prefix(3))) { redo in
                Row(redo.title, sub: redo.did.map { say("\($0) 가 대신 했어요") }) { EmptyView() } tail: {
                    if redo.isReady {
                        GlassButton(say("다시 하기"), nil, pick(.plain, .main), size: .small) { plop.redo(redo.id, again: true) }
                    } else {
                        Text(redo.when.map { say("\($0)에 풀려요") } ?? say("아직 한도 안")).type(.sub).foregroundStyle(Tone.faint).lineLimit(1)
                    }
                }
                .help(say("한도에 닿아 다른 AI 가 대신 끝낸 일이에요. 원래 맡을 AI 로 다시 하면 결과가 나아질 수 있어요."))
            }
            if all.count > 3 {
                Row(showsAll ? say("접기") : say("모두 보기"), note: showsAll ? nil : say("\(all.count)개"), action: { withAnimation(Move.small) { showsAll.toggle() } }) {
                    EmptyView()
                } tail: { Glyph(.down, 10, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(showsAll ? 180 : 0)) }
            }
        } tail: {
            WordButton(say("모두 두기"), step: .sub) { for redo in all { plop.redo(redo.id, again: false) } }
        }
        .here("redo")
    }
}

nonisolated extension SettingItem {
    static var usage: [SettingItem] {
        [
            SettingItem(.usage, at: "limits", say("AI 마다의 한도"), say("5시간 이번 주 남은 양 다시 차는 때 리셋 구독 한도 비용")),
            SettingItem(.usage, at: "redo", say("되풀이하는 일"), say("다시 하기 다른 AI 한도 대신 한 일")),
            SettingItem(.usage, at: "read", say("사용량 읽어 오기"), say("끄기 켜기 새로 고침")),
            SettingItem(.usage, at: "/spent", say("쓴 양"), say("날마다 모델 프로젝트 통계 토큰 그래프")),
        ]
    }
}

#Preview { SettingView(.usage).furnished(by: .sample) }
