import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 이어 둔 AI 와 누가 무엇을 맡는지. `at` 이 "engine.claude" 면 그 AI 하나의 쪽이다.
struct AIPage: View {
    enum Part: String { case list, roles }
    @Environment(\.settingAt) private var at
    @Environment(\.go) private var go

    var body: some View {
        if let engine = at.flatMap(Self.engine) {
            EnginePage(id: engine).environment(\.leave, Leave { go(.settings(.ai)) })
        } else {
            SettingParts(say("AI"), [Choice(Part.list, say("쓸 AI")), Choice(.roles, say("역할"))]) { part in
                switch part {
                case .list: AIList()
                case .roles: AIRoles()
                }
            }
        }
    }

    private static func engine(_ at: String) -> String? { at.hasPrefix("engine.") ? String(at.dropFirst(7)) : nil }
    static func place(of engine: String) -> Place { .settings(.ai, at: "engine.\(engine)") }
}

/// 같은 AI 의 계정들을 한 줄로 모은 것.
struct Family: Identifiable {
    let engine: PlopData.Engine
    /// 이 AI 의 계정마다의 엔진 이름. 첫째가 처음부터 있던 것.
    let ids: [String]
    let isOn: Bool
    var id: String { engine.id }

    static func all(_ engines: Engines, _ accounts: [Account]) -> [Family] {
        let extra = Set(accounts.filter { !$0.isFirst }.map(\.id))
        return engines.all.filter { !$0.isHidden && !extra.contains($0.id) && !($0.ai == .local && $0.link == .missing) }.map { engine in
            let ids = [engine.id] + accounts.filter { $0.ai == engine.ai && $0.id != engine.id && engine.ai != .local }.map(\.id)
            return Family(engine: engine, ids: ids, isOn: engines.roles.values.joined().contains { ids.contains($0.engine) })
        }
    }

    /// 지금 어떤지 한 줄. 쓸 수 있으면 무엇을 잘하는지.
    var line: String? {
        if engine.isBusy { return say("연결하는 중") }
        if let until = engine.restsUntil { return say("사용량을 다 썼어요 · \(Moment.next(until))") }
        switch engine.link {
        case .ready: return engine.whyOff ?? (engine.good.isEmpty ? engine.line : engine.good.prefix(3).joined(separator: " · "))
        case .signIn: return say("로그인이 필요해요")
        case .install: return say("아직 설치하지 않았어요")
        case .missing: return engine.whyOff ?? engine.line
        }
    }
}

// MARK: - 쓸 AI

private struct AIList: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingLoaded(plop.settings.engines) { engines in
            SettingGroup(say("이어 둔 AI"), icons: true) {
                ForEach(Family.all(engines, plop.settings.accounts.value ?? [])) { FamilyRow(family: $0) }
            } tail: {
                GlassButton(say("새로 찾기"), .search, size: .small) { plop.findAIs() }
            }
            .here("list.find")
            if let more = plop.settings.otherAIs.value, !more.isEmpty { OtherAIs(all: more) }
            if plop.settings.depth == .pro { AddAddress() }
        }
        .task { await plop.settings.accounts.watch() }
        .task { await plop.settings.otherAIs.watch() }
    }
}

private struct FamilyRow: View {
    let family: Family
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        HStack(spacing: 0) {
            Row(family.engine.name, sub: family.line, action: open) { EngineDot(family.engine.ai.dot).frame(width: Mark.slot).accessibilityHidden(true) } tail: { EmptyView() }
            control
            Button(action: open) {
                Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace)
                    .padding(.leading, Space.medium).padding(.trailing, Space.card).frame(maxHeight: .infinity)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHidden(true)
        }
    }

    @ViewBuilder private var control: some View {
        if family.engine.isBusy {
            PlopDesign.Mark.running
        } else if family.engine.link == .ready {
            Knob(say("\(family.engine.name) 쓰기"), Binding { family.isOn } set: { plop.set(engines: family.ids, on: $0) })
        } else if let fix = family.engine.fix, let label = family.engine.fixLabel {
            GlassButton(label, size: .small) { plop.connect(engine: family.engine.id, fix) }
        }
    }

    private func open() { go(AIPage.place(of: family.id)) }
}

private struct OtherAIs: View {
    let all: [OtherAI]
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("이 컴퓨터에서 찾은 AI")) {
            ForEach(all) { ai in
                Row(ai.name, sub: ai.line) {} tail: {
                    if ai.isOn {
                        GlassButton(say("떼기"), size: .small) { plop.set(otherAI: ai.id, on: false) }
                    } else if ai.canJoin {
                        GlassButton(say("붙이기"), size: .small) { plop.set(otherAI: ai.id, on: true) }
                    }
                }
            }
        }
    }
}

/// 주소를 아는 AI 를 붙인다. 자세히 보기로 둔 사람에게만 보인다.
private struct AddAddress: View {
    @Environment(Plop.self) private var plop
    @State private var name = ""
    @State private var address = ""
    @State private var model = ""
    @State private var key = ""
    @State private var isSending = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(say("주소로 붙이기")).padding(.horizontal, Space.card)
            Card {
                VStack(alignment: .leading, spacing: Space.small) {
                    Field($name, say("이름"))
                    Field($address, say("주소"))
                    Field($model, say("모델 이름(없어도 돼요)"))
                    Field($key, say("키 보관소에 둔 이름(없어도 돼요)"))
                    HStack {
                        Spacer()
                        GlassButton(say("붙이기"), size: .small, action: send).disabled(address.isEmpty || isSending)
                    }
                }
            }
            Hint(say("OpenAI 와 같은 방식으로 답하는 AI 면 붙일 수 있어요.")).padding(.horizontal, Space.card)
        }
        .here("list.address")
    }

    private func send() {
        isSending = true
        Task {
            if await plop.add(ai: name, at: address, model: model.isEmpty ? nil : model, key: key.isEmpty ? nil : key) {
                (name, address, model, key) = ("", "", "", "")
            }
            isSending = false
        }
    }
}

nonisolated extension SettingItem {
    static var ai: [SettingItem] {
        [
            SettingItem(.ai, at: "list", say("쓸 AI"), say("클로드 코덱스 제미나이 챗GPT 연결 로그인 켜기 끄기")),
            SettingItem(.ai, at: "list.find", say("새로 찾기"), say("설치 자동 찾기 로컬 내 컴퓨터 AI")),
            SettingItem(.ai, at: "engine.claude", say("Claude 계정"), say("여러 계정 로그인 전환 구독 모델")),
            SettingItem(.ai, at: "engine.codex", say("Codex 계정"), say("ChatGPT 챗GPT 로그인 전환 모델")),
            SettingItem(.ai, at: "engine.gemini", say("Gemini 계정"), say("구글 제미나이 로그인 API 키 모델")),
            SettingItem(.ai, at: "roles", say("역할"), say("분배 순서 차례 누가 맡기 모델 노력")),
            SettingItem(.ai, at: "roles.choosing", say("고르는 법"), say("알아서 가장 잘할 AI 정한 순서")),
            SettingItem(.ai, at: "roles.saving", say("사용량 아끼기"), say("한도 절약 균형")),
        ]
    }
}

#Preview { SettingView(.ai).furnished(by: .sample) }
