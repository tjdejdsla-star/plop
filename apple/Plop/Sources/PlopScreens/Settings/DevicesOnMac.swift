#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 컴퓨터 앞에서 보는 기기 쪽: 이 Mac, 이어 둔 기기, 폰에서 이 화면 보기, 다른 Mac.
/// 잇는 것은 여기에서만 한다. 누르면 그 자리에 QR 이 펼쳐진다.
struct DevicesOnMac: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var screen: ScreenState?

    var body: some View {
        SettingPage(Place.Setting.phones.title) {
            links
            if let screen { WatchGroup(state: screen) { self.screen?.isFarOK = $0 } }
            OtherMacs()
            SettingFold(holding: ["family"]) {
                SettingGroup {
                    if let takes = plop.settings.phones.value?.takesFamily {
                        SwitchRow(
                            say("내 아이폰은 저절로 잇기"), Binding { takes } set: { plop.family($0) },
                            sub: say("같은 Apple 계정의 아이폰에 plop 을 깔고 열면 QR 없이 이어져요. 기기를 끊으면 함께 꺼져요")
                        )
                        .here("family")
                    }
                    if plop.settings.phones.value?.phones.contains(where: \.hasNotice) == true { Row(say("시험 알림 보내기"), action: { Task { plop.tell(await plop.testPush()) } }) }
                    Row(say("알림"), opens: true, action: { go(.settings(.notice)) })
                }
                AfarNews()
            }
        }
        .task { await plop.settings.phones.watch() }
        .task { await plop.gear.machine.watch() }
        .task { await plop.work.afar.watch() }
        .onChange(of: plop.settings.phones.value?.phones) { old, new in
            guard let old, let phone = new?.first(where: { one in !old.contains { $0.id == one.id } }) else { return }
            plop.tell(say("\(phone.name)이 연결됐어요"), say("내 기기가 아니면 끊기")) { go(.settings(.phones, at: "phones.list")) }
        }
        // 화면 공유는 시스템 설정에서 켜고 끈다. 이 쪽이 보이는 동안만 묻는다
        .task {
            while !Task.isCancelled {
                screen = (try? await plop.screenHere()) ?? screen
                try? await Task.sleep(for: .seconds(10))
            }
        }
    }

    /// 줄은 늘 같아서 바로 보이고, 오른쪽은 알아낸 뒤에 채운다.
    @ViewBuilder private var links: some View {
        let shelf = plop.settings.phones
        if shelf.value == nil, shelf.fault != nil {
            GearLoaded(shelf) { _ in EmptyView() }
        } else {
            HereGroup(link: shelf.value)
            LinkedGroup(phones: shelf.value?.phones)
        }
    }
}

/// 이 Mac 의 이름과 집 밖의 길. 막혔을 때만 까닭을 적는다.
private struct HereGroup: View {
    /// 아직 모르면 nil.
    let link: Phones?
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup {
            Row(say("이 Mac"), sub: isCut ? say("지금은 닿는 길이 없어요") : nil) { EmptyView() } tail: {
                Text(link.map { $0.name ?? plop.name } ?? "—").type(.sub).foregroundStyle(Tone.muted).lineLimit(1)
            }
            Row(say("집 밖에서도 잇기"), sub: trouble) { EmptyView() } tail: {
                Knob(say("집 밖에서도 잇기"), Binding { link.map { $0.relay != .off } ?? false } set: { plop.relay($0) }).disabled(link == nil)
            }
            .here("phones.road")
        }
    }

    private var isCut: Bool { link.map { !$0.isNearOn && $0.relay != .on } ?? false }

    private var trouble: String? {
        switch link?.relay {
        case .on, nil: nil
        case .off: say("같은 Wi-Fi 에서만 닿아요")
        case .broken(let why): why ?? link?.relayLine ?? say("지금 중계에 닿지 않아요")
        }
    }
}

private struct LinkedGroup: View {
    /// 아직 모르면 nil.
    let phones: [Phones.Phone]?
    @State private var isPairing = false

    var body: some View {
        SettingGroup(say("연결된 기기")) {
            ForEach(phones ?? []) { PhoneLine(phone: $0) }
            if isPairing {
                PairCode { isPairing = false }
            } else {
                Row(say("새 기기 연결"), .plus, action: { isPairing = true }).disabled(phones == nil).opacity(phones == nil ? 0.5 : 1)
            }
        }
        .here("phones.list")
    }
}

