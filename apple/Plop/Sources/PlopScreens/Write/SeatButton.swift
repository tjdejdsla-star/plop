import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 누가 할지 고르는 단추. 고르지 않으면 plop 이 정한다. 고르면 그 AI 의 색 점이 된다.
struct SeatButton: View {
    let pen: Pen
    let plop: Plop
    /// 이 스레드의 권한을 함께 바꾼다. 없으면 이 말의 권한만.
    let thread: Int?
    @State private var open = false
    @State private var over = false

    var body: some View {
        Button { open.toggle() } label: {
            face
                .frame(width: side, height: side)
                .background(over || open ? Tone.chosen : Tone.hover, in: Circle().inset(by: 1))
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .onHover { over = $0 }
        .tip(say("누가 할지"))
        .accessibilityLabel(say("누가 할지"))
        .accessibilityValue(chosen)
        .popup($open) {
            SeatMenu(seat: Bindable(pen).seat, level: Bindable(pen).level, thread: thread, rivals: Bindable(pen).rivals, open: $open)
        }
    }

    private var side: CGFloat {
        #if os(macOS)
        32
        #else
        44
        #endif
    }

    @ViewBuilder private var face: some View {
        if pen.rivals.count > 1 { EngineDots(pen.rivals.compactMap { AI($0)?.dot }) } else { EngineDot(dot, side: pen.seat == nil ? 13 : 11) }
    }

    private var chosen: String {
        guard pen.rivals.count > 1 else { return pen.seat.map(words) ?? say("알아서") }
        let names = pen.rivals.map(words).joined(separator: ", ")
        return say("\(names) 견주기")
    }

    private var dot: PlopDesign.Engine { pen.seat.flatMap { AI(engine: $0.engine, model: $0.model) }?.dot ?? .auto }

    private func words(_ seat: Engines.Seat) -> String {
        [AI(engine: seat.engine, model: seat.model)?.name, seat.model, seat.effort?.name].compactMap(\.self).joined(separator: " · ")
    }
}

/// AI, 모델, 노력, 권한을 고르는 작은 판. 일 하나를 다시 맡길 때도 쓴다.
struct SeatMenu: View {
    @Binding var seat: Engines.Seat?
    @Binding var level: Level?
    var thread: Int?
    /// 새로 맡기는 말이면 여러 AI 를 견줄 수 있다. 이미 한 일을 다시 맡길 때는 없다.
    var rivals: Binding<[Engines.Seat]>?
    @Binding var open: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var page: Page?

    private enum Page: Hashable { case engine(String), level, rivals }

    var body: some View {
        Group {
            switch page {
            case .engine(let id):
                if let engine = plop.settings.engines.value?.all.first(where: { $0.id == id }) {
                    ModelPage(engine: engine, seat: $seat) { page = nil }
                }
            case .level: LevelPage(level: $level, thread: thread) { page = nil }
            case .rivals: if let rivals { RivalPage(rivals: rivals) { page = nil } done: { open = false } }
            case nil: main
            }
        }
        .task { await plop.settings.engines.watch() }
    }

    /// 하나만 고른 것은 견주기가 아니다.
    private var racing: [Engines.Seat] { rivals.map(\.wrappedValue).flatMap { $0.count > 1 ? $0 : nil } ?? [] }

    private func pick(_ new: Engines.Seat?) {
        seat = new
        rivals?.wrappedValue = []
    }

    private var main: some View {
        Panel {
            PanelRow(say("알아서"), sub: say("일에 맞는 AI 를 plop 이 골라요"), chosen: seat == nil && racing.isEmpty) {
                pick(nil)
                open = false
            }
            PanelLine()
            if let engines = plop.settings.engines.value {
                ForEach(engines.all) { engine in if engine.link == .ready, !engine.isHidden { row(engine) } }
                if rivals != nil, engines.canRace {
                    PanelRow(
                        say("여러 AI 로 견주기"), .steps, note: racing.isEmpty ? nil : racing.compactMap { AI($0)?.name }.joined(separator: ", "),
                        chosen: !racing.isEmpty, opens: true
                    ) { page = .rivals }
                }
                PanelRow(say("AI 더 잇기"), .plus) {
                    open = false
                    go(.settings(.ai))
                }
            } else {
                SkeletonRows(4, tall: false)
            }
            PanelLine()
            PanelRow(say("권한"), .shield, note: levelName, opens: true) { page = .level }
        }
    }

