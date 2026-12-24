import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// plop 이 도는 컴퓨터. 자주 하는 것을 위에, 드문 것은 더 보기 안에 둔다.
struct MacPage: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(Place.Setting.mac.title, lead: plop.reach == .away ? say("Mac 전원과 인터넷 연결을 확인하세요.") : nil) {
            #if os(macOS)
            MacHome(devices: count)
            #else
            if plop.gear.machine.value?.skills.contains(.screen) == true {
                GlassButton(say("Mac 화면 보기"), .mac, .main, size: .big, wide: true) { go(.screen) }.padding(.top, 22)
            }
            SettingGroup(icons: true) { HoldLines() }
            if NewVersion.isShown(plop) { SettingGroup { NewVersion() } }
            SettingGroup(icons: true) {
                Door(say("기기"), .devices, .settings(.phones), note: count)
                CheckDoor()
            }
            PassGroup()
            SettingGroup(icons: true) {
                Door(say("서비스"), .link, .settings(.tools))
                Door(say("키 보관소"), .key, .settings(.keys))
            }
            SettingFold(holding: ["always", "health"]) { MacMore() }
            #endif
        }
        .task { await plop.gear.machine.watch() }
        .task { await plop.gear.awake.watch() }
        .task { await plop.gear.devices.watch() }
        .task { await plop.gear.peers.watch() }
        .task { await plop.settings.update.watch() }
        .onAppear {
            plop.gear.awake.expire()
            plop.gear.devices.expire()
        }
    }

    /// 이어진 기기와 다른 Mac 을 함께 센다.
    private var count: String? {
        guard let peers = plop.gear.peers.value else { return nil }
        let all = peers.count + (plop.gear.devices.value?.phones.count ?? 0)
        return all == 0 ? say("없음") : say("\(all)대")
    }
}

/// 다른 쪽으로 가는 줄.
struct Door: View {
    private let title: String
    private let icon: Icon
    private let place: Place
    private let note: String?
    @Environment(\.go) private var go

    init(_ title: String, _ icon: Icon, _ place: Place, note: String? = nil) {
        self.title = title
        self.icon = icon
        self.place = place
        self.note = note
    }

    var body: some View { Row(title, icon, note: note, opens: true, action: { go(place) }) }
}

struct HoldLines: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        let isHeld = plop.work.isPaused
        SwitchRow(
            say("잠깐 멈추기"), Binding { isHeld } set: { plop.hold($0) }, .hold,
            sub: !isMac ? nil : isHeld ? say("맡긴 일은 멈춘 자리에서 기다려요. 끄면 바로 이어서 해요.") : say("켜면 새 일을 시작하지 않아요. 하던 일은 마저 끝내요."),
            warning: isMac && isHeld ? say("새 일을 시작하지 않아요.") : nil
        )
        .here("hold")
        if let awake = plop.gear.awake.value, plop.gear.machine.value?.skills.contains(.awake) == true {
            SwitchRow(
                say("일하는 동안 Mac 깨워 두기"), Binding { awake.isOn } set: { plop.set(awake: $0) }, .sleep,
                sub: !isMac ? nil : awake.isOn && awake.isHolding && !awake.isAlways ? say("진행 중 · 잠자기 방지") : say("작업 중에만 적용")
            )
            .here("awake")
            if awake.isOn, Taste.isMac { always(awake) }
        }
    }

    private func always(_ awake: Awake) -> some View {
        SwitchRow(say("plop 켜진 동안 늘 깨워 두기"), Binding { awake.isAlways } set: { plop.set(alwaysAwake: $0) }, sub: say("아이폰으로 밖에서 이을 때 켜 두세요. 배터리를 더 써요"))
            .here("always")
    }
}

/// 새 판이 있을 때만 나오는 줄.
struct NewVersion: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    static func isShown(_ plop: Plop) -> Bool {
        guard let update = plop.settings.update.value, let new = update.latest else { return false }
        return new != update.current || update.isBusy
    }

    var body: some View {
        if Self.isShown(plop), let update = plop.settings.update.value, let new = update.latest {
            Row(say("plop 새 판 \(new)"), sub: line(update)) { EmptyView() } tail: {
                if update.isBusy {
                    PlopDesign.Mark.running
                } else {
                    GlassButton(say("올리기"), nil, .main, size: .small) { if update.canUpdate, !Taste.isMac { plop.update(.apply) } else { go(.settings(.update)) } }
                }
            }
        }
    }

    private func line(_ update: Update) -> String {
        if let error = update.error { return say("새 판으로 바꾸지 못했어요. \(error)") }
        return update.isBusy ? say("올리는 중이에요. 하던 일이 끝나면 다시 켜져요") : say("하던 일이 끝난 뒤 다시 켜져요")
    }
}

#if os(iOS)
/// 드물게 쓰는 것과, 그 컴퓨터가 지금 어떤지.
private struct MacMore: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(icons: true) {
            Door(say("저장 공간"), .drive, .settings(.storage))
            Door(say("최근 삭제된 항목"), .trash, .trash)
            ArchiveDoor()
            Door(say("업데이트"), .update, .settings(.update))
        }
        SettingGroup {
            if let awake = plop.gear.awake.value, awake.isOn {
                SwitchRow(say("일이 없을 때도 깨워 두기"), Binding { awake.isAlways } set: { plop.set(alwaysAwake: $0) }, sub: say("배터리를 더 써요")).here("always")
            }
            StopRow()
        }
        MacHealth()
    }
}
#endif

