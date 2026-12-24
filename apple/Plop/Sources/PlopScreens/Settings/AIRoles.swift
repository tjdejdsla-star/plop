import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 역할 하나를 맡을 AI 들과 그 차례.
struct RolePage: View {
    let role: Engines.Role
    @Environment(Plop.self) private var plop
    @State private var opened: String?

    var body: some View {
        SettingPage(title, lead: lead) {
            SettingLoaded(plop.settings.engines) { engines in
                let seats = engines.roles[role] ?? []
                SettingGroup(say("쓰는 차례"), icons: true) {
                    ForEach(Array(seats.enumerated()), id: \.element.engine) { at, seat in
                        SeatRow(
                            seat: seat, engine: engines.all.first { $0.id == seat.engine }, at: at, count: seats.count, isOpen: opened == seat.engine,
                            open: { withAnimation(Move.small) { opened = opened == seat.engine ? nil : seat.engine } }, change: { change(seats, at, $0) }
                        )
                    }
                }
                let free = free(engines, seats)
                if !free.isEmpty {
                    SettingGroup(say("쓰지 않음"), icons: true) {
                        ForEach(free) { engine in
                            Row(engine.name, action: { plop.set(role: role, seats + [Engines.Seat(engine: engine.id)]) }) {
                                EngineDot(engine.ai.dot, side: 8).frame(width: PlopDesign.Mark.slot).accessibilityHidden(true)
                            } tail: { Glyph(.plus, 15).foregroundStyle(Tone.muted) }
                        }
                    }
                }
            }
        }
        .task { await plop.settings.accounts.watch() }
    }

    private var title: String {
        switch role {
        case .work: say("일하기를 맡을 AI")
        case .talk: say("답하기를 맡을 AI")
        case .plan: say("나누기를 맡을 AI")
        }
    }

    private var lead: String {
        switch role {
        case .work: say("파일을 만들고 고치는 일. 위에 있는 AI 가 먼저 맡아요.")
        case .talk: say("묻고 답하는 일. 위에 있는 AI 가 먼저 맡아요.")
        case .plan: say("큰 일을 나누고 차례를 정하는 일. 위에 있는 AI 가 먼저 맡아요.")
        }
    }

    /// 이어져 있는데 아직 이 역할을 맡지 않은 것.
    private func free(_ engines: Engines, _ seats: [Engines.Seat]) -> [PlopData.Engine] {
        let out = Set((plop.settings.accounts.value ?? []).filter { $0.state == .signedOut }.map(\.id))
        return engines.all.filter { engine in
            engine.link == .ready && !engine.isHidden && engine.whyOff == nil && !out.contains(engine.id) && !seats.contains { $0.engine == engine.id }
        }
    }

    private func change(_ seats: [Engines.Seat], _ at: Int, _ what: SeatRow.Change) {
        var new = seats
        guard new.indices.contains(at) else { return }
        switch what {
        case .seat(let seat): new[at] = seat
        case .move(let by) where new.indices.contains(at + by): new.swapAt(at, at + by)
        case .move: return
        case .leave: new.remove(at: at)
        }
        plop.set(role: role, new)
    }
}

/// 맡은 AI 하나. 누르면 차례를 바꾸고, 빼고, 모델과 노력을 고르는 단추가 열린다.
private struct SeatRow: View {
    enum Change { case seat(Engines.Seat), move(Int), leave }

    let seat: Engines.Seat
    let engine: PlopData.Engine?
    let at: Int
    let count: Int
    let isOpen: Bool
    let open: () -> Void
    let change: (Change) -> Void
    @State private var isPicking = false

    var body: some View {
        VStack(spacing: 0) {
            Row(engine?.name ?? seat.engine, sub: engine.flatMap(off) ?? worker, action: open) {
                Text("\(at + 1)").type(.sub, .semibold).foregroundStyle(Tone.faint).frame(width: PlopDesign.Mark.slot)
            } tail: {
                EngineDot((engine?.ai ?? .local).dot, side: 8).accessibilityHidden(true)
            }
            .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
            if isOpen { acts.transition(.opacity) }
        }
    }

    private var acts: some View {
        HStack(spacing: 8) {
            GlassButton(say("앞으로"), size: .small) { change(.move(-1)) }.disabled(at == 0)
            GlassButton(say("뒤로"), size: .small) { change(.move(1)) }.disabled(at == count - 1)
            if let engine, !engine.models.isEmpty {
                GlassButton(say("모델"), size: .small) { isPicking = true }.popup($isPicking) { MenuList(models, efforts) }
            }
            Spacer(minLength: 0)
            GlassButton(say("빼기"), size: .small) { change(.leave) }.disabled(count == 1)
        }
        .padding(.leading, Space.row + PlopDesign.Mark.slot + pick(10, 14))
        .padding(.trailing, Space.row)
        .padding(.bottom, 8)
    }

    private var model: PlopData.Engine.Model? { engine?.models.first { $0.id == seat.model } }
    private var worker: String? {
        let words = [model?.name ?? seat.model, seat.effort?.name].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    /// 지금은 일을 맡지 못하는 까닭.
    private func off(_ engine: PlopData.Engine) -> String? {
        engine.canWork ? nil : Family(engine: engine, ids: [engine.id], isOn: true).line ?? say("지금은 쓸 수 없어요")
    }

    private var models: [MenuItem] {
        guard let engine, !engine.models.isEmpty else { return [] }
        let free = MenuItem(say("모델은 알아서"), chosen: seat.model == nil) { change(.seat(Engines.Seat(engine: seat.engine))) }
        return [free] + engine.models.map { model in
            MenuItem(model.name, sub: model.title == model.name ? nil : model.title, chosen: model.id == seat.model) {
                // 새 모델이 그 정도로 공들이지 못하면 알아서 하게 둔다
                change(.seat(Engines.Seat(engine: seat.engine, model: model.id, effort: seat.effort.flatMap { model.efforts.contains($0) ? $0 : nil })))
            }
        }
    }

    private var efforts: [MenuItem] {
        guard let model, !model.efforts.isEmpty else { return [] }
        let free = MenuItem(say("노력은 알아서"), chosen: seat.effort == nil) { change(.seat(Engines.Seat(engine: seat.engine, model: seat.model))) }
        return [free] + model.efforts.map { effort in
            MenuItem(say("노력 \(effort.name)"), chosen: effort == seat.effort) { change(.seat(Engines.Seat(engine: seat.engine, model: seat.model, effort: effort))) }
        }
    }
}
