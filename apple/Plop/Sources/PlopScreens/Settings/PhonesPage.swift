import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 이 컴퓨터에 이은 기기와 다른 컴퓨터. 연결 점검과 폰의 연결은 한 겹 아래에 있다.
struct PhonesPage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        #if os(iOS)
        switch at {
        case "/check"?: LinkCheck()
        case "/mine"?: MineLink()
        default: Devices()
        }
        #else
        Devices()
        #endif
    }
}

private struct Devices: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(Place.Setting.phones.title) {
            #if os(iOS)
            SettingGroup {
                Row(say("이 Mac"), sub: plop.reach == .away ? say("닿지 않아요") : nil) { EmptyView() } tail: {
                    Text(plop.gear.machine.value?.name ?? plop.name).type(.sub).foregroundStyle(Tone.faint)
                }
            }
            GearLoaded(plop.gear.devices) { link in PhoneGroup(all: link.phones) }
            #else
            GearLoaded(plop.settings.phones) { link in
                PairGroup(link: link)
                Road(link: link)
            }
            #endif
            PeerGroup()
            SettingFold(holding: ["computers.add"]) {
                SettingGroup { Row(say("알림"), sub: say("무엇을 언제 폰으로 알릴지 정해요"), opens: true, action: { go(.settings(.notice)) }) }
                AddPeer()
            }
        }
        .task { await plop.gear.machine.watch() }
    }
}

// MARK: - 이 컴퓨터에 이은 기기

private struct PhoneGroup: View {
    let all: [Phones.Phone]

    var body: some View {
        if !all.isEmpty {
            SettingGroup(say("연결된 기기"), hint: Taste.isMac ? nil : say("새 기기 연결은 Mac 의 plop 설정 > Mac > 기기에서 해요.")) {
                ForEach(all) { PhoneLine(phone: $0) }
            }
            .here("phones.list")
        }
    }
}

private struct PhoneLine: View {
    let phone: Phones.Phone
    @State private var isAsking = false
    @Environment(Plop.self) private var plop

    var body: some View {
        Row(phone.name, sub: line) { EmptyView() } tail: {
            if !phone.isMe { GlassButton(say("끊기"), size: .small) { isAsking = true }.accessibilityLabel(say("\(phone.name) 끊기")) }
        }
        .confirm($isAsking, say("다시 쓰려면 Mac 에서 QR 로 새로 연결해요."), yes: say("끊기")) {
            #if os(macOS)
            plop.forget(phone: phone.id)
            #else
            plop.forget(device: phone.id)
            #endif
        }
    }

    private var line: String {
        if phone.isMe { return say("이 아이폰") }
        if !phone.ways.isEmpty { return phone.ways.contains(.near) ? say("지금 같은 Wi-Fi") : say("지금 집 밖") }
        guard let seen = phone.seen else { return say("아직 닿지 않았어요") }
        let minutes = Int(Date.now.timeIntervalSince(seen) / 60)
        if minutes < 1 { return say("방금 닿았어요") }
        if minutes < 60 { return say("\(minutes)분 전에 닿았어요") }
        if minutes < 24 * 60 { return say("\(minutes / 60)시간 전에 닿았어요") }
        return say("\(seen.formatted(.dateTime.month(.wide).day()))에 닿았어요")
    }
}

#if os(macOS)
/// 폰을 잇는 QR 과 이어 둔 것들. 잇는 것은 컴퓨터 앞에서만 한다.
private struct PairGroup: View {
    let link: Phones
    @State private var isPairing = false
    @Environment(Plop.self) private var plop

    var body: some View {
        if isPairing || link.phones.isEmpty {
            VStack(spacing: Space.medium) {
                PairCode().padding(.vertical, Space.large)
                if !link.phones.isEmpty { GlassButton(say("닫기"), size: .small) { isPairing = false }.keyboardShortcut(.cancelAction) }
            }
        } else {
            PhoneGroup(all: link.phones)
            SettingGroup {
                Row(say("새 기기 연결"), .plus, action: { isPairing = true })
                if link.phones.contains(where: \.hasNotice) { Row(say("시험 알림 보내기"), .bell, action: { plop.testPush() }) }
            }
        }
    }
}

private struct Road: View {
    let link: Phones
    @Environment(Plop.self) private var plop

    var body: some View {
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
#endif

// MARK: - 다른 컴퓨터의 plop

private struct PeerGroup: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        if let all = plop.gear.peers.value, !all.isEmpty {
            SettingGroup(say("다른 Mac")) { ForEach(all) { PeerLine(peer: $0) } }.here("computers.list")
            let news = plop.work.afar.value ?? []
            if !news.isEmpty {
                SettingGroup(say("그 컴퓨터의 소식")) { ForEach(news) { Row($0.title, sub: "\($0.mac) · \($0.phase.name)") } }
            }
        }
        Color.clear.frame(height: 0).accessibilityHidden(true)
            .task { await plop.gear.peers.watch() }
            .task { await plop.work.afar.watch() }
            .onAppear { plop.gear.peers.expire() }
    }
}

private struct PeerLine: View {
    let peer: Peer
    @State private var isAsking = false
    @Environment(Plop.self) private var plop

    var body: some View {
        Row(peer.name, sub: line) { EmptyView() } tail: {
            GlassButton(say("떼기"), size: .small) { isAsking = true }.accessibilityLabel(say("\(peer.name) 떼기"))
        }
        .confirm($isAsking, say("그 Mac 에 맡긴 일은 그 Mac 에 그대로 있어요."), yes: say("떼기")) { plop.forget(peer: peer.name) }
    }

    private var line: String {
        guard peer.isOnline else { return peer.fault ?? say("닿지 않아요") }
        let parts = [peer.running > 0 ? say("하는 중 \(peer.running)") : nil, peer.turns > 0 ? say("내 차례 \(peer.turns)") : nil].compactMap(\.self)
        return parts.isEmpty ? say("쉬는 중") : parts.joined(separator: " · ")
    }
}

private struct AddPeer: View {
    @State private var problem: String?
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("다른 컴퓨터 붙이기"), hint: problem ?? say("붙일 컴퓨터의 plop 에서 설정, Mac, 기기를 열고 ‘주소 복사’를 눌러 여기에 붙여 넣어요.")) {
            AddLine(say("복사한 주소"), yes: say("붙이기"), trying: { code in
                problem = await plop.add(peer: code)
                return problem == nil
            })
        }
        .here("computers.add")
    }
}

nonisolated extension SettingItem {
    static var phones: [SettingItem] {
        #if os(iOS)
        let own = [
            SettingItem(.phones, at: "/check", say("연결 점검"), say("안 이어져요 끊김 와이파이 인터넷 중계")),
            SettingItem(.phones, at: "/mine", say("Mac 연결"), say("연결 끊기 다른 컴퓨터 이름 바꾸기 개인정보")),
        ]
        #else
        let own = [SettingItem(.phones, at: "phones.road", say("집 밖에서도 잇기"), say("중계 바깥 인터넷 와이파이 연결 상태 저절로 자동 연결 iCloud 키체인"))]
        #endif
        return own + [
            SettingItem(.phones, at: "phones.list", say("연결된 기기"), say("아이폰 아이패드 폰 QR 짝짓기 끊기")),
            SettingItem(.phones, at: "computers.add", say("다른 컴퓨터 붙이기"), say("윈도우 PC 맥 여러 대 두 대")),
        ]
    }
}
