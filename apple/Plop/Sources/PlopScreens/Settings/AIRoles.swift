import PlopData
import PlopDesign
import PlopStore
import SwiftUI

#if os(iOS)
/// 역할 하나를 맡을 AI 들과 그 차례. 줄을 누르면 그 자리에서 차례를 바꾸고 뺀다.
struct RolePage: View {
    let role: Engines.Role
    @Environment(Plop.self) private var plop
    @State private var opened: String?

    var body: some View {
        SettingPage(title, lead: lead) {
            SettingLoaded(plop.settings.engines, failed: say("AI 설정을 불러오지 못했어요.")) { engines in
                let seats = engines.roles[role] ?? []
                SettingGroup(say("쓰는 차례"), icons: true) {
                    ForEach(Array(seats.enumerated()), id: \.element.engine) { at, seat in
                        SeatRow(
                            seat: seat, engine: engines.engine(seat), at: at, count: seats.count, isOpen: opened == seat.engine,
                            open: { withAnimation(Move.small) { opened = opened == seat.engine ? nil : seat.engine } },
                            change: { plop.change(role: role, seats, at, $0) }
                        )
                    }
                }
                let free = engines.all.filter { engine in !seats.contains { $0.engine == engine.id } }
                if !free.isEmpty {
                    SettingGroup(say("쓰지 않음"), icons: true) {
                        ForEach(free) { engine in
                            Row(engine.name, sub: engine.about(nil), action: { plop.set(role: role, seats + [Engines.Seat(engine: engine.id)]) }) {
                                Glyph(.plus, 13, .semibold).foregroundStyle(Tone.faint).frame(width: PlopDesign.Mark.slot)
                            } tail: { EngineDot(engine.ai.dot, side: 8).opacity(0.45).accessibilityHidden(true) }
                            .accessibilityHint(say("차례 맨 뒤에 더해요"))
                        }
                    }
                }
            }
        }
        .animation(Move.small, value: plop.settings.engines.value?.roles[role]?.map(\.engine))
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
}

/// 맡은 AI 하나.
private struct SeatRow: View {
    let seat: Engines.Seat
    let engine: PlopData.Engine?
    let at: Int
    let count: Int
    let isOpen: Bool
    let open: () -> Void
    let change: (SeatChange) -> Void

    var body: some View {
        VStack(spacing: 0) {
            Row(engine?.name ?? seat.engine, sub: engine?.about(seat) ?? seat.words(engine), action: open) {
                Text("\(at + 1)").type(.sub, .semibold).foregroundStyle(Tone.faint).frame(width: PlopDesign.Mark.slot)
            } tail: {
                EngineDot((engine?.ai ?? .local).dot, side: 8).accessibilityHidden(true)
            }
            .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
            .contextMenu { RoleLines(seat: seat, engine: engine) { change(.seat($0)) } }
            if isOpen { acts.transition(.opacity.combined(with: .offset(y: -6))) }
        }
    }

    private var acts: some View {
        HStack(spacing: 8) {
            PillButton(say("앞으로")) { change(.move(-1)) }.disabled(at == 0)
            PillButton(say("뒤로")) { change(.move(1)) }.disabled(at == count - 1)
            Spacer(minLength: 0)
            PillButton(say("빼기")) { change(.leave) }
        }
        // 아이폰의 줄은 화면 가장자리의 여백 안에 있어 그만큼 뺀다
        .padding(.leading, pick(48, 30))
        .padding(.trailing, pick(12, -6))
        .padding(.bottom, 8)
    }
}

private extension PlopData.Engine {
    /// 맡기는 모델과 무엇을 잘하는지. 지금 맡지 못하면 그 까닭.
    @MainActor func about(_ seat: Engines.Seat?) -> String? {
        guard isUsable else { return say("지금은 쓸 수 없어요") }
        if let until = restsUntil { return say("한도를 다 씀 · \(Moment.next(until))부터") }
        let picked = seat?.words(self), skills = good.isEmpty ? nil : good.prefix(3).joined(separator: ", ")
        let told = [picked, ai == .local ? say("이 Mac 에서 돌아 한도 없음") : skills].compactMap(\.self)
        return told.isEmpty ? nil : told.joined(separator: " · ")
    }
}

private extension Engines.Seat {
    /// 고른 모델과 노력. 알아서 하게 두었으면 없다.
    func words(_ engine: PlopData.Engine?) -> String? {
        let told = [engine?.models.first { $0.id == model }?.name ?? model, effort?.name].compactMap(\.self)
        return told.isEmpty ? nil : told.joined(separator: " · ")
    }
}
#else
/// 역할 하나의 AI 들. 차례는 "정한 순서"일 때만 뜻이 있어 그때만 보인다.
struct RoleBox: View {
    let role: Engines.Role
    let engines: Engines
    @Environment(Plop.self) private var plop

