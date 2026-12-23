import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 바깥 서비스와의 연결. 로그인은 사람이 그 서비스의 화면에서 하고, plop 은 이어졌는지만 본다.
struct LinkPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        GearLoaded(plop.gear.connectors) { all in
            SettingGroup(say("바깥 서비스"), hint: say("로그인은 그 서비스의 화면에서 해요. plop 은 비밀번호를 받지 않아요.")) {
                ForEach(all) { ConnectorLine(connector: $0) }
                CodeHostLine()
                ForEach(Self.more, id: \.id) { JoinLine(id: $0.id, name: $0.name, about: $0.about) }
            } tail: {
                GlassButton(say("다시 확인"), .retry, size: .small) { plop.lookConnectors() }
            }
            .here("links")
        }
        #if os(macOS)
        GoogleGroup()
        #endif
        ChatGroup()
        SettingGroup {
            Row(say("다른 앱에서 보내는 신호"), sub: say("다른 앱이 부르면 일을 시작해요"), opens: true, action: { go(.auto(.signals)) })
        }
    }

    private struct Other: Sendable { let id, name, about: String }
    /// 이을 줄 아는 나머지 서비스. 본체의 이름을 그대로 쓴다.
    private static var more: [Other] {
        [
            Other(id: "notion", name: "Notion", about: say("문서를 찾고 적어요")),
            Other(id: "linear", name: "Linear", about: say("이슈를 보고 고쳐요")),
            Other(id: "atlassian", name: "Jira · Confluence", about: say("이슈와 문서를 봐요")),
            Other(id: "figma", name: "Figma", about: say("디자인을 읽어요")),
        ]
    }
}

private struct ConnectorLine: View {
    let connector: Connector
    @Environment(Plop.self) private var plop

    var body: some View {
        switch connector.state {
        case .on, .paused:
            LongRow(connector.name, line) {
                Knob(say("\(connector.name) 쓰기"), Binding { connector.state == .on } set: { plop.set(connector: connector, on: $0) })
            }
        case .off: JoinLine(id: connector.id, name: connector.name, about: say("아직 이어지지 않았어요"))
        case .unknown: JoinLine(id: connector.id, name: connector.name, about: say("이어졌는지 아직 확인하지 못했어요"))
        }
    }

    private var line: String? {
        if connector.state == .paused { return say("꺼 두었어요") }
        return connector.can.isEmpty ? nil : connector.can.joined(separator: " · ")
    }
}

/// 잇기를 누르면 그 자리에서 무엇을 해야 하는지 보이고, 여는 단추를 준다.
private struct JoinLine: View {
    let id: String
    let name: String
    let about: String?
    @State private var joining: Joining?
    @State private var isBusy = false
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            LongRow(name, joining?.isReady == true ? say("이어졌어요") : about) {
                if isBusy {
                    PlopDesign.Mark.running
                } else if joining == nil {
                    GlassButton(say("잇기"), size: .small, action: join).accessibilityLabel(say("\(name) 잇기"))
                }
            }
            if let joining, !joining.isReady { steps(joining) }
        }
    }

    private func steps(_ joining: Joining) -> some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Hint(say("열린 화면에서 \(name) 연결을 누르고, 돌아와서 다시 확인을 눌러 주세요."))
            HStack(spacing: Space.small) {
                Spacer(minLength: 0)
                GlassButton(say("그만두기"), size: .small) {
                    plop.leave(service: id)
                    self.joining = nil
                }
                GlassButton(say("다시 확인"), size: .small, action: join)
                if let url = joining.url { GlassButton(say("연결하러 가기"), nil, .main, size: .small) { open(url) } }
            }
            .disabled(isBusy)
        }
        .padding(.horizontal, Space.card)
        .padding(.bottom, Space.medium)
    }

    private func join() {
        isBusy = true
        Task {
            if let new = await plop.join(service: id) { joining = new }
            if joining?.isReady == true { plop.lookConnectors() }
            isBusy = false
        }
    }
}

/// GitHub 는 이 컴퓨터의 gh 로그인을 그대로 쓴다.
private struct CodeHostLine: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        if let host = plop.settings.gitHub {
            LongRow("GitHub", host.state == .ready ? host.user ?? say("이어졌어요") : host.line ?? say("아직 이어지지 않았어요")) {
                if host.state == .ready { Text(say("이어짐")).type(.sub).foregroundStyle(Tone.faint) }
            }
        }
    }
}

