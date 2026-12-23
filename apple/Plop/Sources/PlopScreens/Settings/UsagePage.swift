import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 얼마나 썼고 언제 다시 차나.
struct UsagePage: View {
    enum Part: String { case limits, spent }

    var body: some View {
        SettingParts(say("사용량"), [Choice(Part.limits, say("한도")), Choice(.spent, say("쓴 양"))]) { part in
            switch part {
            case .limits: LimitPart()
            case .spent: SpentPart()
            }
        }
    }
}

// MARK: - 한도

private struct LimitPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if let usage = plop.settings.usage {
            if let reach = usage.reach {
                HStack(spacing: Space.small) {
                    EngineDot(reach.ai.dot)
                    Text(reach.text).type(.sub).foregroundStyle(Tone.muted)
                }
                .padding(.horizontal, Space.card)
            }
            plans(usage)
            if !plop.settings.redo.isEmpty { RedoGroup(all: plop.settings.redo) }
            SettingGroup {
                Row(say("사용량 아끼기"), sub: say("쉬운 일은 가벼운 모델로"), opens: true, action: { go(.settings(.ai, at: "roles.saving")) })
                SwitchRow(
                    say("사용량 읽어 오기"), Binding { !usage.isOff } set: { plop.readUsage($0) }, sub: say("끄면 한도에 닿기 전에 알 수 없어요")
                )
                .here("limits.read")
            }
        } else {
            Rows { SkeletonRows(4) }
        }
    }

    @ViewBuilder private func plans(_ usage: Usage) -> some View {
        // 값을 모르는 AI 는 보이지 않는다
        let seen = usage.plans.filter { !$0.windows.isEmpty || $0.cost != nil }
        if usage.isOff {
            Blank(say("사용량을 읽지 않고 있어요"), .gauge)
        } else if seen.isEmpty {
            Blank(say("아직 읽어 온 사용량이 없어요"), .gauge, sub: say("AI 가 일을 하나 하고 나면 보여요.")) { refresh }
        } else {
            VStack(alignment: .leading, spacing: Space.small) {
                SectionHead(say("AI 마다")) { refresh }.padding(.horizontal, Space.card)
                ForEach(seen) { PlanCard(plan: $0) }
            }
            .here("limits.plans")
        }
    }

    private var refresh: some View { GlassButton(say("새로 고침"), .retry, size: .small) { plop.refreshUsage() } }
}

/// AI 하나의 한도들.
private struct PlanCard: View {
    let plan: Usage.Plan

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.large) {
                HStack(spacing: Space.small) {
                    EngineDot(plan.ai.dot).accessibilityHidden(true)
                    Text(plan.name).type(.row, .semibold).foregroundStyle(Tone.strong)
                    Spacer(minLength: Space.small)
                    if let kind = plan.plan { Text(kind).type(.sub).foregroundStyle(Tone.faint) }
                }
                ForEach(plan.windows) { WindowBar(window: $0) }
                if let cost = plan.cost {
                    HStack {
                        Text(say("이번 달")).type(.sub).foregroundStyle(Tone.muted)
                        Spacer()
                        Text(cost, format: .currency(code: "USD")).type(.sub).foregroundStyle(Tone.text)
                    }
                }
                if let line = plan.line { Text(line).type(.sub).foregroundStyle(Tone.faint) }
            }
        }
    }
}

private struct WindowBar: View {
    let window: Usage.Window

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(name).type(.sub).foregroundStyle(Tone.muted)
                Spacer(minLength: Space.small)
                Text(window.share, format: .percent.precision(.fractionLength(0))).type(.sub, .medium).foregroundStyle(Tone.strong)
            }
            ShareBar(window.share)
            if let line { Text(line).type(.sub).foregroundStyle(Tone.faint) }
        }
        .accessibilityElement(children: .combine)
    }

    private var name: String { [window.name, window.group].compactMap(\.self).joined(separator: " · ") }
    private var line: String? {
        let resets = window.resets.map { say("\(Moment.next($0))에 다시 차요") }
        if window.share >= 1 { return [say("다 썼어요"), resets].compactMap(\.self).joined(separator: " · ") }
        return [window.forecast, resets].compactMap(\.self).joined(separator: " · ")
    }
}

/// 0 에서 1 까지의 먹색 막대.
struct ShareBar: View {
    private let share: Double

    init(_ share: Double) { self.share = min(1, max(0, share)) }

    var body: some View {
        Capsule().fill(Tone.line).frame(height: 6)
            .overlay {
                GeometryReader { space in
                    Capsule().fill(Tone.strong).frame(width: share > 0 ? max(6, space.size.width * share) : 0)
                }
            }
            .animation(Move.small, value: share)
            .accessibilityHidden(true)
    }
}

/// 한도 때문에 다른 AI 가 대신 한 일들.
private struct RedoGroup: View {
    let all: [Redo]
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("대신 한 일"), hint: say("원래 맡을 AI 의 사용량이 다시 차면 다시 맡길 수 있어요.")) {
            ForEach(all) { redo in
                Row(redo.title, sub: line(redo)) {} tail: {
                    GlassButton(say("그대로 두기"), size: .small) { plop.redo(redo.id, again: false) }
                    if redo.isReady { GlassButton(say("다시 하기"), size: .small) { plop.redo(redo.id, again: true) } }
                }
            }
        }
        .here("limits.redo")
    }

    private func line(_ redo: Redo) -> String? {
        let did = redo.did.map { say("\($0)이 했어요") }
        return [did, redo.isReady ? nil : redo.when].compactMap(\.self).joined(separator: " · ")
    }
}

nonisolated extension SettingItem {
    static var usage: [SettingItem] {
        [
            SettingItem(.usage, at: "limits", say("AI 마다의 한도"), say("5시간 이번 주 남은 양 다시 차는 때 리셋 구독")),
            SettingItem(.usage, at: "limits.redo", say("대신 한 일"), say("다시 하기 다른 AI 한도")),
            SettingItem(.usage, at: "limits.read", say("사용량 읽어 오기"), say("끄기 켜기 새로 고침")),
            SettingItem(.usage, at: "spent", say("쓴 양"), say("날마다 모델 프로젝트 통계 토큰 그래프")),
        ]
    }
}

#Preview { SettingView(.usage).furnished(by: .sample) }
