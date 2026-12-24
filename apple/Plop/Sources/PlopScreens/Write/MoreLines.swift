import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// `+` 의 "더 보기" 가 여는 시스템 메뉴의 줄들. 늘 쓰지 않는 것은 모두 여기에 있다.
struct MoreLines: View {
    /// 메뉴에 담을 수 없어 판으로 여는 것.
    enum Page: Identifiable { case rivals, issues, goal; var id: Self { self } }

    let pen: Pen
    let plop: Plop
    let chat: OpenChat?
    let starts: [Start]
    /// 하던 일에 바로 끼워 넣을 수 있나.
    let canNow: Bool
    let stop: (() -> Void)?
    let listen: () -> Void
    let shots: () -> Void
    let open: (Page) -> Void
    /// 고르고 나면 이 메뉴를 품은 카드를 닫는다.
    let close: () -> Void
    @Environment(\.go) private var go

    var body: some View {
        if stop != nil || canNow {
            Section {
                if let stop { act(say("멈추기"), .stop, stop) }
                if canNow { pickLine(say("하던 일에 바로 반영"), .move, pen.isNow) { pen.isNow.toggle() } }
            }
        }
        Section {
            act(say("최근 스크린숏"), .mac, shots).disabled(pen.room == 0)
            act(say("붙여 넣기"), .copy) { Clip(pen: pen, plop: plop).takePasteboard() }
            if isMac { act(say("말로 쓰기"), .mic, listen) }
            act(say("가리키기 @"), .link) { type("@") }
            act(say("자주 쓰는 말 /"), .talk) {
                pen.text = "/"
                pen.isTyping = true
            }
        }
        Section {
            pickLine(say("묻기만"), .reply, pen.mode == .ask) { pen.mode = pen.mode == .ask ? .auto : .ask }
            pickLine(say("일로 맡기기"), .work, pen.mode == .task) { pen.mode = pen.mode == .task ? .auto : .task }
            seats
            if pen.target.picksProject { projects }
            if picksMac { macs }
        }
        if plop.settings.depth == .pro {
            Section {
                act(say("이슈와 PR…"), .branch) { open(.issues) }
                origins
                if chat != nil { act(say("끝의 기준…"), .check) { open(.goal) } }
            }
        }
    }

    // MARK: 줄의 꼴

    private func act(_ title: String, _ icon: Icon, _ action: @escaping () -> Void) -> some View {
        Button { run(action) } label: { face(title, icon) }
    }

    private func pickLine(_ title: String, _ icon: Icon? = nil, sub: String? = nil, _ chosen: Bool, _ action: @escaping () -> Void) -> some View {
        MenuPick(title, icon, sub: sub, chosen: chosen) { run(action) }
    }

    private func face(_ title: String, _ icon: Icon) -> some View { Label { Text(title) } icon: { icon.menuImage } }

    private func under<Lines: View>(_ title: String, _ icon: Icon, now: String?, @ViewBuilder _ lines: () -> Lines) -> some View {
        Menu(content: lines) {
            Text(title)
            if let now { Text(now) }
            icon.menuImage
        }
        .menuOrder(.fixed)
    }

    private func run(_ action: () -> Void) {
        close()
        action()
    }

    private func type(_ mark: String) {
        if let last = pen.text.last, !last.isWhitespace { pen.text += " " }
        pen.text += mark
        pen.isTyping = true
    }

    // MARK: 하위 메뉴

    private var seats: some View {
        let engines = plop.settings.engines.value
        let isRacing = pen.rivals.count > 1
        return under(say("맡길 AI"), .spark, now: isRacing ? say("여러 AI 로 견주기") : seatName) {
            pickLine(say("알아서"), sub: say("일에 맞는 AI 를 plop 이 골라요"), pen.seat == nil && !isRacing) { sit(nil) }
            ForEach(engines?.all.filter { $0.link == .ready && !$0.isHidden } ?? []) { engine in
                if engine.canWork {
                    Menu {
                        ModelLines(engine: engine, seat: isRacing ? nil : pen.seat) { seat in run { sit(seat) } }
                    } label: {
                        Text(engine.name)
                        if !isRacing, pen.seat?.engine == engine.id { Text(pen.seat?.name(in: engine) ?? say("고름")) }
                    }
                    .menuOrder(.fixed)
                } else {
                    Button {} label: {
                        Text(engine.name)
                        if let why = engine.restLine ?? engine.whyOff { Text(why) }
                    }
                    .disabled(true)
                }
            }
            Section {
                if engines?.canRace == true { act(say("여러 AI 로 견주기…"), .steps) { open(.rivals) } }
                act(say("AI 더 잇기"), .plus) { go(.settings(.ai)) }
            }
        }
    }

