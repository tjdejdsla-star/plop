import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 이 컴퓨터의 프로그램과 바깥 서비스. 잇기와 도구, 네트워크는 한 겹 아래에 있다.
struct ToolsPage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        switch at {
        case let at? where at.hasPrefix("/links"): SettingPage(say("연결")) { LinkPart() }
        case let at? where at.hasPrefix("/tools"): SettingPage(say("도구")) { ToolPart() }
        case "/net"?: SettingPage(say("네트워크")) { NetPart() }
        case let at? where at.hasPrefix("/service/"): ServicePage(id: String(at.dropFirst(9)))
        default: ToolsHome()
        }
    }
}

private struct ToolsHome: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        #if os(macOS)
        LinksOnMac { doors }.task { await plop.gear.connectors.watch() }.onAppear { plop.gear.connectors.expire() }
        #else
        home
        #endif
    }

    private var doors: some View {
        SettingGroup(icons: true) {
            Door(say("바깥 서비스 연결"), .link, .settings(.tools, at: "/links"))
            Door(say("도구"), .puzzle, .settings(.tools, at: "/tools"))
            Door(say("네트워크"), .site, .settings(.tools, at: "/net"))
        }
    }

    #if !os(macOS)
    @ViewBuilder private var home: some View {
        let services = plop.gear.services.value.map { $0.filter { $0.id != StoragePage.tidy } }
        let isMissed = services == nil && plop.gear.services.fault != nil
        SettingPage(Place.Setting.tools.title, lead: isMissed ? nil : services == nil ? say("불러오는 중이에요.") : services == [] ? say("등록된 프로그램이 없어요.") : nil) {
            if isMissed { MissedRow(words: say("서비스 목록을 불러오지 못했어요."), isBusy: plop.gear.services.isLoading) { plop.gear.services.refresh() } }
            ServiceGroup(all: services ?? [])
            if let all = plop.gear.connectors.value, !all.isEmpty {
                SettingGroup(say("연결"), icons: true) {
                    ForEach(all) { one in
                        Row(one.name, Self.icon(one.id), note: Self.word(one.state), action: { go(.settings(.tools, at: "/links")) })
                    }
                }
            }
            SettingFold { doors }
        }
        .task { await plop.gear.services.watch() }
        .task { await plop.gear.connectors.watch() }
        .onAppear {
            plop.gear.services.expire()
            plop.gear.connectors.expire()
        }
    }

    private static func icon(_ id: String) -> Icon {
        let id = id.lowercased()
        return id.contains("cal") ? .calendar : id.contains("mail") ? .mail : id.contains("drive") ? .disk : id.contains("photo") ? .photo : .link
    }

    private static func word(_ state: Connector.State) -> String {
        switch state {
        case .on: say("연결됨")
        case .paused: say("꺼 둠")
        case .off, .unknown: say("연결 안 됨")
        }
    }
    #endif
}

// MARK: - 도구

private struct ToolPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var draft: ToolDraft?

    var body: some View {
        GearLoaded(plop.gear.tools) { page in
            servers(page)
            group(say("할 줄 아는 일"), page.tools.filter { $0.kind == .skill && $0.state != .absent }, hint: say("맞는 일을 할 때만 AI 가 꺼내 읽어요"))
            group(say("더한 언어"), page.tools.filter { $0.kind == .language && $0.isMine })
            ToolAdder { draft = $0 }
            if let draft { ToolDraftCard(draft: draft) { self.draft = nil }.id(draft.id) }
            ForEach(page.waiting.filter { $0 != draft?.id }, id: \.self) { WaitingDraft(id: $0) }
            shelf(page.tools.filter { $0.kind == .skill && $0.state == .absent })
            SettingGroup {
                Row(say("내 기능"), sub: say("말로 만들어 붙인 기능은 자동화에 있어요"), opens: true, action: { go(.auto(.addons)) })
            }
            if plop.settings.depth == .pro { PickGroup() }
        }
    }

    private func servers(_ page: ToolPage) -> some View {
        let all = page.tools.filter { $0.kind == .server }
        return SettingGroup(say("이어 둔 도구"), hint: page.fault ?? (all.isEmpty ? say("AI 가 다른 서비스를 직접 쓰게 하는 도구(MCP)예요") : nil)) {
            if all.isEmpty { Row(say("아직 없어요")) }
            ForEach(all) { ToolLine(tool: $0) { draft = $0 } }
        } tail: {
            if page.isLooking { PlopDesign.Mark.running } else { GlassButton(say("다시 확인"), .retry, size: .small) { plop.lookTools() } }
        }
        .here("tools.servers")
        // 도구마다 켜 보느라 몇 초 걸린다. 끝났다는 소식이 따로 오지 않는다
        .task(id: page.isLooking) {
            while page.isLooking, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(2))
                await plop.gear.tools.reload()
            }
        }
    }

    @ViewBuilder private func group(_ title: String, _ all: [Tool], hint: String? = nil) -> some View {
        if !all.isEmpty { SettingGroup(title, hint: hint) { ForEach(all) { ToolLine(tool: $0) { draft = $0 } } } }
    }

    @ViewBuilder private func shelf(_ all: [Tool]) -> some View {
        if !all.isEmpty {
            SettingGroup(say("받아 쓸 수 있는 것"), hint: say("받으면 무엇을 하는지 살펴본 뒤 붙일지 물어봐요")) {
                ForEach(all) { tool in
                    LongRow(tool.about ?? tool.name, tool.about == nil ? nil : tool.name) {
                        GlassButton(say("받기"), size: .small) { plop.fetch(tool: tool) }.accessibilityLabel(say("\(tool.name) 받기"))
                    }
                }
            }
            .here("tools.shelf")
        }
    }
}

