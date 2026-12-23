import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 누가 이 Mac 의 화면을 보고 있으면 창에 떠 있는 표시. 누르면 바로 끊는다. 보는 이가 없으면 자리도 차지하지 않는다.
public struct ScreenMark: View {
    @Environment(Plop.self) private var plop

    public init() {}

    public var body: some View {
        if let first = plop.work.watching.first {
            Button { plop.stopScreen() } label: {
                HStack(spacing: 6) {
                    Glyph(.phone, 12, .medium)
                    Text(say("\(first.name)에서 화면 보는 중")).type(.tag, .medium)
                    Text(say("끊기")).type(.tag, .medium).foregroundStyle(Tone.strong).underline()
                }
                .foregroundStyle(Tone.muted)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("\(first.name)에서 이 Mac 화면을 보는 중. 누르면 끊어요"))
        }
    }
}

#if os(macOS)
/// Mac 앱에서 보는 자리: 지금 누가 이 화면을 보고 있는지, 바로 끊기, 누가 볼 수 있는지.
struct ScreenHere: View {
    @Environment(Plop.self) private var plop
    @State private var state: ScreenState?
    @State private var tellsAsks = true

    var body: some View {
        Leaf(say("Mac 화면"), width: Extent.reading) {
            Column(width: Extent.reading) {
                if let state { content(state) } else { SkeletonRows(4) }
            }
        }
        .task {
            tellsAsks = await plop.tellsMacAsks() ?? true
            // 화면 공유는 시스템 설정에서 켜고 끈다. 이 쪽이 보이는 동안만 묻는다
            while !Task.isCancelled {
                state = (try? await plop.screenHere()) ?? state
                try? await Task.sleep(for: .seconds(3))
            }
        }
        .task { await plop.settings.phones.watch() }
    }

    @ViewBuilder private func content(_ state: ScreenState) -> some View {
        if !state.isOn {
            Blank(say("화면 공유가 꺼져 있어요"), .mac, sub: say("시스템 설정에서 화면 공유를 켜면 이어 둔 아이폰에서 이 Mac 을 볼 수 있어요")) {
                GlassButton(say("설정 열기"), nil, .main) { plop.openSharingPane() }
            }
        } else {
            VStack(alignment: .leading, spacing: Space.group) { groups(state) }
        }
    }

    @ViewBuilder private func groups(_ state: ScreenState) -> some View {
        SettingGroup(say("지금 보고 있는 기기")) {
            if plop.work.watching.isEmpty {
                Row(say("없어요"), sub: say("아이폰에서 이 화면을 열면 여기와 창 아래에 표시가 떠요"))
            } else {
                ForEach(plop.work.watching) { one in
                    Row(one.name, sub: one.since.map { say("\($0.formatted(date: .omitted, time: .shortened))부터") }) {} tail: { GlassButton(say("끊기"), size: .small) { plop.stopScreen() } }
                }
            }
        }
        if let phones = plop.settings.phones.value?.phones, !phones.isEmpty {
            SettingGroup(say("볼 수 있는 기기"), hint: say("볼 때마다 Mac 에 로그인하는 암호를 물어요")) {
                ForEach(phones) { phone in Allowed(phone: phone) }
            }
        }
        SettingGroup {
            SwitchRow(say("밖에서도 보기"), far(state), sub: say("Tailscale 없이도 이어 둔 폰에서 열려요"))
            SwitchRow(say("허용 창이 뜨면 폰에 알리기"), asks, sub: say("자리를 비운 사이 이 Mac 이 물어보면 알려 줘요"))
        }
    }

    private func far(_ state: ScreenState) -> Binding<Bool> {
        Binding { state.isFarOK } set: { new in
            self.state?.isFarOK = new
            Task { if await !plop.setFarScreen(new) { self.state?.isFarOK = !new } }
        }
    }

    private var asks: Binding<Bool> {
        Binding { tellsAsks } set: { new in
            tellsAsks = new
            Task { if await !plop.setMacAsks(new) { tellsAsks = !new } }
        }
    }
}

/// 폰 하나가 이 화면을 볼 수 있는지.
private struct Allowed: View {
    let phone: Phones.Phone
    @Environment(Plop.self) private var plop
    /// 방금 바꾼 값. 본체가 받아 목록이 새로 오면 그것을 따른다
    @State private var picked: Bool?

    var body: some View {
        SwitchRow(phone.name, Binding { picked ?? phone.canWatch } set: { new in
            picked = new
            Task { if await !plop.setScreen(new, for: phone.id) { picked = !new } }
        }, .phone)
    }
}
#endif