/// 이 폰이 Mac 화면을 볼 수 있는지. 끄면 보고 있던 화면도 닫힌다.
struct WatchKnob: View {
    let phone: Phones.Phone
    @Environment(Plop.self) private var plop
    /// 방금 바꾼 값. 본체가 받아 목록이 새로 오면 그것을 따른다.
    @State private var picked: Bool?

    var body: some View {
        HStack(spacing: 14) {
            Text(say("화면 보기")).type(.sub).foregroundStyle(Tone.muted)
            Knob(say("\(phone.name) 화면 보기"), Binding { picked ?? phone.canWatch } set: { new in
                picked = new
                Task { if await !plop.setScreen(new, for: phone.id) { picked = !new } }
            })
        }
    }
}

/// 폰에서 이 Mac 의 화면을 보는 데 필요한 것.
private struct WatchGroup: View {
    let state: ScreenState
    /// 밖에서도 열지를 화면에 먼저 옮긴다.
    let setFar: (Bool) -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("폰에서 Mac 화면 보기")) {
            sharing
            far
        }
    }

    private var sharing: some View {
        Row(
            state.isOn ? say("화면 공유가 켜져 있어요") : say("화면 공유가 꺼져 있어요"),
            sub: state.isOn
                ? say("폰 plop 의 Mac 화면 보기로 이 Mac 을 보고 조종해요.")
                : say("Mac 에서 시스템 설정 > 일반 > 공유를 열고 ‘화면 공유’를 켜 주세요. 한 번만 켜 두면 돼요.")
        ) { EmptyView() } tail: {
            if !state.isOn { GlassButton(say("설정 열기"), size: .small) { plop.openSharingPane() } }
        }
    }

    private var far: some View {
        Row(
            say("밖에서 볼 때"),
            sub: state.isFarOK
                ? say("Tailscale 없이 plop 중계로도 열려요.")
                : say("폰과 이 Mac 에 Tailscale 을 깔고 같은 계정으로 로그인해 주세요. 무료 요금제는 개인용이에요.")
        ) { EmptyView() } tail: {
            GlassButton(state.isFarOK ? say("Tailscale 만") : say("중계도 허용"), size: .small) {
                let new = !state.isFarOK
                setFar(new)
                Task { if await !plop.setFarScreen(new) { setFar(!new) } }
            }
        }
    }
}

/// 붙여 둔 다른 Mac. 마지막 줄을 누르면 그 자리가 주소를 적는 칸이 된다.
private struct OtherMacs: View {
    @Environment(Plop.self) private var plop
    @Environment(\.settingAt) private var at
    @State private var isAdding = false
    @State private var code = ""
    @State private var problem: String?
    @State private var isBusy = false

    var body: some View {
        SettingGroup(say("다른 Mac"), hint: problem) {
            ForEach(plop.gear.peers.value ?? []) { PeerLine(peer: $0) }
            if isAdding { field } else { Row(say("다른 Mac 붙이기"), .plus, action: { isAdding = true }) }
        }
        .here("computers.add")
        .task { await plop.gear.peers.watch() }
        .onAppear {
            plop.gear.peers.expire()
            if at == "computers.add" { isAdding = true }
        }
    }

    private var field: some View {
        HStack(spacing: 10) {
            TextField(say("다른 Mac 의 연결 QR 글(plop://pair#…)"), text: $code).textFieldStyle(.plain).type(.sub).onSubmit(add)
            GlassButton(say("취소"), size: .small) { (isAdding, code, problem) = (false, "", nil) }.keyboardShortcut(.cancelAction)
            GlassButton(say("붙이기"), nil, .main, size: .small, action: add).disabled(isBusy || said.isEmpty)
        }
        .padding(.horizontal, Space.row)
        .frame(minHeight: 56)
    }

    private var said: String { code.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func add() {
        guard !said.isEmpty, !isBusy else { return }
        isBusy = true
        Task {
            problem = await plop.add(peer: said)
            isBusy = false
            if problem == nil { (isAdding, code) = (false, "") }
        }
    }
}
#endif