    private var seatName: String? {
        guard let seat = pen.seat else { return nil }
        let engine = plop.settings.engines.value?.all.first { $0.id == seat.engine }
        return [engine?.name ?? seat.engine, engine.flatMap { seat.name(in: $0) }].compactMap(\.self).joined(separator: " · ")
    }

    private func sit(_ seat: Engines.Seat?) {
        pen.seat = seat
        pen.rivals = []
    }

    private var projects: some View {
        under(sayOne("프로젝트"), .project, now: pen.project) {
            pickLine(say("자동"), sub: say("말을 보고 plop 이 정해요"), pen.project == nil) { pen.project = nil }
            Section {
                ForEach(plop.projects.cards.value ?? []) { project in
                    pickLine(project.name, nil, pen.project == project.name) { pen.project = project.name }
                }
            }
        }
    }

    /// 다른 컴퓨터에 맡기면 스레드와 결과도 그 컴퓨터의 plop 에 생긴다.
    private var macs: some View {
        under(say("어느 컴퓨터에서"), .mac, now: pen.macName) {
            pickLine(say("이 컴퓨터"), nil, pen.mac == nil) { pen.mac = nil }
            pickLine(say("덜 바쁜 데서"), sub: say("하는 일이 적은 컴퓨터를 plop 이 골라요"), pen.mac == Line.anyMac) { work(on: Line.anyMac) }
            Section(say("스레드와 결과도 그 컴퓨터에 생겨요")) {
                ForEach(plop.work.peers) { peer in
                    pickLine(peer.name, sub: peer.isOnline ? nil : say("지금 닿지 않아요"), pen.mac == peer.name) { work(on: peer.name) }.disabled(!peer.isOnline)
                }
            }
        }
    }

    /// 고른 폴더는 이 컴퓨터의 것이라 함께 보낼 수 없다.
    private func work(on mac: String) { (pen.mac, pen.folder) = (mac, nil) }

    private var origins: some View {
        under(say("시작하는 곳"), .move, now: pen.start?.name) {
            ForEach(starts) { start in
                pickLine(start.name, sub: start.line, pen.start == start || pen.start == nil && start.isUsual) { pen.start = start.isUsual ? nil : start }
            }
        }
    }

    // MARK: 보일 때

    /// 스레드나 결과에 딸린 말은 그것이 있는 컴퓨터에서만 이어 한다.
    private var picksMac: Bool {
        guard !plop.work.peers.isEmpty else { return false }
        return switch pen.target {
        case .home, .new, .room: true
        default: false
        }
    }
}

/// AI 하나의 모델과 노력.
private struct ModelLines: View {
    let engine: PlopData.Engine
    let seat: Engines.Seat?
    let choose: (Engines.Seat) -> Void

    var body: some View {
        let mine = seat?.engine == engine.id ? seat : nil
        MenuPick(say("모델은 알아서"), chosen: mine != nil && mine?.model == nil) { choose(Engines.Seat(engine: engine.id)) }
        ForEach(engine.models) { model in
            MenuPick(model.name, sub: model.title ?? model.note, chosen: mine?.model == model.id) {
                choose(Engines.Seat(engine: engine.id, model: model.id, effort: mine?.effort.flatMap { model.efforts.contains($0) ? $0 : nil }))
            }
        }
        if let mine, let efforts = engine.models.first(where: { $0.id == mine.model })?.efforts, !efforts.isEmpty {
            Section(say("노력")) {
                MenuPick(say("알아서"), chosen: mine.effort == nil) { choose(Engines.Seat(engine: engine.id, model: mine.model)) }
                ForEach(efforts, id: \.self) { effort in
                    MenuPick(effort.name, chosen: mine.effort == effort) { choose(Engines.Seat(engine: engine.id, model: mine.model, effort: effort)) }
                }
            }
        }
    }
}

extension Pen {
    var macName: String? { mac == Line.anyMac ? say("덜 바쁜 데서") : mac }
}

extension Start {
    /// 고르는 자리에 적는 이름.
    var name: String {
        switch way {
        case .fresh: say("새 가지에서")
        case .direct: say("원본에서 바로")
        case .reuse(_, let branch): title ?? branch ?? say("앞의 일에 이어서")
        }
    }

    var line: String? {
        switch way {
        case .fresh: say("원본은 그대로 두고 따로 고쳐요")
        case .direct: say("가지를 만들지 않아요")
        case .reuse(_, let branch): branch
        }
    }
}
