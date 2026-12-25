import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 이 컴퓨터에 적어 둔 서버와 프로그램. 줄의 스위치로 바로 켜고 끈다.
struct ServiceGroup: View {
    let all: [Service]
    /// Mac 은 묶음 아래에서 묻는다.
    @State private var asked: String?
    @Environment(Plop.self) private var plop

    var body: some View {
        if !all.isEmpty {
            SettingGroup(pick(say("켜고 끄기"), nil), icons: true) { ForEach(all) { ServiceRow(service: $0, asked: $asked) } }.here("services")
            #if os(macOS)
            if let service = all.first(where: { $0.id == asked }), let turn = service.turn {
                AskBox(service.isOn == true ? say("\(service.name) 끌까요?") : say("\(service.name) 켤까요?"), yes: service.turnName) {
                    asked = nil
                    plop.press(service: service, turn)
                } no: { asked = nil }
                    .padding(.top, 10 - SettingGap.between)
            }
            #endif
        }
    }
}

private struct ServiceRow: View {
    let service: Service
    @Binding var asked: String?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Row(service.name, sub: sub, action: { go(.settings(.tools, at: "/service/\(service.id)")) }) {
            if !Taste.isMac {
                Circle().fill(service.isOn == true ? Tone.strong : .clear)
                    .overlay { Circle().strokeBorder(service.isOn == true ? .clear : Tone.trace, lineWidth: 1.5) }
                    .frame(width: 9, height: 9).frame(width: PlopDesign.Mark.slot).accessibilityHidden(true)
            }
        } tail: {
            HStack(spacing: Space.small) {
                if service.isWatched, !Taste.isMac { Glyph(.bell, 12, filled: true).foregroundStyle(Tone.trace).accessibilityLabel(say("꺼지는지 지켜봐요")) }
                if let turn = service.turn {
                    Knob(say("\(service.name) 켜 두기"), Binding { service.isOn == true } set: { _ in
                        if turn.asks { withAnimation(Move.small) { asked = service.id } } else { plop.press(service: service, turn) }
                    })
                    .disabled(service.busy != nil)
                } else if Taste.isMac {
                    Text(service.isOn.map { $0 ? say("켜져 있어요") : say("꺼져 있어요") } ?? "").type(.sub).foregroundStyle(Tone.faint)
                } else {
                    Glyph(.next, 13, .semibold).foregroundStyle(Tone.trace)
                }
            }
        }
        #if os(iOS)
        .confirm(Binding { asked == service.id } set: { if !$0 { asked = nil } }, "\(service.name) \(service.turnName)", about: say("실행할까요?"), yes: service.turnName) {
            if let turn = service.turn { plop.press(service: service, turn) }
        }
        #endif
        .modifier(WhileBusy(service: service))
    }

    /// 밑글은 평소와 다를 때만.
    private var sub: String? {
        if service.busy != nil { return say("바꾸는 중이에요") }
        if service.last?.isGood == false { return say("마지막 동작이 실패했어요") }
        return service.down ?? (service.isOn == nil && !Taste.isMac ? say("상태를 몰라요") : nil)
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

    var turnName: String { isOn == true ? say("끄기") : say("켜기") }
    var rest: [Act] { turn == nil ? acts : acts.filter { $0.id != "start" && $0.id != "stop" } }
    var down: String? { isOn == true ? nil : downSince.map { say("\($0)부터 꺼져 있어요") } }
}

/// 서비스 하나: 켜 두기, 꺼지는지 지켜보기, 그 밖의 동작, 마지막 기록.
struct ServicePage: View {
    let id: String
    @Environment(Plop.self) private var plop
    @State private var asked: Service.Act?

    var body: some View {
        let service = plop.gear.services.value?.first { $0.id == id }
        SettingPage(service?.name ?? say("서비스"), lead: isMac ? nil : service.map(lead)) {
            if let service {
                #if os(macOS)
                desk(service)
                #else
                phone(service)
                #endif
                if let last = service.last, !last.text.isEmpty { LastTime(last: last) }
                Color.clear.frame(height: 0).modifier(WhileBusy(service: service)).accessibilityHidden(true)
            } else if plop.gear.services.value != nil {
                Blank(say("이 서비스가 없어요"), .server)
            }
        }
        .task { await plop.gear.services.watch() }
    }

