import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 어떤 일을 누가 먼저 맡는지.
struct AIRoles: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingLoaded(plop.settings.engines) { engines in
            choosing(engines)
            ForEach([Engines.Role.work, .talk, .plan], id: \.self) { role in RoleGroup(role: role, engines: engines) }
            Hint(say("앞의 AI 가 쉬거나 사용량을 다 쓰면 다음 AI 가 이어서 해요.")).padding(.horizontal, Space.card)
        }
        .task { await plop.settings.accounts.watch() }
    }

    private func choosing(_ engines: Engines) -> some View {
        SettingGroup(say("고르는 법")) {
            PickRow(say("가장 잘할 AI"), say("일마다 잘할 AI 를 골라 맡겨요"), isPicked: engines.choosing == .best) { plop.set(choosing: .best) }
                .here("roles.choosing")
            PickRow(say("정한 순서"), say("아래에 정한 차례대로 맡겨요"), isPicked: engines.choosing == .order) { plop.set(choosing: .order) }
            if engines.choosing == .best {
                ValueRow(
                    say("사용량 아끼기"), Binding { engines.saving } set: { plop.set(saving: $0) },
                    [
                        Choice(.quality, say("끄기"), sub: say("늘 가장 잘하는 모델로")),
                        Choice(.balance, say("균형 있게"), sub: say("쉬운 일은 가벼운 모델로")),
                        Choice(.save, say("많이"), sub: say("되도록 가벼운 모델로")),
                    ]
                )
                .here("roles.saving")
            }
        }
    }
}

/// 역할 하나를 맡은 AI 들.
private struct RoleGroup: View {
    let role: Engines.Role
    let engines: Engines
    @Environment(Plop.self) private var plop
    @State private var isAdding = false

    var body: some View {
        SettingGroup(title, hint: about, icons: true) {
            ForEach(Array(seats.enumerated()), id: \.offset) { at, seat in
                SeatRow(
                    seat: seat, engine: engines.all.first { $0.id == seat.engine }, place: engines.choosing == .order ? at + 1 : nil,
                    moves: moves(at), change: { change(at, $0) })
            }
        } tail: {
            if !free.isEmpty {
                GlassButton(.plus, say("\(title)에 AI 더하기"), size: .small) { isAdding = true }
                    .popup($isAdding) {
                        MenuList(free.map { engine in MenuItem(engine.name) { plop.set(role: role, seats + [Engines.Seat(engine: engine.id)]) } })
                    }
            }
        }
    }

    private var title: String {
        switch role {
        case .work: say("일하기")
        case .talk: say("답하기")
        case .plan: say("나누기")
        }
    }

    private var about: String {
        switch role {
        case .work: say("만들고 고치고 찾아보는 일을 해요")
        case .talk: say("묻는 말에 바로 답해요")
        case .plan: say("큰 일을 나누고 누가 할지 정해요")
        }
    }

    private var seats: [Engines.Seat] { engines.roles[role] ?? [] }
    /// 이어져 있는데 아직 이 역할을 맡지 않은 것.
    private var free: [PlopData.Engine] {
        let out = Set((plop.settings.accounts.value ?? []).filter { $0.state == .signedOut }.map(\.id))
        return engines.all.filter { engine in
            engine.link == .ready && !engine.isHidden && engine.whyOff == nil && !out.contains(engine.id) && !seats.contains { $0.engine == engine.id }
        }
    }

    private func change(_ at: Int, _ seat: Engines.Seat) {
        var new = seats
        guard new.indices.contains(at) else { return }
        new[at] = seat
        plop.set(role: role, new)
    }

    private func moves(_ at: Int) -> [MenuItem] {
        let all = seats
        let swap = { (to: Int) in
            var new = all
            new.swapAt(at, to)
            plop.set(role: role, new)
        }
        var items: [MenuItem] = []
        if at > 0 { items.append(MenuItem(say("앞으로 당기기"), .send) { swap(at - 1) }) }
        if at < all.count - 1 { items.append(MenuItem(say("뒤로 미루기"), .bottom) { swap(at + 1) }) }
        if all.count > 1 {
            items.append(MenuItem(say("이 역할에서 빼기"), .close) { plop.set(role: role, all.enumerated().filter { $0.offset != at }.map(\.element)) })
        }
        return items
    }
}

/// 맡은 AI 하나. 누르면 모델과 노력, 차례를 고른다.
private struct SeatRow: View {
    let seat: Engines.Seat
    let engine: PlopData.Engine?
    let place: Int?
    let moves: [MenuItem]
    let change: (Engines.Seat) -> Void
    @State private var isOpen = false

    var body: some View {
        Row(engine?.name ?? seat.engine, sub: engine.flatMap(off), action: { isOpen = true }) {
            HStack(spacing: Space.small) {
                if let place { Text("\(place)").type(.sub).foregroundStyle(Tone.faint).frame(minWidth: 10) }
                EngineDot((engine?.ai ?? .local).dot).frame(width: Mark.slot).accessibilityHidden(true)
            }
        } tail: {
            HStack(spacing: 5) {
                Text(worker).type(.sub).foregroundStyle(isOpen ? Tone.strong : Tone.faint).lineLimit(1)
                Glyph(.choose, 10, .semibold).foregroundStyle(Tone.trace)
            }
            .popup($isOpen) { MenuList(models, efforts, moves) }
        }
    }

    private var model: PlopData.Engine.Model? { engine?.models.first { $0.id == seat.model } }
    private var worker: String { [model?.name ?? seat.model ?? say("알아서"), seat.effort?.name].compactMap(\.self).joined(separator: " · ") }

    /// 지금은 일을 맡지 못하는 까닭.
    private func off(_ engine: PlopData.Engine) -> String? {
        engine.canWork ? nil : Family(engine: engine, ids: [engine.id], isOn: true).line ?? say("지금은 쓸 수 없어요")
    }

    private var models: [MenuItem] {
        guard let engine, !engine.models.isEmpty else { return [] }
        let free = MenuItem(say("모델은 알아서"), chosen: seat.model == nil) { change(Engines.Seat(engine: seat.engine)) }
        return [free] + engine.models.map { model in
            MenuItem(model.name, sub: model.title == model.name ? nil : model.title, chosen: model.id == seat.model) {
                // 새 모델이 그 정도로 공들이지 못하면 알아서 하게 둔다
                change(Engines.Seat(engine: seat.engine, model: model.id, effort: seat.effort.flatMap { model.efforts.contains($0) ? $0 : nil }))
            }
        }
    }

    private var efforts: [MenuItem] {
        guard let model, !model.efforts.isEmpty else { return [] }
        let free = MenuItem(say("노력은 알아서"), chosen: seat.effort == nil) { change(Engines.Seat(engine: seat.engine, model: seat.model)) }
        return [free] + model.efforts.map { effort in
            MenuItem(say("노력 \(effort.name)"), chosen: effort == seat.effort) { change(Engines.Seat(engine: seat.engine, model: seat.model, effort: effort)) }
        }
    }
}
