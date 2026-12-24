import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// plop 이 도는 컴퓨터. Mac 에서는 앱과 본체를 고치고, 폰에서는 그 컴퓨터가 어떤지 본다.
struct MacPage: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(Place.Setting.mac.title) {
            GearLoaded(plop.gear.machine) { machine in
                CoreGroup(machine: machine)
                #if os(iOS)
                HealthGroup(machine: machine)
                #endif
                if let awake = plop.gear.awake.value, machine.skills.contains(.awake) { AwakeGroup(awake: awake) }
                #if os(macOS)
                AppGroup()
                WorkGroup()
                #endif
                ServiceGroup()
                #if os(macOS)
                MoreGroup()
                #endif
            }
        }
        .task { await plop.gear.awake.watch() }
        .onAppear { plop.gear.awake.expire() }
    }
}

// MARK: - 본체

private struct CoreGroup: View {
    let machine: Machine
    @State private var isBusy = false
    @State private var problem: String?
    @Environment(Plop.self) private var plop
    @Environment(\.macHand) private var hand

    var body: some View {
        SettingGroup(machine.name, hint: problem) {
            LongRow(plop.work.isPaused ? say("잠시 멈췄어요") : say("plop 이 돌고 있어요"), line) {
                if let restart = hand.restart {
                    GlassButton(say("다시 켜기"), size: .small) {
                        (isBusy, problem) = (true, nil)
                        Task {
                            if !(await restart()) { problem = say("다시 켜지지 않았어요. plop 앱을 껐다 켜 주세요.") }
                            isBusy = false
                            plop.gear.machine.refresh()
                        }
                    }
                    .disabled(isBusy)
                }
            }
            LongRow(say("잠시 멈추기"), say("새 일을 시작하지 않아요. 하던 일은 끝까지 하고, 맡긴 것은 쌓아 둬요")) {
                Knob(say("잠시 멈추기"), Binding { plop.work.isPaused } set: { plop.hold($0) })
            }
            LongRow(say("모두 멈추기"), say("하던 일과 기다리던 일을 모두 그만둬요. 멈춘 일은 스레드에서 다시 시작할 수 있어요")) {
                GlassButton(say("모두 멈추기"), size: .small) { plop.stopAll() }.disabled(plop.work.going.isEmpty)
            }
        }
        .here("core")
    }

    private var line: String {
        let up = machine.since.map { say("\(Moment.ago($0)) 켬") }
        return [machine.version.map { say("본체 \($0)") }, up].compactMap(\.self).joined(separator: " · ")
    }
}

private struct AwakeGroup: View {
    let awake: Awake
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingGroup(say("잠자기")) {
            LongRow(say("일하는 동안 깨워 두기"), awake.isHolding ? say("지금 깨워 두고 있어요") : say("일이 끝나면 평소처럼 잠들어요")) {
                Knob(say("일하는 동안 깨워 두기"), Binding { awake.isOn } set: { plop.set(awake: $0) })
            }
            if awake.isOn {
                LongRow(say("늘 깨워 두기"), say("일이 없을 때도 잠들지 않아요. 밖에서 언제든 맡길 수 있지만 배터리를 더 써요")) {
                    Knob(say("늘 깨워 두기"), Binding { awake.isAlways } set: { plop.set(alwaysAwake: $0) })
                }
            }
        }
        .here("awake")
    }
}

// MARK: - 폰에서 보는 그 컴퓨터