    private func press(_ service: Service, _ act: Service.Act) {
        if act.asks { withAnimation(Move.small) { asked = act } } else { start(service, act) }
    }

    private func start(_ service: Service, _ act: Service.Act) {
        plop.press(service: service, act)
        if act.id != service.turn?.id { plop.remark(say("\(act.name) 시작했어요")) }
    }

    #if os(macOS)
    @ViewBuilder private func desk(_ service: Service) -> some View {
        SettingGroup {
            Row(say("상태"), sub: service.note) { EmptyView() } tail: { Text(state(service)).type(.sub).foregroundStyle(Tone.muted) }
            if let turn = service.turn {
                SwitchRow(say("켜 두기"), Binding { service.isOn == true } set: { _ in press(service, turn) }).disabled(service.busy != nil)
            }
            SwitchRow(say("꺼지는지 지켜보기"), Binding { service.isWatched } set: { plop.watch(service: service, $0) })
            ForEach(service.rest) { act in
                Row(act.name) { EmptyView() } tail: { GlassButton(say("실행"), size: .small) { press(service, act) }.disabled(service.busy != nil) }
            }
        }
        if let asked {
            AskBox(say("\(asked.name) 할까요?"), yes: say("실행")) {
                self.asked = nil
                start(service, asked)
            } no: { self.asked = nil }
                .padding(.top, 10 - SettingGap.between)
        }
    }

    private func state(_ service: Service) -> String {
        if service.busy != nil { return say("바꾸는 중이에요") }
        return service.down ?? service.isOn.map { $0 ? say("켜져 있어요") : say("꺼져 있어요") } ?? say("상태를 몰라요")
    }
    #else
    @ViewBuilder private func phone(_ service: Service) -> some View {
        SettingGroup(hint: say("1분마다 살펴봐요."), icons: true) {
            if let turn = service.turn {
                SwitchRow(say("켜 두기"), Binding { service.isOn == true } set: { _ in press(service, turn) }, .power)
                    .disabled(service.busy != nil)
                    .confirm(asking(turn), service.isOn == true ? say("끌까요?") : say("켤까요?"), yes: service.turnName) { start(service, turn) }
            }
            SwitchRow(say("꺼지는지 지켜보기"), Binding { service.isWatched } set: { plop.watch(service: service, $0) }, .bell)
            if service.isWatched {
                ValueRow(
                    say("꺼지면"), Binding { service.asksWhenDown } set: { plop.watch(service: service, asks: $0) },
                    [Choice(false, say("알리기만")), Choice(true, say("맡길지 묻기"))], .move)
            }
        }
        if !service.rest.isEmpty {
            SettingGroup(say("동작")) {
                ForEach(service.rest) { act in
                    Row(act.name, action: { press(service, act) }).disabled(service.busy != nil).opacity(service.busy == nil ? 1 : 0.4)
                        .confirm(asking(act), say("\(act.name) 할까요?"), yes: say("실행")) { start(service, act) }
                }
            }
        }
    }

    private func asking(_ act: Service.Act) -> Binding<Bool> { Binding { asked?.id == act.id } set: { if !$0 { asked = nil } } }
    #endif

    private func lead(_ service: Service) -> String {
        let now = if service.busy != nil { say("바꾸는 중이에요.") } else if let down = service.down { "\(down)." } else {
            service.isOn.map { $0 ? say("켜져 있어요.") : say("꺼져 있어요.") } ?? say("상태를 알 수 없어요.")
        }
        return [now, service.note].compactMap(\.self).joined(separator: " ")
    }
}

/// 마지막에 한 동작이 남긴 글.
private struct LastTime: View {
    let last: Service.Past

    var body: some View {
        SettingGroup(say("마지막 기록")) {
            words.lineSpacing(3)
                .foregroundStyle(last.isGood ? Tone.muted : Tone.text)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, pick(Space.row, 16))
                .padding(.vertical, 14)
        } tail: {
            if let at = last.at { Text(at).type(pick(12, 13)).foregroundStyle(Tone.faint) }
        }
    }

    @ViewBuilder private var words: some View {
        if isMac { Text(last.text).font(.system(size: 12, design: .monospaced)) } else { Text(last.text).type(.value) }
    }
}
