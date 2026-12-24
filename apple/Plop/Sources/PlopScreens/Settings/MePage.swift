import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 나에 대해 plop 이 아는 것. 한 장의 글로 고치고, 하나씩 보는 것은 한 겹 아래에 있다.
struct MePage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        switch at {
        case "/facts"?: FactPage()
        case let at? where at.hasPrefix("/sheet/"): SheetPage(id: String(at.dropFirst(7)))
        default: MeHome()
        }
    }
}

private struct MeHome: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(Place.Setting.me.title) {
            SettingLoaded(plop.settings.sheets) { sheets in
                SettingGroup { ForEach(sheets.filter(\.isMe)) { row($0, say("나")) } }
                let projects = sheets.filter { !$0.isMe }
                if !projects.isEmpty { SettingGroup(say("프로젝트 기억"), isLined: Taste.isMac) { ForEach(projects) { row($0, $0.title) } } }
            }
            SettingLoaded(plop.settings.me) { me in
                if !me.maybe.isEmpty { MaybeGroup(all: me.maybe) }
                if Novel.folds.isIn {
                    SettingFold(holding: ["on", "learn"]) {
                        SettingGroup { Row(say("기억 하나씩 보기"), note: say("\(me.facts.count)개"), opens: true, action: { go(.settings(.me, at: "/facts")) }) }
                        MemoryRules(me: me)
                    }
                }
            }
        }
    }

    private func row(_ sheet: Sheet, _ title: String) -> some View {
        Row(title, note: sheet.count > 0 ? say("\(sheet.count)줄") : nil, opens: true, action: { go(.settings(.me, at: "/sheet/\(sheet.id)")) })
    }
}

// MARK: - 기억

private struct FactPage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("기억 하나씩 보기")) {
            SettingLoaded(plop.settings.me) { me in
                SettingGroup(hint: say("부르는 이름, 답하는 말투, 늘 지킬 것을 적어 두면 모든 AI 가 따라요.")) {
                    AddLine(say("예: 저를 달이라고 불러 줘")) { plop.remember($0) }
                }
                if me.facts.isEmpty {
                    Blank(say("아직 기억하는 것이 없어요"), .person)
                } else {
                    ForEach(kinds(of: me)) { kind in
                        SettingGroup(kind.name) {
                            ForEach(me.facts.filter { $0.kind == kind.id }) { FactRow(fact: $0, kinds: me.kinds) }
                        }
                    }
                }
            }
        }
    }

    /// 든 것이 있는 갈래만. 본체가 모르는 갈래도 빠뜨리지 않는다.
    private func kinds(of me: AboutMe) -> [AboutMe.Kind] {
        let known = me.kinds.filter { kind in me.facts.contains { $0.kind == kind.id } }
        let rest = Set(me.facts.map(\.kind)).subtracting(me.kinds.map(\.id)).sorted()
        return known + rest.map { AboutMe.Kind(id: $0, name: say("그 밖")) }
    }
}

private struct FactRow: View {
    let fact: AboutMe.Fact
    let kinds: [AboutMe.Kind]
    @Environment(Plop.self) private var plop
    @State private var isOpen = false
    @State private var text: String?

    var body: some View {
        if let text {
            HStack(spacing: Space.small) {
                Field(Binding { text } set: { self.text = $0 }, say("기억할 것"), done: save)
                GlassButton(say("그만두기"), size: .small) { self.text = nil }
                GlassButton(say("고치기"), nil, .main, size: .small, action: save).disabled(text.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .padding(.horizontal, Space.row)
            .padding(.vertical, Space.medium)
        } else {
            LongRow(fact.text, fact.source, action: { isOpen = true }) {
                HStack(spacing: Space.small) {
                    if fact.isPinned { Glyph(.pin, 12).foregroundStyle(Tone.faint) }
                    Glyph(.dots, 14, .medium).foregroundStyle(Tone.muted)
                }
                .popup($isOpen) { MenuList(acts, moves, [MenuItem(say("지우기"), .trash) { plop.forget(fact: fact) }]) }
            }
        }
    }

    private var acts: [MenuItem] {
        [
            MenuItem(say("고치기"), .rename) { text = fact.text },
            MenuItem(fact.isPinned ? say("고정 풀기") : say("고정하기"), fact.isPinned ? .unpin : .pin) { plop.edit(fact: fact, isPinned: !fact.isPinned) },
        ]
    }

    private var moves: [MenuItem] { kinds.map { kind in MenuItem(kind.name, chosen: kind.id == fact.kind) { plop.edit(fact: fact, kind: kind.id) } } }

    private func save() {
        guard let new = text?.trimmingCharacters(in: .whitespacesAndNewlines), !new.isEmpty else { return }
        if new != fact.text { plop.edit(fact: fact, text: new) }
        text = nil
    }
}

/// 대화에서 알아챈 것을 기억할지 묻는다.
private struct MaybeGroup: View {
    let all: [AboutMe.Fact]
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("기억할까요?")) {
            ForEach(all) { fact in
                LongRow(fact.text, nil) {
                    GlassButton(say("아니요"), size: .small) { plop.settle(maybe: fact, keep: false) }
                    GlassButton(say("기억하기"), size: .small) { plop.settle(maybe: fact, keep: true) }
                }
            }
        }
    }
}

private struct MemoryRules: View {
    let me: AboutMe
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("기억하는 방식")) {
            SwitchRow(say("기억한 것 쓰기"), Binding { me.isOn } set: { plop.set(memory: $0) }, sub: say("끄면 적어 둔 것을 AI 에게 알리지 않아요"))
                .here("on")
            ValueRow(
                say("대화에서 알아챈 것"), Binding { me.learning } set: { plop.set(learning: $0) },
                [Choice(.auto, say("바로 기억하기")), Choice(.ask, say("먼저 물어보기")), Choice(.off, say("기억하지 않기"))]
            )
            .here("learn")
            if me.forgotten > 0 { Row(say("지운 기억 되살리기"), .undo, note: "\(me.forgotten)", action: { plop.bringFactsBack() }) }
            if !me.facts.isEmpty { Row(say("기억 모두 지우기"), .trash, action: { plop.forgetAllFacts() }) }
        }
    }
}

nonisolated extension SettingItem {
    static var me: [SettingItem] {
        [
            SettingItem(.me, say("나를 기억하기"), say("메모리 이름 말투 호칭 취향 지시 프로젝트 기억")),
            SettingItem(.me, at: "/facts", say("기억 하나씩 보기"), say("메모리 더하기 지우기 고정")),
            SettingItem(.me, at: "on", say("기억한 것 쓰기"), say("메모리 끄기 켜기")),
            SettingItem(.me, at: "learn", say("대화에서 알아챈 것"), say("자동 기억 학습 배우기")),
        ]
    }
}

#Preview { SettingView(.me).furnished(by: .sample) }