#if os(iOS)
private struct HealthGroup: View {
    let machine: Machine
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingGroup(say("지금 어떤지")) {
            Row(say("하는 중인 일")) {} tail: { value(say("\(plop.threads.running.count)개")) }
            if let storage = plop.gear.storage.value {
                if let battery = storage.battery {
                    Row(say("배터리"), sub: storage.isCharging ? say("전원에 이어져 있어요") : nil) {} tail: { value(battery.formatted(.percent.precision(.fractionLength(0)))) }
                }
                Row(say("남은 저장 공간"), opens: true, action: { go(.settings(.storage)) }) {} tail: { value(storage.free.asSize) }
                if let free = storage.memoryFree { Row(say("남은 메모리")) {} tail: { value(free.formatted(.percent.precision(.fractionLength(0)))) } }
            }
            if machine.skills.contains(.screen) { Row(say("화면 보기"), opens: true, action: { go(.screen) }) }
        }
        .here("health")
        .task { await plop.gear.storage.watch() }
        .onAppear { plop.gear.storage.expire() }
    }

    private func value(_ text: String) -> some View { Text(text).type(.sub).foregroundStyle(Tone.faint).monospacedDigit() }
}
#endif

// MARK: - 켜고 끄는 것들

/// 이 컴퓨터에 적어 둔 서버와 프로그램. 없으면 보이지 않는다.
private struct ServiceGroup: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        Group {
            if let all = plop.gear.services.value, !all.isEmpty {
                SettingGroup(say("서비스"), hint: say("지켜보기를 켜면 꺼졌을 때 알려요")) { ForEach(all) { ServiceLine(service: $0) } }.here("services")
            } else {
                Color.clear.frame(height: 0).accessibilityHidden(true)
            }
        }
        .task { await plop.gear.services.watch() }
        .onAppear { plop.gear.services.expire() }
    }
}

private struct ServiceLine: View {
    let service: Service
    @Environment(Plop.self) private var plop

    var body: some View {
        LongRow(service.name, line) {
            HStack(spacing: Space.tight) {
                if service.busy != nil { PlopDesign.Mark.running }
                RowMenu(say("\(service.name) 더 보기")) { menu }
            }
        }
        // 켜지고 꺼지는 것은 그 프로그램만 안다. 하는 동안만 묻는다
        .task(id: service.busy) {
            while service.busy != nil, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(2))
                await plop.gear.services.reload()
            }
        }
    }

    private var line: String {
        if let busy = service.busy { return doing(busy) }
        if let fault = service.fault { return fault }
        let state = service.isOn.map { $0 ? say("켜져 있어요") : say("꺼져 있어요") } ?? say("켜졌는지 알 수 없어요")
        return [state, service.isWatched ? say("지켜보는 중") : nil, service.note].compactMap(\.self).joined(separator: " · ")
    }

    private func doing(_ act: String) -> String {
        switch act {
        case "start": say("켜는 중이에요")
        case "stop": say("끄는 중이에요")
        default: say("\(service.acts.first { $0.id == act }?.name ?? act) 하는 중")
        }
    }

    private var menu: [[MenuItem]] {
        [
            service.acts.map { act in MenuItem(act.name, again: act.asks ? say("바로 해요") : nil) { plop.press(service: service, act) } },
            [MenuItem(say("꺼지면 알리기"), .bell, chosen: service.isWatched) { plop.watch(service: service, !service.isWatched) }],
        ]
    }
}

// MARK: - Mac 앞에서만

#if os(macOS)
/// 창 밖의 것들. 노치와 한 줄 창은 앱의 틀이 적힌 값을 보고 바로 따른다(`Habit`).
private struct AppGroup: View {
    @AppStorage(Habit.island) private var showsIsland = true
    @AppStorage(Habit.summon) private var summon = Summon.optionSpace
    @Environment(\.macHand) private var hand

    var body: some View {
        SettingGroup(say("앱")) {
            ForEach(hand.switches) { SwitchLine($0) }
            LongRow(say("노치에 하는 일 보이기"), say("노치가 있는 화면에서 하는 일과 내 차례를 보여요")) { Knob(say("노치에 하는 일 보이기"), $showsIsland) }
            ValueRow(
                say("한 줄 창 부르기"), $summon, Summon.allCases.map { Choice($0, $0.sign ?? say("쓰지 않기")) },
                sub: say("어느 앱에 있든 이 글쇠로 한 줄을 맡겨요"))
        }
        .here("app")
    }
}

