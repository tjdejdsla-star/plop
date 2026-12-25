import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 누가 할지 고르는 단추. 고르지 않으면 plop 이 정한다. 고르면 그 AI 의 색 점이 된다.
struct SeatButton: View {
    /// 첫 화면에서 고른 AI 는 앱을 껐다 켜도 남는다.
    static let key = "write.engine"

    let pen: Pen
    let plop: Plop

    var body: some View {
        ComposerMenu(say("맡길 AI"), value: chosen) {
            SeatLines(pen: pen, engines: engines) { choose($0) }
        } face: {
            if pen.rivals.count > 1 { EngineDots(pen.rivals.compactMap { AI($0)?.dot }) } else { EngineDot(dot, side: pick(15, 11), isFlat: true) }
        }
    }

    private var engines: [PlopData.Engine] { plop.settings.engines.value?.all.filter { $0.isUsable && !$0.isHidden } ?? [] }

    private func choose(_ id: String) {
        pen.rivals = []
        if pen.seat?.engine != id { pen.seat = id.isEmpty ? nil : Engines.Seat(engine: id) }
        if pen.target == .home { UserDefaults.standard.set(id.isEmpty ? nil : id, forKey: Self.key) }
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

extension Engines.Seat {
    func name(in engine: PlopData.Engine) -> String? {
        let name = model.flatMap { id in engine.models.first { $0.id == id }?.name ?? id }
        let words = [name, effort?.name].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }
}