    var body: some View {
        let seats = engines.roles[role] ?? []
        let isOrdered = engines.choosing == .order
        SettingGroup(role.name) {
            ForEach(Array(seats.enumerated()), id: \.element.engine) { at, seat in
                RoleRow(name: engines.engine(seat)?.name ?? seat.engine, dot: (engines.engine(seat)?.ai ?? .local).dot, at: at, count: seats.count, isOrdered: isOrdered) {
                    plop.change(role: role, seats, at, $0)
                }
                .contextMenu { RoleLines(seat: seat, engine: engines.engine(seat)) { plop.change(role: role, seats, at, .seat($0)) } }
            }
            ForEach(engines.all.filter { engine in engine.isUsable && !seats.contains { $0.engine == engine.id } }) { engine in
                RoleRow(name: engine.name, dot: engine.ai.dot, at: nil, count: seats.count, isOrdered: isOrdered) { _ in
                    plop.set(role: role, seats + [Engines.Seat(engine: engine.id)])
                }
            }
        }
        .here("role.\(role.rawValue)")
    }
}

/// 맡은 AI 와 맡지 않은 AI 의 한 줄. 손을 올리면 차례를 바꾸는 화살표가 나온다.
private struct RoleRow: View {
    let name: String
    let dot: PlopDesign.Engine
    /// 맡지 않았으면 nil.
    let at: Int?
    let count: Int
    let isOrdered: Bool
    let change: (SeatChange) -> Void
    @State private var isOver = false

    var body: some View {
        HStack(spacing: 10) {
            if isOrdered { Text(at.map { "\($0 + 1)" } ?? "").type(12, .semibold).foregroundStyle(Tone.faint).frame(width: 12, alignment: .leading) }
            EngineDot(dot, side: 7).accessibilityHidden(true)
            Text(name).type(.row, .medium).foregroundStyle(Tone.text).lineLimit(1).opacity(at == nil ? 0.45 : 1)
            Spacer(minLength: 4)
            if isOver, isOrdered, let at {
                HStack(spacing: 0) {
                    arrow(180, say("앞으로"), at > 0) { change(.move(-1)) }
                    arrow(0, say("뒤로"), at < count - 1) { change(.move(1)) }
                }
                .transition(.opacity)
            }
            Knob(name, Binding { at != nil } set: { _ in change(.leave) })
        }
        .padding(.horizontal, Space.row)
        .frame(minHeight: 41)
        .contentShape(Rectangle())
        .onHover { over in withAnimation(.easeOut(duration: 0.12)) { isOver = over } }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(name)
        .accessibilityAction(named: say("앞으로")) { if isOrdered, let at, at > 0 { change(.move(-1)) } }
        .accessibilityAction(named: say("뒤로")) { if isOrdered, let at, at < count - 1 { change(.move(1)) } }
    }

    private func arrow(_ turn: Double, _ words: String, _ isOn: Bool, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Glyph(.down, 10, .semibold).rotationEffect(.degrees(turn)).foregroundStyle(isOn ? Tone.muted : Tone.trace).frame(width: 22, height: 26).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!isOn)
        .help(words)
        .accessibilityLabel(words)
    }
}
#endif

/// 맡은 자리 하나를 바꾸는 일.
enum SeatChange { case seat(Engines.Seat), move(Int), leave }

private extension Engines {
    func engine(_ seat: Seat) -> PlopData.Engine? { all.first { $0.id == seat.engine } }
}

private extension Plop {
    func change(role: Engines.Role, _ seats: [Engines.Seat], _ at: Int, _ what: SeatChange) {
        var new = seats
        guard new.indices.contains(at) else { return }
        switch what {
        case .seat(let seat): new[at] = seat
        case .move(let by) where new.indices.contains(at + by): new.swapAt(at, at + by)
        case .move: return
        case .leave where new.count < 2: return _ = tell(say("AI 가 하나는 있어야 해요"))
        case .leave: new.remove(at: at)
        }
        set(role: role, new)
    }
}

/// 그 자리에 앉은 AI 의 모델과 노력. 길게 누르면(Mac 은 오른쪽 단추) 나온다.
private struct RoleLines: View {
    let seat: Engines.Seat
    let engine: PlopData.Engine?
    let change: (Engines.Seat) -> Void

    var body: some View {
        if let engine, !engine.models.isEmpty {
            Menu(say("모델")) {
                ChoiceLines(seat.model, [Choice(nil, say("모델은 알아서"))] + engine.models.map { Choice($0.id, $0.name, sub: $0.title == $0.name ? nil : $0.title) }) { id in
                    let efforts = engine.models.first { $0.id == id }?.efforts ?? []
                    // 새 모델이 그 정도로 공들이지 못하면 알아서 하게 둔다
                    change(Engines.Seat(engine: seat.engine, model: id, effort: seat.effort.flatMap { efforts.contains($0) ? $0 : nil }))
                }
            }
            if let model = engine.models.first(where: { $0.id == seat.model }), !model.efforts.isEmpty {
                Menu(say("노력")) {
                    ChoiceLines(seat.effort, [Choice(nil, say("노력은 알아서"))] + model.efforts.map { Choice($0, $0.name) }) {
                        change(Engines.Seat(engine: seat.engine, model: seat.model, effort: $0))
                    }
                }
            }
        }
    }
}