    private func row(_ engine: PlopData.Engine) -> some View {
        let isMine = seat?.engine == engine.id && racing.isEmpty
        return Row(engine.name, sub: engine.restLine ?? engine.whyOff, note: isMine ? seat?.name(in: engine) : nil, opens: engine.canWork) {
            if !isMine { pick(Engines.Seat(engine: engine.id)) }
            page = .engine(engine.id)
        } lead: {
            EngineDot(engine.ai.dot).frame(width: PlopDesign.Mark.slot)
        } tail: {
            if isMine { Glyph(.check, 12, .semibold).foregroundStyle(Tone.strong) }
        }
        .accessibilityAddTraits(isMine ? .isSelected : [])
        .disabled(!engine.canWork)
        .opacity(engine.canWork ? 1 : 0.45)
    }

    private var levelName: String {
        level?.name ?? thread.flatMap { plop.settings.permission.value?.threads[$0] }?.name ?? say("정해 둔 대로")
    }
}

extension Engines.Seat {
    func name(in engine: PlopData.Engine) -> String? {
        let name = model.flatMap { id in engine.models.first { $0.id == id }?.name ?? id }
        let words = [name, effort?.name].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }
}

private struct ModelPage: View {
    let engine: PlopData.Engine
    @Binding var seat: Engines.Seat?
    let back: () -> Void

    var body: some View {
        Panel(engine.name, back: back) {
            PanelRow(say("모델은 알아서"), chosen: seat?.model == nil) { seat = Engines.Seat(engine: engine.id) }
            ForEach(engine.models) { model in
                PanelRow(model.name, sub: model.title ?? model.note, chosen: seat?.model == model.id) {
                    let kept = seat?.effort.flatMap { model.efforts.contains($0) ? $0 : nil }
                    seat = Engines.Seat(engine: engine.id, model: model.id, effort: kept)
                }
            }
            if let efforts, !efforts.isEmpty {
                PanelLine()
                Text(say("노력")).type(.sub, .semibold).foregroundStyle(Tone.faint).padding(.horizontal, 10).padding(.top, 4)
                PanelRow(say("알아서"), chosen: seat?.effort == nil) { seat?.effort = nil }
                ForEach(efforts, id: \.self) { effort in PanelRow(effort.name, chosen: seat?.effort == effort) { seat?.effort = effort } }
            }
        }
    }

    private var efforts: [Effort]? { engine.models.first { $0.id == seat?.model }?.efforts }
}

/// 얼마나 스스로 하게 둘지. 넓은 단계는 그 자리에서 한 번 더 묻는다.
struct LevelPage: View {
    @Binding var level: Level?
    /// 스레드가 있으면 이 스레드에 남겨 다음 말에도 쓴다.
    var thread: Int?
    let back: () -> Void
    @Environment(Plop.self) private var plop
    @State private var asking: Level?

    var body: some View {
        Panel(say("권한"), back: back) {
            PanelRow(say("정해 둔 대로"), sub: plop.settings.permission.value?.level.name, chosen: now == nil) { set(nil) }
            PanelLine()
            ForEach(Level.allCases, id: \.self) { item in
                if asking == item {
                    Confirm(say("\(item.name)로 두면 묻지 않고 해요"), yes: say("바꾸기")) { set(item) } no: { asking = nil }.padding(.horizontal, 10)
                } else {
                    PanelRow(item.name, sub: item.line, chosen: now == item) {
                        if item >= .auto, now != item { asking = item } else { set(item) }
                    }
                }
            }
        }
        .task { await plop.settings.permission.watch() }
    }

    private var now: Level? { level ?? thread.flatMap { plop.settings.permission.value?.threads[$0] } }

    private func set(_ new: Level?) {
        if let thread { plop.set(level: new, for: .thread(thread)) } else { level = new }
        back()
    }
}