struct ArchiveDoor: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        Door(say("보관한 스레드"), .archive, .archive, note: plop.threads.archived.value.flatMap { $0.isEmpty ? nil : "\($0.count)" })
            .task { await plop.threads.archived.watch() }
    }
}

struct StopRow: View {
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    var body: some View {
        Row(say("하던 일 모두 멈추기"), sub: say("스레드에서 다시 시작할 수 있어요"), action: { isAsking = true })
            .confirm($isAsking, say("하던 일과 기다리던 일을 모두 멈출까요?"), yes: say("모두 멈추기")) { plop.stopAll() }
            .disabled(plop.work.going.isEmpty)
            .opacity(plop.work.going.isEmpty ? 0.5 : 1)
    }
}

struct MacHealth: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(plop.gear.machine.value?.name ?? say("이 Mac")) {
            if let version = plop.gear.machine.value?.version { value(say("본체"), version) }
            value(say("하는 중인 일"), say("\(plop.threads.running.count)개"))
            if let storage = plop.gear.storage.value {
                if let battery = storage.battery {
                    let share = battery.formatted(.percent.precision(.fractionLength(0)))
                    value(say("배터리"), storage.isCharging ? say("\(share) · 충전 중") : share)
                }
                if let free = storage.memoryFree { value(say("남은 메모리"), free.formatted(.percent.precision(.fractionLength(0)))) }
            }
        }
        .here("health")
        .task { await plop.gear.storage.watch() }
        .onAppear { plop.gear.storage.expire() }
    }

    private func value(_ title: String, _ text: String) -> some View { Row(title, note: text) }
}

#if os(iOS)
/// Mac 화면을 열 때 대신 넣어 줄 로그인. 이 아이폰의 열쇠고리에만 있다.
private struct PassGroup: View {
    @Environment(Plop.self) private var plop
    @State private var isTyping = false
    @State private var hasKept = false
    @State private var user = ""
    @State private var password = ""
    @State private var isAsking = false

    var body: some View {
        SettingGroup(icons: !isTyping) {
            if isTyping { form } else {
                Row(say("Mac 암호"), .key, action: { withAnimation(Move.small) { isTyping = true } }) {
                    Text(hasKept ? say("바꾸기") : say("저장")).type(.value, .medium).foregroundStyle(Tone.strong)
                }
            }
            if hasKept, !isTyping {
                Row(say("저장한 암호 지우기"), .trash, action: { isAsking = true })
                    .confirm($isAsking, say("암호를 지울까요?"), about: say("다음부터는 직접 넣어요."), yes: say("지우기")) {
                        Far.PassBox.forget(plop.id)
                        hasKept = false
                        plop.remark(say("지웠어요"))
                    }
            }
        }
        .here("pass")
        .task(id: plop.id) { hasKept = Far.PassBox.has(plop.id) }
        .onDisappear { password = "" }
    }

    private var form: some View {
        VStack(spacing: 8) {
            Field($user, say("Mac 사용자 이름"))
            HStack(spacing: 8) {
                Field($password, say("Mac 암호"), .key, secret: true, done: save)
                GlassButton(say("취소"), size: .small) {
                    password = ""
                    withAnimation(Move.small) { isTyping = false }
                }
                GlassButton(say("저장"), nil, .main, size: .small, action: save).disabled(user.isEmpty || password.isEmpty)
            }
        }
        .padding(.vertical, 8)
    }

    private func save() {
        guard !user.isEmpty, !password.isEmpty else { return }
        let login = Far.Login(user: user, password: password)
        Task {
            let isKept = await Far.PassBox.keep(login, for: plop.id)
            plop.remark(isKept ? say("저장했어요") : say("저장하지 못했어요"))
            hasKept = Far.PassBox.has(plop.id)
            guard isKept else { return }
            password = ""
            withAnimation(Move.small) { isTyping = false }
        }
    }
}
#endif

nonisolated extension SettingItem {
    static var mac: [SettingItem] {
        let both = [
            SettingItem(.mac, at: "hold", say("잠깐 멈추기"), say("일시 정지 멈춤 모두 멈추기")),
            SettingItem(.mac, at: "awake", say("일하는 동안 Mac 깨워 두기"), say("잠자기 안 자게 카페인 전원")),
            SettingItem(.mac, at: "health", say("컴퓨터 상태"), say("배터리 메모리 본체 버전")),
        ]
        #if os(macOS)
        return both + [
            SettingItem(.mac, at: "app", say("앱"), say("로그인할 때 열기 메뉴 막대 노치 한 줄 창 단축키")),
            SettingItem(.mac, at: "work", say("작업 폴더"), say("터미널 명령 plop 결과 폴더 위치")),
        ]
        #else
        return both + [SettingItem(.mac, at: "pass", say("Mac 암호"), say("비밀번호 화면 보기 로그인 저장"))]
        #endif
    }
}
