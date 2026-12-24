import PlopData
import PlopDesign
import PlopLink
import PlopStore
import SwiftUI

/// 이어 둔 기기들. 컴퓨터에서는 폰을, 폰에서는 컴퓨터를 먼저 보인다.
struct PhonesPage: View {
    enum Part: String { case mine, phones, computers }

    var body: some View {
        SettingParts(say("기기"), parts) { part in
            switch part {
            case .mine:
                #if os(iOS)
                MyComputers()
                #endif
            case .phones: PhonesPart()
            case .computers: PeersPart()
            }
        }
    }

    private var parts: [Choice<Part>] {
        #if os(iOS)
        [Choice(.mine, say("내 컴퓨터")), Choice(.phones, say("이어진 기기")), Choice(.computers, say("다른 컴퓨터"))]
        #else
        [Choice(.phones, say("폰과 태블릿")), Choice(.computers, say("다른 컴퓨터"))]
        #endif
    }
}

// MARK: - 이 컴퓨터에 이은 폰

private struct PhonesPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var isPairing = false

    /// 폰이 이어지는 자리는 컴퓨터 앞에서만 고친다. 폰에서는 목록과 끊기만.
    private var isHere: Bool {
        #if os(macOS)
        true
        #else
        false
        #endif
    }

    var body: some View {
        GearLoaded(isHere ? plop.settings.phones : plop.gear.devices) { link in
            if isHere, isPairing || link.phones.isEmpty {
                VStack(spacing: Space.medium) {
                    PairCode().padding(.vertical, Space.large)
                    if !link.phones.isEmpty { GlassButton(say("닫기"), size: .small) { isPairing = false }.keyboardShortcut(.cancelAction) }
                }
            }
            if !link.phones.isEmpty {
                SettingGroup(say("이어진 기기"), hint: isHere ? nil : say("새 기기는 컴퓨터의 plop 에서 이어요")) {
                    ForEach(link.phones) { PhoneLine(phone: $0, isHere: isHere) }
                } tail: {
                    if isHere, !isPairing { GlassButton(say("폰 잇기"), .plus, size: .small) { isPairing = true } }
                }
                .here("phones.list")
            }
            if isHere { road(link) }
            SettingGroup {
                Row(say("알림"), sub: say("무엇을 언제 폰으로 알릴지 정해요"), opens: true, action: { go(.settings(.notice)) })
                if isHere, link.phones.contains(where: \.hasNotice) {
                    Row(say("시험 알림 보내기"), action: { plop.testPush() })
                }
            }
        }
    }

    @ViewBuilder private func road(_ link: Phones) -> some View {
        SettingGroup(say("이어지는 길"), hint: say("오가는 내용은 폰과 이 컴퓨터만 풀 수 있게 잠가서 보내요.")) {
            LongRow(say("집 밖에서도 잇기"), say("같은 Wi-Fi 가 아닐 때 중계 서버를 거쳐요")) {
                Knob(say("집 밖에서도 잇기"), Binding { link.relay != .off } set: { plop.relay($0) })
            }
            if let isOn = link.takesFamily {
                LongRow(say("내 아이폰은 저절로 잇기"), say("같은 Apple 계정의 아이폰에 plop 을 깔고 열면 QR 없이 이어져요. 기기를 끊으면 함께 꺼져요")) {
                    Knob(say("내 아이폰은 저절로 잇기"), Binding { isOn } set: { plop.family($0) })
                }
            }
            CheckLine(say("같은 Wi-Fi"), link.isNearOn ? say("바로 이어져요") : say("지금은 바로 이을 수 없어요"), link.isNearOn ? .good : .bad)
            switch link.relay {
            case .off: EmptyView()
            case .on: CheckLine(say("중계 서버"), link.relayLine ?? say("닿아요"), .good)
            case .broken(let why): CheckLine(say("중계 서버"), why ?? link.relayLine ?? say("닿지 않아요"), .bad)
            }
        } tail: {
            GlassButton(say("다시 확인"), .retry, size: .small) { plop.settings.phones.refresh() }
        }
        .here("phones.road")
    }
}

private struct PhoneLine: View {
    let phone: Phones.Phone
    let isHere: Bool
    @State private var isAsking = false
    @Environment(Plop.self) private var plop

