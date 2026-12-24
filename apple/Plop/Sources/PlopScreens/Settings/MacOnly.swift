#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 창 밖의 것들. 노치와 한 줄 창은 앱의 틀이 적힌 값을 보고 바로 따른다(`Habit`).
struct AppGroup: View {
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

struct WorkGroup: View {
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

/// 본체를 다시 켜는 줄.
struct CoreRow: View {
    @State private var isBusy = false
    @State private var problem: String?
    @Environment(Plop.self) private var plop
    @Environment(\.macHand) private var hand

    var body: some View {
        if let restart = hand.restart {
            LongRow(say("plop 다시 켜기"), problem) {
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
    }
}
#endif
