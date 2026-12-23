#if os(iOS)
import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 이 폰에 이어 둔 컴퓨터들과, 안 이어질 때 어디가 막혔는지.
struct MyComputers: View {
    @Environment(Links.self) private var links: Links?
    @Environment(\.go) private var go

    var body: some View {
        if let links {
            VStack(alignment: .leading, spacing: Space.small) {
                PairedList(links: links, inset: Space.card)
                HStack {
                    Spacer(minLength: 0)
                    GlassButton(say("다른 컴퓨터 잇기"), .plus, size: .small) { go(.pair) }
                }
            }
            if let computer = links.computers.all.first(where: { $0.id == links.computers.chosen }) {
                Naming(computer: computer, links: links).id(computer.id)
                Checks(links: links)
            }
        }
    }
}

/// 이 폰에서 부르는 이름. 컴퓨터의 이름은 그대로 둔다.
private struct Naming: View {
    let computer: PlopStore.Computer
    let links: Links
    @State private var name: String

    init(computer: PlopStore.Computer, links: Links) {
        self.computer = computer
        self.links = links
        _name = State(initialValue: computer.name)
    }

    var body: some View {
        SettingGroup(say("이 폰에서 부르는 이름")) {
            HStack(spacing: Space.small) {
                Field($name, computer.name, done: save)
                GlassButton(say("바꾸기"), size: .small, action: save).disabled(said.isEmpty || said == computer.name)
            }
            .padding(.horizontal, Space.card)
            .padding(.vertical, Space.medium)
        }
    }

    private var said: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
    private func save() { if !said.isEmpty { links.computers.rename(computer.id, said) } }
}

/// 폰에서 컴퓨터까지의 길을 셋으로 나눠 어디가 막혔는지 보인다.
private struct Checks: View {
    let links: Links

    var body: some View {
        SettingGroup(say("연결 점검"), hint: trouble?.say) {
            CheckLine(say("이 폰의 인터넷"), internet == .bad ? say("끊겨 있어요") : nil, internet)
            CheckLine(say("중계 서버"), isNear ? say("같은 Wi-Fi 라 거치지 않아요") : nil, relay)
            CheckLine(say("컴퓨터의 plop"), links.state.line, computer)
        } tail: {
            GlassButton(say("다시 잇기"), .retry, size: .small) { links.retry() }
        }
        .here("mine.check")
    }

    private var trouble: Trouble? { if case .apart(let trouble) = links.state { trouble } else { nil } }
    private var isOn: Bool { if case .connected = links.state { true } else { false } }
    private var isNear: Bool { links.state == .connected(.wifi) || links.state == .connected(.tailscale) }

    private var internet: CheckLine.State { trouble == .phoneOffline ? .bad : isOn || trouble != nil ? .good : .unknown }
    private var relay: CheckLine.State {
        switch trouble {
        case .relayDown, .clock: .bad
        case .phoneOffline: .unknown
        case nil: isOn ? .good : .unknown
        default: .good
        }
    }
    private var computer: CheckLine.State {
        switch trouble {
        case nil: isOn ? .good : .unknown
        case .phoneOffline, .relayDown, .clock: .unknown
        default: .bad
        }
    }
}
#endif
