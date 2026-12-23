import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 종류마다 묻기, 허용, 막기.
struct KindPart: View {
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    var body: some View {
        SettingLoaded(plop.settings.permission) { permission in
            if permission.level != .manual {
                Hint(say("지금은 \(permission.level.name) 단계예요. 하나라도 바꾸면 Manual 로 바뀌어요.")).padding(.horizontal, Space.card)
            }
            ForEach(permission.groups) { group in
                SettingGroup(group.name) {
                    ForEach(group.kinds) { kind in
                        LongValueRow(
                            kind.name, kind.about, Binding { kind.mode } set: { plop.set(mode: $0, for: kind.id) }, kind.modes.map { ($0, $0.name) })
                    }
                }
            }
            if permission.kinds.contains(where: { $0.mode != $0.usual }) {
                SettingGroup {
                    Row(say("모두 기본값으로"), .undo, action: { isAsking = true })
                        .confirm($isAsking, say("바꾼 것을 모두 처음대로 할까요?"), yes: say("기본값으로")) {
                            plop.set(modes: Dictionary(permission.kinds.map { ($0.id, $0.usual) }) { $1 })
                        }
                }
            }
        }
    }
}

/// 다시 묻지 않기로 한 것들.
struct GrantPart: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingLoaded(plop.settings.grants) { grants in
            if grants.isEmpty {
                Blank(say("기억한 허용이 없어요"), .shield, sub: say("늘 허용으로 답한 일이 여기에 모여요."))
            } else {
                SettingGroup(say("다시 묻지 않는 일"), hint: say("거두면 다음에는 다시 물어요.")) {
                    ForEach(grants) { grant in
                        Row(grant.title, sub: grant.count > 0 ? say("\(grant.count)번 했어요") : nil) {} tail: {
                            GlassButton(say("거두기"), size: .small) { plop.forget(grant: grant.id) }
                        }
                    }
                } tail: {
                    if grants.count > 1 { GlassButton(say("모두 거두기"), size: .small) { plop.forgetAllGrants() } }
                }
            }
        }
    }
}

/// 지나간 물음과 저절로 지나간 것.
struct PassedPart: View {
    private enum Show: String { case all, denied, auto }
    @Environment(Plop.self) private var plop
    @State private var show = Show.all

    var body: some View {
        SettingLoaded(plop.settings.log()) { rows in
            if rows.isEmpty {
                Blank(say("아직 기록이 없어요"), .history, sub: say("AI 가 묻거나 스스로 지나간 일이 여기에 모여요."))
            } else {
                let kinds = Set(rows.map(\.way))
                if kinds.count > 1 { Chooser($show, choices(kinds)) }
                let seen = rows.filter(isShown)
                SettingGroup(say("지난 \(PlopStore.Settings.logDays)일"), hint: seen.isEmpty ? say("여기에 드는 기록은 없어요.") : nil) {
                    ForEach(seen) { PassedRow(passed: $0) }
                }
            }
        }
    }

    private func choices(_ kinds: Set<Passed.Way>) -> [Choice<Show>] {
        [Choice(Show.all, say("모두"))] + (kinds.contains(.denied) ? [Choice(.denied, say("거절"))] : [])
            + (kinds.isDisjoint(with: [.auto, .full]) ? [] : [Choice(.auto, say("묻지 않고 한 것"))])
    }

    private func isShown(_ passed: Passed) -> Bool {
        switch show {
        case .all: true
        case .denied: passed.way == .denied
        case .auto: passed.way == .auto || passed.way == .full
        }
    }
}

private struct PassedRow: View {
    let passed: Passed
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        HStack(spacing: 0) {
            Row(passed.from ?? passed.title, sub: line, note: passed.at.map { Moment.ago($0) }, action: passed.job.map { job in { go(.job(job)) } }) {} tail: { EmptyView() }
            if passed.canPass {
                GlassButton(say("이번만 허용"), size: .small) { plop.pass(passed) }.padding(.trailing, Space.card)
            }
        }
    }

    private var line: String {
        let way =
            switch passed.way {
            case .auto: say("검토하고 했어요")
            case .asked: say("물어봤어요")
            case .denied: say("하지 않았어요")
            case .full: say("Super 로 했어요")
            }
        let what = passed.what?.split(whereSeparator: \.isNewline).first.map(String.init)
        return [way, passed.title == passed.from ? nil : passed.title, what].compactMap(\.self).joined(separator: " · ")
    }
}