private struct ToolLine: View {
    let tool: Tool
    let renewed: (ToolDraft) -> Void
    @State private var log: [String]?
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open

    var body: some View {
        VStack(spacing: 0) {
            LongRow(tool.name, line) {
                HStack(spacing: Space.tight) {
                    if tool.state == .signIn, let door = tool.door { GlassButton(say("다시 로그인"), size: .small) { open(door) } }
                    if tool.hasNew { GlassButton(say("새 판"), size: .small, action: renew) }
                    if tool.canSwitch { Knob(say("\(tool.name) 쓰기"), Binding { tool.isOn } set: { plop.set(tool: tool, on: $0) }) }
                    if !more.isEmpty { RowMenu(say("\(tool.name) 더 보기")) { more } }
                }
            }
            if let log {
                VStack(alignment: .leading, spacing: Space.tight) {
                    if log.isEmpty { Text(say("남은 기록이 없어요")).type(.sub).foregroundStyle(Tone.faint) }
                    ForEach(Array(log.enumerated()), id: \.offset) { Text($1).type(.sub).foregroundStyle(Tone.muted).textSelection(.enabled) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Space.row)
                .padding(.bottom, Space.medium)
            }
        }
    }

    private var line: String? {
        switch tool.state {
        case .signIn: say("로그인이 풀렸어요")
        case .unknown: tool.fault ?? say("도는지 아직 확인하지 못했어요")
        case .ready, .absent: tool.fault ?? tool.about
        }
    }

    private var more: [[MenuItem]] {
        let see = MenuItem(log == nil ? say("기록 보기") : say("기록 접기"), .text) {
            if log != nil { return log = nil }
            Task { log = await plop.log(of: tool) }
        }
        return [tool.kind == .server ? [see] : [], tool.canDelete ? [MenuItem(say("지우기"), .trash) { plop.delete(tool: tool) }] : []].filter { !$0.isEmpty }
    }

    private func renew() { Task { if let new = await plop.renew(tool: tool) { renewed(new) } } }
}

/// Claude 가 어느 도구를 늘 들고 시작하나. 도구가 많을수록 토큰을 더 쓴다.
private struct PickGroup: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        if let all = plop.gear.picks.value, !all.isEmpty {
            SettingGroup(say("Claude 가 들고 시작할 도구"), hint: say("늘 들고 있으면 토큰을 더 써요")) {
                ForEach(all) { pick in
                    ValueRow(
                        pick.name, Binding { pick.use } set: { plop.pick(tool: pick.name, $0) },
                        [Choice(.auto, say("필요할 때만")), Choice(.always, say("늘")), Choice(.never, say("쓰지 않기"))],
                        sub: pick.isOff ? say("위에서 꺼 두었어요") : nil)
                }
            }
        }
        Color.clear.frame(height: 0).task { await plop.gear.picks.watch() }.accessibilityHidden(true)
    }
}

// MARK: - 네트워크

/// 학교나 회사 망에서 밖으로 나갈 때 거치는 곳.
private struct NetPart: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        GearLoaded(plop.gear.netGate) { gate in
            SettingGroup(say("프록시"), hint: say("집이나 휴대폰 인터넷이면 그대로 두면 돼요. 학교나 회사에서 인터넷이 막힐 때만 전산 담당이 알려 준 주소를 적어요.")) {
                Row(say("지금 나가는 길"), note: nil) {} tail: {
                    Text(gate.using ?? say("바로 나가요")).type(.sub).foregroundStyle(Tone.faint)
                }
                if let own = gate.own {
                    Row(say("적어 둔 주소"), sub: own) {} tail: {
                        GlassButton(say("지우기"), size: .small) { Task { _ = await plop.set(netGate: nil) } }
                    }
                } else if gate.system != nil {
                    Row(say("macOS 의 설정을 따르고 있어요"))
                }
                NetField()
            }
            .here("net.proxy")
        }
    }
}

private struct NetField: View {
    @State private var problem: String?
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            AddLine("http://proxy.example.com:8080", yes: say("저장"), trying: { text in
                problem = await plop.set(netGate: text)
                return problem == nil
            })
            if let problem { Hint(problem, .info).padding(.horizontal, Space.row).padding(.bottom, Space.medium) }
        }
    }
}

nonisolated extension SettingItem {
    static var tools: [SettingItem] {
        [
            SettingItem(isMac ? .mac : .tools, at: "services", say("서비스"), say("서버 켜기 끄기 지켜보기 프로그램")),
            SettingItem(.tools, at: "/links", say("바깥 서비스 연결"), say("구글 캘린더 메일 지메일 드라이브 노션 지라 피그마 커넥터 깃허브 텔레그램 슬랙 메신저 봇")),
            SettingItem(.tools, at: "/tools", say("도구"), say("MCP 서버 플러그인 스킬 꾸러미 붙이기 주소 받기 언어")),
            SettingItem(.tools, at: "/net", say("프록시"), say("학교 회사 망 인터넷 네트워크 방화벽")),
        ]
    }
}
