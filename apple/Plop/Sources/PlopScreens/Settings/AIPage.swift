import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 플롭이 쓰는 계정과, 어느 AI 에게 어떻게 맡길지. 한 겹 아래 쪽은 `at` 이 "/" 로 시작한다.
struct AIPage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        switch at {
        case "/add"?: AddAccountPage(kind: nil)
        case "/engines"?: EnginesPage()
        case let at? where at.hasPrefix("/add/"): AddAccountPage(kind: String(at.dropFirst(5)))
        #if os(macOS)
        case let at? where at.hasPrefix("/google/"): GoogleWait(at: at)
        #else
        case let at? where at.hasPrefix("/role/"): if let role = Engines.Role(rawValue: String(at.dropFirst(6))) { RolePage(role: role) }
        #endif
        case let at? where at.hasPrefix("/engines/"): EnginePage(id: String(at.dropFirst(9)))
        default: AIHome()
        }
    }

    static func place(of engine: String) -> Place { .settings(.ai, at: "/engines/\(engine)") }
}

private struct AIHome: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(Place.Setting.ai.title) {
            #if os(macOS)
            SettingLoaded(plop.settings.engines, failed: Self.failed) { usable($0) }
            SettingLoaded(plop.settings.accounts, failed: say("계정을 불러오지 못했어요. Mac 연결을 확인하세요.")) { AccountGroup(book: $0) }
            if let engines = plop.settings.engines.value {
                SettingFold(holding: ["roles.choosing", "roles.saving", "role.work", "role.talk", "role.plan", "list.find", "list.address"]) {
                    choosing(engines)
                    ForEach(Self.roles, id: \.self) { RoleBox(role: $0, engines: engines) }
                    more(engines)
                }
            }
            #else
            head
            SettingLoaded(plop.settings.accounts, failed: say("계정을 불러오지 못했어요. Mac 연결을 확인하세요.")) { AccountGroup(book: $0) }
            SettingLoaded(plop.settings.engines, failed: Self.failed) { engines in
                if let fault = engines.fault { SettingGroup(icons: true) { Row(fault, .warn) } }
                choosing(engines)
                usable(engines)
                SettingFold(holding: ["list.find", "list.address"]) {
                    roles(engines)
                    more(engines)
                }
            }
            #endif
        }
        .refreshable { _ = await plop.findEngines().value }
        .task { await plop.settings.accounts.watch() }
        .task { await plop.settings.otherAIs.watch() }
    }

    private func usable(_ engines: Engines) -> some View {
        SettingGroup(say("쓸 AI")) { ForEach(engines.all) { EngineSwitch(engine: $0, isOn: engines.isPicked($0.id)) } }.here("list")
    }

    private static let failed = say("AI 설정을 불러오지 못했어요.")
    private static let roles = [Engines.Role.work, .talk, .plan]

    #if os(iOS)
    private var head: some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: 3) {
                Text(say("계정")).type(.value, .semibold).foregroundStyle(Tone.strong)
                Text(say("플롭이 일할 때 쓰는 계정이에요.")).type(.sub).foregroundStyle(Tone.faint)
            }
            Spacer(minLength: Space.medium)
            GlassButton(say("계정 추가"), nil, .main, size: .small) { go(.settings(.ai, at: "/add")) }
        }
        .padding(.top, 6)
    }

    private func roles(_ engines: Engines) -> some View {
        SettingGroup {
            ForEach(Self.roles, id: \.self) { role in
                let first = engines.roles[role]?.first.flatMap { seat in engines.all.first { $0.id == seat.engine } }
                Row(role.name, opens: true, action: { go(.settings(.ai, at: "/role/\(role.rawValue)")) }) { EmptyView() } tail: {
                    if let first {
                        HStack(spacing: 6) {
                            EngineDot(first.ai.dot, side: 8).accessibilityHidden(true)
                            Text(first.name).type(.value).foregroundStyle(Tone.muted)
                        }
                    }
                }
            }
        }
    }
    #endif

    private func choosing(_ engines: Engines) -> some View {
        SettingGroup {
            ValueRow(
                say("고르는 법"), Binding { engines.choosing } set: { plop.set(choosing: $0) },
                [Choice(.best, say("가장 잘할 AI")), Choice(.order, say("정한 순서"))], sub: Taste.isMac ? engines.choosing.about : nil
            )
            .here("roles.choosing")
            if engines.choosing == .best {
                ValueRow(
                    say("한도 아끼기"), Binding { engines.saving } set: { plop.set(saving: $0) },
                    [Choice(.quality, say("끔")), Choice(.balance, say("균형")), Choice(.save, say("많이"))], sub: Taste.isMac ? engines.saving.about : nil
                )
                .here("roles.saving")
            }
            #if os(macOS)
            if let fault = engines.fault { SettingHint(fault, .warn).padding(.horizontal, Space.row).padding(.bottom, Space.small) }
            #endif
        }
    }

    @ViewBuilder private func more(_ engines: Engines) -> some View {
        SettingGroup {
            Row(say("모델과 점검"), opens: true, action: { go(.settings(.ai, at: "/engines")) })
            Row(say("AI 새로 찾기"), action: {
                plop.findAIs()
                Task { await plop.refreshAccounts() }
            })
            .here("list.find")
        }
        if let found = plop.settings.otherAIs.value, !found.isEmpty { OtherAIs(all: found) }
        if plop.settings.depth == .pro { AddAddress() }
    }
}