    var body: some View {
        LongRow(phone.isMe ? say("\(phone.name) (이 기기)") : phone.name, line) {
            if !phone.isMe { GlassButton(say("끊기"), size: .small) { isAsking = true }.accessibilityLabel(say("\(phone.name) 끊기")) }
        }
        .confirm($isAsking, say("다시 쓰려면 QR 로 새로 이어야 해요"), yes: say("끊기")) {
            if isHere { plop.forget(phone: phone.id) } else { plop.forget(device: phone.id) }
        }
    }

    private var line: String {
        let way: String? = phone.ways.contains(.near) ? say("같은 Wi-Fi 로 이어짐") : phone.ways.contains(.far) ? say("인터넷으로 이어짐") : nil
        let seen = way ?? phone.seen.map { say("\(Moment.ago($0)) 이어짐") }
        return [seen, phone.hasNotice ? say("알림 받음") : say("알림 안 받음")].compactMap(\.self).joined(separator: " · ")
    }
}

// MARK: - 다른 컴퓨터의 plop

private struct PeersPart: View {
    @State private var problem: String?
    @Environment(Plop.self) private var plop

    var body: some View {
        GearLoaded(plop.gear.peers) { all in
            if !all.isEmpty {
                SettingGroup(say("붙여 둔 컴퓨터"), hint: say("그 컴퓨터의 내 차례와 새 결과가 여기에도 보여요")) {
                    ForEach(all) { PeerLine(peer: $0) }
                }
                .here("computers.list")
                items
            }
            SettingGroup(say("컴퓨터 붙이기"), hint: say("붙일 컴퓨터의 plop 에서 설정, 기기, 폰 잇기를 열고 ‘주소 복사’를 눌러 여기에 붙여 넣어요.")) {
                VStack(alignment: .leading, spacing: 0) {
                    AddLine(say("복사한 주소"), yes: say("붙이기"), trying: { code in
                        problem = await plop.add(peer: code)
                        return problem == nil
                    })
                    if let problem { Hint(problem, .info).padding(.horizontal, Space.card).padding(.bottom, Space.medium) }
                }
            }
            .here("computers.add")
        }
    }

    @ViewBuilder private var items: some View {
        let all = plop.work.afar.value ?? []
        if !all.isEmpty {
            SettingGroup(say("그 컴퓨터의 소식")) {
                ForEach(all) { item in
                    Row(item.title, sub: "\(item.mac) · \(item.phase.name)")
                }
            }
        }
        Color.clear.frame(height: 0).task { await plop.work.afar.watch() }.accessibilityHidden(true)
    }
}

private struct PeerLine: View {
    let peer: Peer
    @Environment(Plop.self) private var plop

    var body: some View {
        LongRow(peer.name, line) {
            GlassButton(say("떼기"), size: .small) { plop.forget(peer: peer.name) }.accessibilityLabel(say("\(peer.name) 떼기"))
        }
    }

    private var line: String {
        guard peer.isOnline else { return peer.fault ?? say("닿지 않아요") }
        let parts = [peer.running > 0 ? say("하는 중 \(peer.running)") : nil, peer.turns > 0 ? say("내 차례 \(peer.turns)") : nil].compactMap(\.self)
        return parts.isEmpty ? say("쉬는 중") : parts.joined(separator: " · ")
    }
}

nonisolated extension SettingItem {
    static var phones: [SettingItem] {
        #if os(iOS)
        let own = [SettingItem(.phones, at: "mine.check", say("연결 점검"), say("안 이어져요 끊김 와이파이 인터넷 중계"))]
        #else
        let own = [SettingItem(.phones, at: "phones.road", say("집 밖에서도 잇기"), say("중계 바깥 인터넷 와이파이 연결 상태 저절로 자동 연결 iCloud 키체인"))]
        #endif
        return own + [
            SettingItem(.phones, at: "phones.list", say("이어진 기기"), say("아이폰 아이패드 폰 QR 짝짓기 끊기")),
            SettingItem(.phones, at: "computers.add", say("다른 컴퓨터 붙이기"), say("윈도우 PC 맥 여러 대 두 대")),
        ]
    }
}