/// 시스템이 들고 있는 값은 바뀌어도 화면에 알려 주지 않는다. 바꾼 뒤에 정말 바뀌었는지 다시 읽는다.
private struct SwitchLine: View {
    let one: MacHand.Switch
    @State private var isOn: Bool

    init(_ one: MacHand.Switch) {
        self.one = one
        _isOn = State(initialValue: one.isOn.wrappedValue)
    }

    var body: some View {
        LongRow(one.title, one.about) {
            Knob(one.title, Binding { isOn } set: {
                one.isOn.wrappedValue = $0
                isOn = one.isOn.wrappedValue
            })
        }
    }
}

private struct WorkGroup: View {
    @State private var isPicking = false
    @State private var hasMoved = false
    @Environment(Plop.self) private var plop
    @Environment(\.macHand) private var hand

    var body: some View {
        SettingGroup(say("작업 폴더"), hint: hasMoved ? say("다시 켜면 새 폴더를 써요. 앞 폴더의 것은 그대로 있어요.") : nil) {
            LongRow(plop.gear.workPlace.value?.name ?? say("작업 폴더"), say("폴더를 따로 고르지 않은 일이 여기에 결과를 만들어요")) {
                if hasMoved, let restart = hand.restart {
                    GlassButton(say("다시 켜기"), nil, .main, size: .small) { Task { if await restart() { hasMoved = false } } }
                } else {
                    GlassButton(say("바꾸기"), size: .small) { isPicking = true }
                }
            }
            if let command = plop.gear.command.value {
                LongRow(say("터미널에서 plop 쓰기"), command.hint ?? say("터미널에 plop 이라고 적어 일을 맡겨요")) {
                    Knob(say("터미널에서 plop 쓰기"), Binding { command.isOn } set: { plop.set(command: $0) })
                }
            }
        }
        .here("work")
        .task { await plop.gear.workPlace.watch() }
        .task { await plop.gear.command.watch() }
        .onAppear { plop.gear.command.expire() }
        .fileImporter(isPresented: $isPicking, allowedContentTypes: [.folder]) { result in
            guard case .success(let folder) = result else { return }
            Task { if await plop.set(workPlace: folder.path(percentEncoded: false)) { hasMoved = true } }
        }
    }
}

private struct MoreGroup: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingGroup {
            if plop.gear.machine.value?.skills.contains(.screen) == true {
                Row(say("폰에서 이 Mac 화면 보기"), sub: say("화면 공유가 켜져 있는지, 지금 누가 보는지"), opens: true, action: { go(.screen) })
            }
            Row(say("macOS 가 묻는 권한"), sub: say("손쉬운 사용, 화면 기록, 파일과 폴더"), opens: true, action: { go(.settings(.permission, at: "mac")) })
            Row(say("처음 안내 다시 보기"), action: { plop.resetFirstRun() })
        }
        .here("more")
    }
}
#endif

nonisolated extension SettingItem {
    static var mac: [SettingItem] {
        let both = [
            SettingItem(.mac, at: "core", say("잠시 멈추기"), say("일시 정지 멈춤 모두 멈추기 본체 다시 켜기 재시작")),
            SettingItem(.mac, at: "awake", say("일하는 동안 깨워 두기"), say("잠자기 안 자게 카페인 전원")),
            SettingItem(.mac, at: "services", say("서비스"), say("서버 켜기 끄기 지켜보기")),
        ]
        #if os(macOS)
        return both + [
            SettingItem(.mac, at: "app", say("앱"), say("로그인할 때 열기 메뉴 막대 노치 한 줄 창 단축키")),
            SettingItem(.mac, at: "more", say("폰에서 이 Mac 화면 보기"), say("화면 공유 원격 허용")),
            SettingItem(.mac, at: "work", say("작업 폴더"), say("터미널 명령 plop 결과 폴더 위치")),
        ]
        #else
        return both + [SettingItem(.mac, at: "health", say("컴퓨터 상태"), say("배터리 메모리 디스크"))]
        #endif
    }
}
