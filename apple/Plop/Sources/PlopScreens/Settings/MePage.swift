import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 나에 대해 plop 이 아는 것. `at` 이 "sheet.me" 처럼 오면 기억 한 장을 글로 고친다.
struct MePage: View {
    enum Part: String { case facts, sheets }
    @Environment(\.settingAt) private var at
    @Environment(\.go) private var go

    var body: some View {
        if let sheet = at.flatMap({ $0.hasPrefix("sheet.") ? String($0.dropFirst(6)) : nil }) {
            SheetPage(id: sheet).environment(\.leave, Leave { go(.settings(.me, at: "sheets")) })
        } else {
            SettingParts(say("나"), [Choice(Part.facts, say("기억")), Choice(.sheets, say("글로 고치기"))]) { part in
                switch part {
                case .facts: FactPart()
                case .sheets: SheetPart()
                }
            }
        }
    }
}

// MARK: - 기억

private struct FactPart: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingLoaded(plop.settings.me) { me in
            SettingGroup(hint: say("부르는 이름, 답하는 말투, 늘 지킬 것을 적어 두면 모든 AI 가 따라요.")) {
                AddLine(say("예: 저를 달이라고 불러 줘")) { plop.remember($0) }
            }
            .here("facts.add")
            if !me.maybe.isEmpty { MaybeGroup(all: me.maybe) }
            if me.facts.isEmpty {
                Blank(say("아직 기억하는 것이 없어요"), .person)
            } else {
                ForEach(kinds(of: me)) { kind in
                    SettingGroup(kind.name) {
                        ForEach(me.facts.filter { $0.kind == kind.id }) { FactRow(fact: $0, kinds: me.kinds) }
                    }
                }
            }
            MemoryRules(me: me)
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
            .padding(.horizontal, Space.card)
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
                .here("facts.on")
            ValueRow(
                say("대화에서 알아챈 것"), Binding { me.learning } set: { plop.set(learning: $0) },
                [Choice(.auto, say("바로 기억하기")), Choice(.ask, say("먼저 물어보기")), Choice(.off, say("기억하지 않기"))]
            )
            .here("facts.learn")
            if me.forgotten > 0 { Row(say("지운 기억 되살리기"), .undo, note: "\(me.forgotten)", action: { plop.bringFactsBack() }) }
            if !me.facts.isEmpty { Row(say("기억 모두 지우기"), .trash, action: { plop.forgetAllFacts() }) }
        }
    }
}

nonisolated extension SettingItem {
    static var me: [SettingItem] {
        [
            SettingItem(.me, at: "facts", say("나에 대한 기억"), say("메모리 이름 말투 호칭 취향 지시")),
            SettingItem(.me, at: "facts.on", say("기억한 것 쓰기"), say("메모리 끄기 켜기")),
            SettingItem(.me, at: "facts.learn", say("대화에서 알아챈 것"), say("자동 기억 학습 배우기")),
            SettingItem(.me, at: "sheets", say("기억을 글로 고치기"), say("한 장 프로젝트 기억 지시문")),
        ]
    }
}

#Preview { SettingView(.me).furnished(by: .sample) }
