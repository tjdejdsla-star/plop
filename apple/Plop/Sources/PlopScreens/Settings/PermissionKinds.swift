import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Manual 의 표: 종류마다 묻기, 허용, 막기. 처음 값과 다른 것만 굵다.
struct KindTable: View {
    let permission: Permission
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        ForEach(permission.groups) { group in
            SettingGroup(group.name) { ForEach(group.kinds) { row($0) } }
        }
        if permission.kinds.contains(where: { $0.mode != $0.usual }) {
            reset.transition(.opacity)
        }
    }

    @ViewBuilder private var reset: some View {
        let words = say("모두 기본값으로")
        #if os(macOS)
        WordButton(words, step: .sub, tone: Tone.faint, action: restore).frame(maxWidth: .infinity, alignment: .trailing).padding(.top, -10)
        #else
        WordButton(words, tone: Tone.strong, action: restore).padding(.leading, 10).padding(.top, 22)
        #endif
    }

    private func restore() {
        withAnimation(Move.small) { plop.set(modes: Dictionary(permission.kinds.map { ($0.id, $0.usual) }) { $1 }) }
    }

    @ViewBuilder private func row(_ kind: Permission.Kind) -> some View {
        let differs = kind.mode != kind.usual
        if Taste.isMac {
            ValueRow(
                kind.name, Binding { kind.mode } set: { plop.set(mode: $0, for: kind.id) }, kind.modes.map { Choice($0, $0.name) }, sub: kind.about,
                look: differs ? .strong : .menu)
        } else {
            Row(kind.name, opens: true, action: { go(.settings(.permission, at: "/kind/\(kind.id)")) }) { EmptyView() } tail: {
                Text(kind.mode.name).type(.value, differs ? .semibold : .regular).foregroundStyle(differs ? Tone.strong : Tone.faint).lineLimit(1)
                    .padding(.trailing, -8)
            }
        }
    }
}

/// 항목 하나를 어떻게 할지 고르는 쪽.
struct KindPage: View {
    let id: String
    @Environment(Plop.self) private var plop

    var body: some View {
        let kind = plop.settings.permission.value?.kinds.first { $0.id == id }
        SettingPage(kind?.name ?? say("항목")) {
            if let kind {
                SettingGroup {
                    ForEach(kind.modes, id: \.self) { mode in
                        PickRow(mode.name, mode == kind.usual ? say("plop 기본값") : nil, isPicked: mode == kind.mode) { plop.set(mode: mode, for: id) }
                    }
                }
            }
        }
    }
}

/// 다시 묻지 않기로 한 것들.
struct GrantPage: View {
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    #if os(macOS)
    var body: some View {
        let isEmpty = plop.settings.grants.value?.isEmpty ?? true
        SettingPage(say("허용한 항목")) {
            if isAsking {
                AskBox(say("모두 거둘까요?"), say("다음부터 다시 물어요."), yes: say("모두 거두기")) {
                    isAsking = false
                    plop.forgetAllGrants()
                } no: {
                    isAsking = false
                }
                .padding(.bottom, -6)
            }
            SettingLoaded(plop.settings.grants) { grants in
                SettingGroup {
                    if grants.isEmpty { EmptyLine(say("허용한 항목이 없어요.")) } else { ForEach(grants) { GrantRow(grant: $0) } }
                }
            }
        } tail: {
            if !isEmpty, !isAsking { WordButton(say("모두 거두기"), step: .sub, tone: Tone.faint) { isAsking = true }.frame(height: 22) }
        }
        .animation(Move.small, value: isAsking)
        .animation(Move.small, value: plop.settings.grants.value)
    }
    #else
    var body: some View {
        let isEmpty = plop.settings.grants.value?.isEmpty ?? true
        SettingPage(say("허용한 항목"), lead: isEmpty ? nil : say("한 번 허용해서 다음부터 묻지 않는 것이에요. 지우면 다음에 다시 물어요.")) {
            SettingLoaded(plop.settings.grants) { grants in
                if grants.isEmpty {
                    Blank(say("허용한 항목이 없어요"), .done, sub: say("확인 카드에서 허용하면 여기에 모여요"))
                } else {
                    SettingGroup { ForEach(grants) { GrantRow(grant: $0) } }
                    SettingGroup {
                        Row(say("모두 지우기"), action: { isAsking = true })
                            .confirm($isAsking, say("모두 지울까요?"), about: say("다음부터 다시 물어요."), yes: say("모두 지우기")) { plop.forgetAllGrants() }
                    }
                }
            }
        }
        .animation(Move.small, value: plop.settings.grants.value)
    }
    #endif
}

