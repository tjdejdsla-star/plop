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
        DevicesOnMac()
        #endif
    }
}

#if os(iOS)
private struct Devices: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(Place.Setting.phones.title) {
            SettingGroup {
                Row(say("이 Mac"), sub: plop.reach == .away ? say("닿지 않아요") : nil) { EmptyView() } tail: {
                    Text(plop.gear.machine.value?.name ?? plop.name).type(.sub).foregroundStyle(Tone.faint)
                }
            }
            GearLoaded(plop.gear.devices) { link in PhoneGroup(all: link.phones) }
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
            SettingGroup(say("연결된 기기"), hint: say("새 기기 연결은 Mac 의 plop 설정 > Mac > 기기에서 해요.")) {
                ForEach(all) { PhoneLine(phone: $0) }
            }
            .here("phones.list")
        }
    }
}

#endif

struct PhoneLine: View {
    let phone: Phones.Phone
    @State private var isAsking = false
    @Environment(\.ask) private var ask
    @Environment(Plop.self) private var plop

    var body: some View {
        Row(phone.name, sub: line) { EmptyView() } tail: {
            #if os(macOS)
            WatchKnob(phone: phone).padding(.trailing, 12)
            #endif
            if !phone.isMe { GlassButton(say("끊기"), size: .small, action: cut).accessibilityLabel(say("\(phone.name) 끊기")) }
        }
        #if os(macOS)
        .confirm($isAsking, say("\(phone.name) 연결을 끊을까요?"), about: say("다시 쓰려면 새 QR 을 찍어야 해요."), yes: say("끊기")) { plop.forget(phone: phone.id) }
        #endif
    }

    private func cut() {
        #if os(macOS)
        isAsking = true
        #else
        ask(say("\(phone.name) 끊기"), say("다시 쓰려면 Mac 에서 QR 로 새로 연결해요."), yes: say("끊기")) { plop.forget(device: phone.id) }
        #endif
    }

    /// 언제 닿았는지와, 알림이 가는지.
    private var line: String { "\(when) · \(phone.hasNotice ? say("알림 받음") : say("알림 안 받음"))" }

    private var when: String {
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

// MARK: - 다른 컴퓨터의 plop

#if os(iOS)
private struct PeerGroup: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        if let all = plop.gear.peers.value, !all.isEmpty {
            SettingGroup(say("다른 Mac")) { ForEach(all) { PeerLine(peer: $0) } }.here("computers.list")
            AfarNews()
        }
        Color.clear.frame(height: 0).accessibilityHidden(true)
            .task { await plop.gear.peers.watch() }
            .task { await plop.work.afar.watch() }
            .onAppear { plop.gear.peers.expire() }
    }
}

#endif

/// 붙여 둔 컴퓨터에서 온 소식.
struct AfarNews: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        let news = plop.work.afar.value ?? []
        if !news.isEmpty {
            SettingGroup(say("그 컴퓨터의 소식")) { ForEach(news) { Row($0.title, sub: "\($0.mac) · \($0.phase.name)") } }
        }
    }
}

struct PeerLine: View {
    let peer: Peer
    @State private var isAsking = false
    @Environment(\.ask) private var ask
    @Environment(Plop.self) private var plop

    var body: some View {
        Row(peer.name, sub: line) { EmptyView() } tail: {
            GlassButton(say("떼기"), size: .small, action: part).accessibilityLabel(say("\(peer.name) 떼기"))
        }
        #if os(macOS)
        .confirm($isAsking, say("\(peer.name) 을 뗄까요?"), about: stays, yes: say("떼기")) { plop.forget(peer: peer.name) }
        #endif
    }

    private var stays: String { say("그 Mac 에 맡긴 일은 그 Mac 에 그대로 있어요.") }

    private func part() {
        #if os(macOS)
        isAsking = true
        #else
        ask(say("\(peer.name) 떼기"), stays, yes: say("떼기")) { plop.forget(peer: peer.name) }
        #endif
    }

    private var line: String? {
        guard peer.isOnline else { return peer.fault ?? say("꺼져 있어요") }
        let parts = [peer.running > 0 ? say("일 \(peer.running)개 하는 중") : nil, peer.turns > 0 ? say("내 차례 \(peer.turns)") : nil].compactMap(\.self)
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }
}

#if os(iOS)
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
#endif

nonisolated extension SettingItem {
    static var phones: [SettingItem] {
        #if os(iOS)
        let own = [
            SettingItem(.phones, at: "/check", say("연결 점검"), say("안 이어져요 끊김 와이파이 인터넷 중계 진단")),
            SettingItem(.phones, at: "/mine", say("Mac 연결"), say("연결 끊기 다른 컴퓨터 이름 바꾸기 개인정보 QR 둘러보기")),
        ]
        #else
        let own = [SettingItem(.phones, at: "phones.road", say("집 밖에서도 잇기"), say("중계 바깥 인터넷 와이파이 연결 상태 저절로 자동 연결 iCloud 키체인"))]
        #endif
        return own + [
            SettingItem(.phones, at: "phones.list", say("연결된 기기"), say("아이폰 아이패드 폰 QR 짝짓기 끊기 기기 관리")),
            SettingItem(.phones, at: "computers.add", say("다른 컴퓨터 붙이기"), say("윈도우 PC 맥 여러 대 두 대")),
        ]
    }
}
