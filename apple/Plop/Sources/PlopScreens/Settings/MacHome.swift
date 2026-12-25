#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 컴퓨터 앞에서 보는 Mac 쪽: 권한, 이 Mac, 키. 드문 것은 더 보기 안에 둔다.
struct MacHome: View {
    /// 이어진 기기의 수.
    let devices: String?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        DoorGroup()
        SettingGroup {
            TroubleLines()
            NewVersion()
            Row(say("내 Mac")) { EmptyView() } tail: { reach }
            Row(say("기기"), note: devices, opens: true, action: { go(.settings(.phones)) })
            HoldLines()
        }
        KeyGroup()
        SettingFold(holding: ["services", "app", "work", "health"]) { MacRare() }
    }

    private var reach: some View {
        HStack(spacing: 7) {
            Circle().fill(plop.reach == .live ? Tone.text : Tone.trace).frame(width: 7, height: 7).accessibilityHidden(true)
            Text(plop.reach == .live ? say("연결됐어요") : plop.reach == .joining ? say("확인 중…") : say("연결이 끊겼어요"))
                .type(.sub).foregroundStyle(Tone.muted)
        }
    }
}

/// macOS 가 열어 준 것 넷. 줄은 늘 같아서 바로 보이고, 켜졌는지는 알아낸 뒤에 붙는다.
private struct DoorGroup: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        let shelf = plop.settings.access
        Group {
            if shelf.value == nil, shelf.fault != nil {
                SettingLoaded(shelf) { _ in EmptyView() }
            } else {
                rows(shelf.value).environment(\.isDoorKnown, shelf.value != nil)
            }
        }
        .task(id: ObjectIdentifier(shelf)) { await shelf.watch() }
    }

    private func rows(_ access: Access?) -> some View {
        SettingGroup(say("권한")) {
            DoorRow(access?.pressName ?? say("손쉬운 사용"), say("앱을 대신 누르고 글자를 넣어요"), isOn: access?.canPress, .accessibility)
            DoorRow(say("화면 기록"), say("화면을 보고 확인해요"), isOn: access?.canSee, .screen)
            DoorRow(say("자동화"), say("Finder·메모·캘린더를 다뤄요"), isOn: nil, .automation)
            DoorRow(say("파일 및 폴더"), say("문서와 다운로드를 읽어요"), isOn: access?.canRead, .files)
        }
    }
}

/// 드물게 쓰는 것과, 이 컴퓨터가 지금 어떤지.
private struct MacRare: View {
    @AppStorage(Habit.island) private var showsIsland = true
    @AppStorage(Habit.summon) private var summon = Summon.optionSpace
    @Environment(Plop.self) private var plop
    @Environment(\.macHand) private var hand
    @Environment(\.go) private var go

    var body: some View {
        if let services = plop.gear.services.value { ServiceGroup(all: services.filter { $0.id != StoragePage.tidy }) }
        SettingGroup {
            Row(say("Mac 권한 자세히")) { EmptyView() } tail: { GlassButton(say("열기"), size: .small) { DoorGuide.show(plop) } }
            Door(say("저장 공간"), .drive, .settings(.storage), note: free)
            Door(say("최근 삭제된 항목"), .trash, .trash)
            ArchiveDoor()
            Door(say("연결"), .link, .settings(.tools))
            ForEach(hand.switches) { SwitchLine($0) }
            SwitchRow(say("화면 위 알림 섬"), $showsIsland, sub: say("노치가 있는 화면에서 하는 일과 내 차례를 위에 보여요."))
        }
        .here("app")
        .task { await plop.gear.services.watch() }
        .task { await plop.gear.storage.watch() }
        SettingGroup {
            ValueRow(
                say("한 줄 창 부르기"), $summon, Summon.allCases.map { Choice($0, $0.sign ?? say("쓰지 않기")) },
                sub: say("어느 앱에 있든 이 글쇠로 한 줄을 맡겨요"))
            if plop.gear.machine.value?.skills.contains(.screen) == true { Row(say("폰에서 이 Mac 화면 보기"), opens: true, action: { go(.screen) }) }
            Door(say("업데이트"), .update, .settings(.update))
            StopRow()
            CoreRow()
        }
        WorkGroup()
        MacHealth()
    }

    private var free: String? { plop.gear.storage.value.map { say("\($0.free.asSize) 남음") } }
}

// MARK: - 키

/// 맡긴 키와, 그 자리에서 새로 맡기는 줄.
private struct KeyGroup: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var isAdding = false
    @State private var name = ""
    @State private var value = ""
    @State private var problem: String?
    @State private var isBusy = false

    var body: some View {
        SettingGroup(say("키"), hint: problem) {
            if let box = plop.gear.keys.value {
                if box.isLocked { Row(say("키 보관소"), sub: say("Mac 이 잠겨 키를 꺼낼 수 없어요.")) }
                ForEach(box.keys) { key in
                    Row(key.name, note: "••••\(key.tail ?? "")", opens: true, action: { go(.settings(.keys, at: "/key/\(key.name)")) })
                }
                if box.canWrite { if isAdding { form } else { adder } }
            } else {
                SkeletonRows(2, tall: false)
            }
        }
        .task { await plop.gear.keys.watch() }
        .onDisappear { value = "" }
    }

    private var adder: some View {
        RowButton { withAnimation(Move.small) { isAdding = true } } label: {
            HStack {
                Text(say("키 더하기")).type(.row, .medium).foregroundStyle(Tone.muted)
                Spacer()
                Glyph(.plus, 11, .semibold).foregroundStyle(Tone.faint)
            }
            .padding(.horizontal, Space.row)
            .frame(minHeight: 41)
        }
    }

    private var form: some View {
        HStack(spacing: Space.small) {
            TextField(say("이름"), text: $name).modifier(Slot()).frame(width: 140)
            SecureField(say("키 값"), text: $value).modifier(Slot()).onSubmit(put).help(say("키 값은 이 Mac 의 키체인에만 들어가고 화면과 기록에는 남지 않아요."))
            GlassButton(say("취소"), size: .small) { (isAdding, name, value, problem) = (false, "", "", nil) }
            GlassButton(isBusy ? say("맡기는 중") : say("맡기기"), nil, .main, size: .small, action: put).disabled(isBusy || named.isEmpty || value.isEmpty)
        }
        .padding(.horizontal, Space.row)
        .frame(minHeight: 56)
    }

    private var named: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func put() {
        guard !named.isEmpty, !value.isEmpty, !isBusy else { return }
        isBusy = true
        Task {
            problem = await plop.put(key: named, value: value.trimmingCharacters(in: .whitespacesAndNewlines), hosts: [])
            isBusy = false
            if problem == nil { (isAdding, name, value) = (false, "", "") }
        }
    }
}

/// 줄 안의 낮은 칸.
private struct Slot: ViewModifier {
    func body(content: Content) -> some View {
        content.textFieldStyle(.plain).type(.sub)
            .padding(.horizontal, 10)
            .frame(height: 28)
            .background(Tone.fill, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
    }
}
#endif