private struct GrantRow: View {
    let grant: Grant
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    var body: some View {
        #if os(macOS)
        Row(grant.title, sub: grant.what) { EmptyView() } tail: { WordButton(say("거두기"), step: .sub) { plop.forget(grant: grant.id) } }
        #else
        Row(grant.title, sub: [grant.what, say("\(grant.count)번 통과"), grant.day].compactMap(\.self).joined(separator: " · "), action: { isAsking = true })
            .confirm($isAsking, say("이 항목을 지울까요?"), yes: say("지우기")) { plop.forget(grant: grant.id) }
        #endif
    }
}

/// 지나간 물음과 저절로 지나간 것.
struct PassedPage: View {
    private enum Show: String { case all, denied, full }
    @Environment(Plop.self) private var plop
    @State private var show = Show.all

    var body: some View {
        SettingPage(say("권한 기록")) {
            if !Taste.isMac { bar.padding(.top, 18) }
            SettingLoaded(plop.settings.log()) { rows in
                let seen = rows.filter(isShown)
                if !seen.isEmpty {
                    SettingGroup { ForEach(seen.prefix(pick(300, 200))) { PassedRow(passed: $0) } }
                } else if Taste.isMac {
                    SettingGroup { EmptyLine(show == .all ? say("지난 7일 기록이 없어요.") : say("이 칸에 든 기록이 없어요.")) }
                } else {
                    SettingHint(say("기록 없음"))
                }
            }
        } tail: {
            if Taste.isMac { bar.frame(height: 22) }
        }
    }

    private var bar: some View {
        LevelBar($show, [.init(.all, say("모두")), .init(.denied, say("거절")), .init(.full, Level.full.name, Level.full.icon)])
    }

    private func isShown(_ passed: Passed) -> Bool {
        switch show {
        case .all: true
        case .denied: passed.way == .denied
        case .full: passed.way == .full
        }
    }
}

private struct PassedRow: View {
    let passed: Passed
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Row(passed.title, sub: line, action: passed.job.map { job in { go(.job(job)) } }) { EmptyView() } tail: {
            HStack(spacing: Space.tight) {
                if passed.way == .full, !Taste.isMac { Glyph(.shield, 10) }
                Text(way).type(.sub, pick(passed.way == .denied ? .semibold : .regular, .medium))
            }
            .foregroundStyle(passed.way == .denied ? Tone.strong : Tone.faint)
            if passed.canPass, Novel.pass.isIn {
                RowMenu(say("\(passed.title) 더 보기")) { [[MenuItem(say("이번만 허용"), .check) { plop.pass(passed) }]] }
            }
        }
        .help(passed.what ?? "")
    }

    private var way: String {
        switch passed.way {
        case .auto: say("자동")
        case .asked: say("물어서 허용")
        case .denied: say("거절")
        case .full: Level.full.name
        case .waiting: say("물음")
        case .missed: say("답 없음")
        }
    }

    /// "오늘 7:28", 그 밖은 "10월 15일 14:16".
    private static func when(_ date: Date) -> String {
        let part = Calendar.current.dateComponents([.hour, .minute], from: date)
        let clock = String(format: "%d:%02d", part.hour ?? 0, part.minute ?? 0)
        return Calendar.current.isDateInToday(date) ? say("오늘 \(clock)") : "\(date.formatted(.dateTime.month().day())) \(clock)"
    }

    private var line: String { [passed.at.map(Self.when), passed.from].compactMap(\.self).joined(separator: " · ") }
}
