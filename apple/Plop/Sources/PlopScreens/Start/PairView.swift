import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 폰과 컴퓨터를 잇는 자리. 폰에서는 QR 을 읽고, 컴퓨터에서는 QR 을 보인다.
public struct PairView: View {
    public init() {}

    public var body: some View {
        #if os(iOS)
        PairOnPhone()
        #else
        Leaf(say("기기 잇기")) {
            Column(width: Extent.reading) { PairCode().padding(.top, Space.wide) }
        }
        #endif
    }
}

#if os(iOS)
/// 앱 안에서 연 잇기: 이어 둔 컴퓨터가 먼저, 새로 잇는 것은 아래 단추로.
private struct PairOnPhone: View {
    @Environment(Pairer.self) private var pairer: Pairer?
    @State private var isAdding = false

    var body: some View {
        Leaf(say("컴퓨터 잇기")) {
            if let pairer {
                if pairer.step == .find, !isAdding, !pairer.links.computers.all.isEmpty {
                    Column(width: Extent.reading) { PairedList(links: pairer.links) }
                        .bottomBar {
                            GlassButton(say("다른 컴퓨터 잇기"), .plus, .main, size: .big, wide: true) { isAdding = true }
                                .padding(.horizontal, Space.wide)
                                .padding(.vertical, Space.medium)
                        }
                } else {
                    PairFlow(pairer: pairer)
                }
            }
        }
        .task { await pairer?.seek() }
        .onChange(of: pairer?.joined) { isAdding = false }
        .onDisappear { pairer?.rest() }
    }
}

/// 이어 둔 컴퓨터. 누르면 그 컴퓨터를 본다.
struct PairedList: View {
    let links: Links
    /// 제목을 카드 안의 글과 맞춘다(설정).
    var inset: CGFloat = 0
    @State private var leaving: String?
    @State private var isAsking = false
    @State private var problem: String?

    var body: some View {
        SectionHead(say("이어 둔 컴퓨터")).padding(.leading, inset)
        Rows(icons: true) {
            ForEach(links.computers.all) { row($0) }
        }
        if let problem { Hint(problem, .info) }
    }

    private func row(_ computer: PlopStore.Computer) -> some View {
        let isShown = computer.id == links.computers.chosen
        // 하나뿐이면 고른 것을 가릴 일이 없다
        let isAlone = links.computers.all.count < 2
        let isChosen = isShown && !isAlone
        return Row(computer.name, sub: isShown ? links.state.line : nil, chosen: isChosen, action: isAlone ? nil : { links.computers.choose(computer.id) }) {
            RowIcon(.mac, chosen: isChosen)
        } tail: {
            GlassButton(say("끊기"), size: .small) {
                leaving = computer.id
                isAsking = true
            }
        }
        .confirm(
            Binding { isAsking && leaving == computer.id } set: { isAsking = $0 },
            say("이 폰에 남은 이 컴퓨터의 내용도 지워져요"), yes: say("끊기")
        ) { cut(computer.id) }
    }

    private func cut(_ id: String) {
        Task { do { try await links.unpair(id) } catch { problem = Pairer.say(error) } }
    }
}
#endif

nonisolated extension LinkState {
    /// 이어진 모습을 한 줄로.
    var line: String? {
        switch self {
        case .resting: nil
        case .connecting: say("잇는 중")
        case .connected(.wifi): say("같은 Wi-Fi 로 이어졌어요")
        case .connected(.tailscale): say("Tailscale 로 이어졌어요")
        case .connected(.relay): say("인터넷으로 이어졌어요")
        case .apart(let trouble): trouble.short
        }
    }
}

nonisolated extension Trouble {
    /// 막대 하나에 들어가는 까닭.
    var short: String {
        switch self {
        case .computerOff: PlopScreens.say("컴퓨터에 닿지 않아요")
        case .phoneOffline: PlopScreens.say("인터넷이 끊겼어요")
        case .relayDown: PlopScreens.say("중계 서버에 닿지 않아요")
        case .forgotten: PlopScreens.say("컴퓨터에서 연결을 끊었어요")
        case .expired, .stranger: PlopScreens.say("다시 이어야 해요")
        case .full: PlopScreens.say("이을 수 있는 기기가 꽉 찼어요")
        case .clock: PlopScreens.say("폰의 시각이 맞지 않아요")
        case .version: PlopScreens.say("업데이트가 필요해요")
        }
    }
}