// MARK: - 메신저

private struct ChatGroup: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("메신저"), hint: say("메신저에서 말을 걸면 plop 이 받고, 내 차례와 결과를 거기로도 알려요. 허용은 plop 에서만 할 수 있어요.")) {
            if let bot = plop.gear.telegram.value { ChatLine(.telegram, "Telegram", bot) }
            if let bot = plop.gear.slack.value { ChatLine(.slack, "Slack", bot) }
        }
        .here("links.chat")
        .task { await plop.gear.telegram.watch() }
        .task { await plop.gear.slack.watch() }
        .onAppear {
            plop.gear.telegram.expire()
            plop.gear.slack.expire()
        }
    }
}

private struct ChatLine: View {
    let kind: API.Messenger
    let name: String
    let bot: Bot
    @State private var isOpen = false
    @Environment(Plop.self) private var plop

    init(_ kind: API.Messenger, _ name: String, _ bot: Bot) { (self.kind, self.name, self.bot) = (kind, name, bot) }

    var body: some View {
        VStack(spacing: 0) {
            LongRow(name, line) {
                switch bot.state {
                case .linked: Knob(say("\(name) 쓰기"), Binding { bot.isOn } set: { plop.set(messenger: kind, on: $0) })
                case .waiting: PlopDesign.Mark.running
                case .none: GlassButton(isOpen ? say("접기") : say("잇기"), size: .small) { isOpen.toggle() }.accessibilityLabel(say("\(name) 잇기"))
                }
            }
            if isOpen, bot.state == .none { if kind == .telegram { TelegramForm(bot: bot) } else { SlackForm { isOpen = false } } }
        }
        // 봇에게 말을 건 것을 본체가 언제 알지 모른다. 보고 있는 동안만 묻는다
        .task(id: bot.state) {
            guard kind == .telegram else { return }
            while bot.state == .waiting, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(3))
                await plop.gear.telegram.reload()
            }
        }
    }

    private var line: String {
        switch bot.state {
        case .none: say("이어 두지 않았어요")
        case .waiting: say("\(bot.name.map { "@\($0)" } ?? name) 에게 아무 말이나 보내 주세요. 그 사람의 말만 받아요.")
        case .linked: bot.fault ?? (bot.isOn ? bot.name.map { "@\($0)" } ?? say("이어졌어요") : say("꺼 두었어요"))
        }
    }
}

private struct TelegramForm: View {
    let bot: Bot
    @State private var key = ""
    @State private var problem: String?
    @Environment(Plop.self) private var plop

    var body: some View {
        FormCard(problem, yes: say("잇기"), isReady: !key.isEmpty) {
            problem = await plop.telegram(key: key.trimmingCharacters(in: .whitespacesAndNewlines))
            if problem == nil { key = "" }
        } fields: {
            if !bot.steps.isEmpty { StepLines(steps: bot.steps) }
            Field($key, say("봇 키 붙여 넣기"), .key, secret: true)
        }
        .onDisappear { key = "" }
    }
}

private struct SlackForm: View {
    let done: () -> Void
    @State private var key = ""
    @State private var person = ""
    @State private var room = ""
    @State private var problem: String?
    @Environment(Plop.self) private var plop

    var body: some View {
        FormCard(problem, yes: say("잇기"), isReady: !key.isEmpty) {
            problem = await plop.slack(key: Self.tidy(key), person: Self.tidy(person), room: Self.tidy(room))
            if problem == nil {
                key = ""
                done()
            }
        } fields: {
            Hint(say("Slack 에서 만든 봇의 키가 있어야 해요. 받을 사람을 적어야 켤 수 있어요."))
            Field($key, say("봇 키 (xoxb-)"), .key, secret: true)
            Field($person, say("받을 사람의 아이디 (U로 시작)"))
            Field($room, say("함께 볼 채널의 아이디 (C로 시작, 없어도 돼요)"))
        }
        .onDisappear { key = "" }
    }

    private static func tidy(_ text: String) -> String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
}
