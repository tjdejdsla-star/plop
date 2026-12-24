import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 이 컴퓨터에 적어 둔 서버와 프로그램. 줄의 스위치로 바로 켜고 끈다.
struct ServiceGroup: View {
    let all: [Service]

    var body: some View {
        if !all.isEmpty { SettingGroup(pick(say("켜고 끄기"), nil), icons: true) { ForEach(all) { ServiceRow(service: $0) } }.here("services") }
    }
}

private struct ServiceRow: View {
    let service: Service
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var isAsking = false

    var body: some View {
        Row(service.name, sub: service.busy != nil ? say("바꾸는 중이에요") : service.fault, action: { go(.settings(.tools, at: "/service/\(service.id)")) }) {
            if !Taste.isMac {
                Circle().fill(service.isOn == true ? Tone.strong : .clear)
                    .overlay { Circle().strokeBorder(service.isOn == true ? .clear : Tone.trace, lineWidth: 1.5) }
                    .frame(width: 9, height: 9).frame(width: PlopDesign.Mark.slot).accessibilityHidden(true)
            }
        } tail: {
            HStack(spacing: Space.small) {
                if service.isWatched { Glyph(.bell, 12, filled: true).foregroundStyle(Tone.trace).accessibilityLabel(say("꺼지는지 지켜봐요")) }
                if let turn = service.turn {
                    Knob(say("\(service.name) 켜 두기"), Binding { service.isOn == true } set: { _ in
                        if turn.asks { isAsking = true } else { plop.press(service: service, turn) }
                    })
                    .disabled(service.busy != nil)
                } else if Taste.isMac {
                    Text(service.isOn.map { $0 ? say("켜져 있어요") : say("꺼져 있어요") } ?? "").type(.sub).foregroundStyle(Tone.faint)
                } else {
                    Glyph(.next, 13, .semibold).foregroundStyle(Tone.trace)
                }
            }
        }
        .confirm($isAsking, service.isOn == true ? say("\(service.name) 끌까요?") : say("\(service.name) 켤까요?"), yes: service.turn?.name ?? say("켜기")) {
            if let turn = service.turn { plop.press(service: service, turn) }
        }
        .modifier(WhileBusy(service: service))
    }
}

/// 켜지고 꺼지는 것은 그 프로그램만 안다. 하는 동안만 묻는다.
private struct WhileBusy: ViewModifier {
    let service: Service
    @Environment(Plop.self) private var plop

    func body(content: Content) -> some View {
        content.task(id: service.busy) {
            while service.busy != nil, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(2))
                await plop.gear.services.reload()
            }
        }
    }
}

private extension Service {
    /// 스위치가 할 일. 켜기와 끄기가 짝으로 있을 때만 스위치를 둔다.
    var turn: Act? {
        guard let start = acts.first(where: { $0.id == "start" }), let stop = acts.first(where: { $0.id == "stop" }) else { return nil }
        return isOn == true ? stop : start
    }

    var rest: [Act] { turn == nil ? acts : acts.filter { $0.id != "start" && $0.id != "stop" } }
}

/// 서비스 하나: 켜 두기, 꺼지는지 지켜보기, 그 밖의 동작.
struct ServicePage: View {
    let id: String
    @Environment(Plop.self) private var plop
    @State private var asked: Service.Act?
    @State private var isAsking = false

    var body: some View {
        let service = plop.gear.services.value?.first { $0.id == id }
        SettingPage(service?.name ?? say("서비스"), lead: service.map(lead)) {
            if let service {
                SettingGroup(hint: say("1분마다 살펴봐요. 꺼지면 알려요."), icons: true) {
                    if let turn = service.turn {
                        SwitchRow(say("켜 두기"), Binding { service.isOn == true } set: { _ in press(service, turn) }, .power).disabled(service.busy != nil)
                    }
                    SwitchRow(say("꺼지는지 지켜보기"), Binding { service.isWatched } set: { plop.watch(service: service, $0) }, .bell)
                }
                if !service.rest.isEmpty {
                    SettingGroup(say("동작")) {
                        ForEach(service.rest) { act in Row(act.name, action: { press(service, act) }).disabled(service.busy != nil).opacity(service.busy == nil ? 1 : 0.4) }
                    }
                }
                Color.clear.frame(height: 0).modifier(WhileBusy(service: service)).accessibilityHidden(true)
            } else if plop.gear.services.value != nil {
                Blank(say("이 서비스가 없어요"), .server)
            }
        }
        .confirm($isAsking, asked.map { say("\($0.name) 할까요?") } ?? "", yes: say("실행")) {
            if let asked, let service { plop.press(service: service, asked) }
        }
        .task { await plop.gear.services.watch() }
    }

    private func press(_ service: Service, _ act: Service.Act) {
        if act.asks { (asked, isAsking) = (act, true) } else { plop.press(service: service, act) }
    }

    private func lead(_ service: Service) -> String {
        let now = service.busy != nil ? say("바꾸는 중이에요.") : service.fault ?? service.isOn.map { $0 ? say("켜져 있어요.") : say("꺼져 있어요.") }
        return [now, service.note].compactMap(\.self).joined(separator: " ")
    }
}