nonisolated extension Engines.Role {
    var name: String {
        switch self {
        case .work: say("일하기")
        case .talk: say("답하기")
        case .plan: say("나누기")
        }
    }

    /// 이 역할을 고치는 자리. Mac 은 첫 쪽에 모두 있고, 아이폰은 한 겹 아래다.
    var at: String { Taste.isMac ? "role.\(rawValue)" : "/role/\(rawValue)" }
}

private extension Engines.Choosing {
    var about: String {
        switch self {
        case .best: say("요청마다 가장 알맞은 AI 를 plop 이 골라요.")
        case .order: say("일마다 정해 둔 순서대로 맡아요. 앞 AI 를 쓸 수 없으면 다음 AI 가 맡아요.")
        }
    }
}

private extension Engines.Saving {
    var about: String {
        switch self {
        case .quality: say("한도를 아끼지 않아요")
        case .balance: say("한도가 거의 차면 가벼운 일부터 다른 AI 로 넘겨요")
        case .save: say("한도를 절반쯤 쓰면 가벼운 일부터 다른 AI 로 넘겨요")
        }
    }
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
            return Family(engine: engine, ids: ids, isOn: ids.contains(where: engines.isPicked))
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

private extension Engines {
    /// 어느 역할에든 앉아 있나.
    func isPicked(_ engine: String) -> Bool { roles.values.joined().contains { $0.engine == engine } }
}

/// 켜고 끄는 줄. 이어지지 않았으면 이을 단추. 덧붙인 계정과 못 쓰는 로컬 모델도 한 줄씩이다.
private struct EngineSwitch: View {
    let engine: PlopData.Engine
    let isOn: Bool
    @Environment(Plop.self) private var plop
    /// 방금 이 기기에서 눌러 컴퓨터에 창이 열렸다.
    @State private var isPressed = false

    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: pick(14, 10)) {
                    EngineDot(engine.ai.dot, side: pick(7, 8)).accessibilityHidden(true)
                    Text(engine.name).type(.row, pick(.medium, .regular)).foregroundStyle(isReady || Taste.isMac ? Tone.text : Tone.faint)
                }
                .opacity(isReady || !Taste.isMac ? 1 : 0.45)
                if let line { Text(line).type(.sub).foregroundStyle(Tone.faint).lineLimit(1).padding(.leading, pick(21, 18)) }
            }
            Spacer(minLength: 8)
            control
        }
        .padding(.horizontal, Space.row)
        .frame(minHeight: line == nil ? pick(41, 44) : pick(56, 60))
        .accessibilityElement(children: .contain)
    }

    /// 로그인이 풀린 것도 Mac 에서는 켜고 끌 수 있다. 로그인은 바로 아래 계정의 줄에서 한다.
    private var isReady: Bool { engine.link == .ready || Taste.isMac && engine.isUsable }

    private var line: String? {
        if engine.isBusy, isPressed, !Taste.isMac { return say("Mac 에서 창이 열려요") }
        if let until = engine.restsUntil { return say("사용량을 다 썼어요 · \(Moment.next(until))") }
        return engine.link == .ready ? engine.whyOff : nil
    }

    @ViewBuilder private var control: some View {
        if engine.isBusy {
            PlopDesign.Mark.running
        } else if isReady {
            Knob(say("\(engine.name) 쓰기"), Binding { isOn } set: { plop.set(engines: [engine.id], on: $0) })
        } else if let fix = engine.fix, let label = engine.fixLabel {
            GlassButton(label, size: .small) {
                isPressed = true
                plop.connect(engine: engine.id, fix)
            }
        } else {
            Text(say("연결 안 됨")).type(.sub).foregroundStyle(pick(Tone.faint, Tone.trace))
        }
    }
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
            SectionHead(say("주소로 붙이기")).padding(.horizontal, Space.row)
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
            Hint(say("OpenAI 와 같은 방식으로 답하는 AI 면 붙일 수 있어요.")).padding(.horizontal, Space.row)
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
            SettingItem(.ai, at: "list", say("쓸 AI"), say("클로드 코덱스 제미나이 챗GPT 연결 로그인 켜기 끄기 모델 엔진 Codex Claude Gemini Google 계정")),
            SettingItem(.ai, at: "/add", say("계정 추가"), say("여러 계정 로그인 구독 API 키 구글")),
            SettingItem(.ai, at: "roles.choosing", say("고르는 법"), say("알아서 가장 잘할 AI 정한 순서")),
            SettingItem(.ai, at: "roles.saving", say("한도 아끼기"), say("사용량 절약 균형")),
            SettingItem(.ai, at: Engines.Role.work.at, say("일하기"), say("역할 분배 순서 차례 누가 맡기 모델 노력")),
            SettingItem(.ai, at: Engines.Role.talk.at, say("답하기"), say("역할 분배 순서 차례 누가 맡기 모델 노력")),
            SettingItem(.ai, at: Engines.Role.plan.at, say("나누기"), say("역할 분배 순서 차례 누가 맡기 모델 노력")),
            SettingItem(.ai, at: "/engines", say("모델과 점검"), say("모델 이름 더하기 안 될 때 살펴보기")),
            SettingItem(.ai, at: "list.find", say("AI 새로 찾기"), say("설치 자동 찾기 로컬 내 컴퓨터 AI")),
        ]
    }
}

#Preview { SettingView(.ai).furnished(by: .sample) }
