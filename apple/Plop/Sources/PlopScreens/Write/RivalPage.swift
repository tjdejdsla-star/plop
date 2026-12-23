import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 같은 일을 따로 맡겨 견줄 AI 를 둘에서 넷까지 고른다. 보낸 뒤에는 비워진다.
struct RivalPage: View {
    @Binding var rivals: [Engines.Seat]
    let back: () -> Void
    let done: () -> Void
    @Environment(Plop.self) private var plop
    /// AI 의 모델까지 하나하나 고른다.
    @State private var isFine = false

    var body: some View {
        let engines = plop.settings.engines.value?.usable ?? []
        Panel(say("여러 AI 로 견주기"), back: back) {
            Hint(say("같은 일을 저마다 끝까지 하고, 다 끝나면 하나를 골라요. 사용량도 그만큼 들어요.")).padding(.horizontal, 10).padding(.bottom, 6)
            ForEach(engines) { engine in
                if isFine {
                    ForEach(engine.models) { model in
                        row(Engines.Seat(engine: engine.id, model: model.id), "\(engine.name) \(model.name)", engine)
                    }
                } else {
                    row(Engines.Seat(engine: engine.id), engine.name, engine)
                }
            }
            if engines.contains(where: { $0.models.count > 1 }) {
                PanelLine()
                PanelRow(say("모델까지 고르기"), chosen: isFine) {
                    isFine.toggle()
                    rivals = []
                }
            }
            PanelLine()
            GlassButton(say("이렇게 견주기"), nil, .main, size: .small, wide: true, action: done)
                .disabled(rivals.count < 2)
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
        }
        .onAppear { isFine = rivals.contains { $0.model != nil } || engines.count < 2 }
    }

    private func row(_ seat: Engines.Seat, _ name: String, _ engine: PlopData.Engine) -> some View {
        let isOn = rivals.contains { $0.id == seat.id }
        let isFull = !isOn && rivals.count >= Pen.mostRivals
        return Row(name) {
            if isOn { rivals.removeAll { $0.id == seat.id } } else { rivals.append(seat) }
        } lead: {
            EngineDot(engine.ai.dot).frame(width: PlopDesign.Mark.slot)
        } tail: {
            PickMark(on: isOn)
        }
        .accessibilityAddTraits(isOn ? .isSelected : [])
        .disabled(isFull)
        .opacity(isFull ? 0.45 : 1)
    }
}

extension Engines {
    /// 지금 일을 맡을 수 있는 것들.
    var usable: [PlopData.Engine] { all.filter { $0.canWork && !$0.isHidden } }

    /// 견주려면 서로 다른 둘이 있어야 한다.
    var canRace: Bool { usable.count > 1 || usable.contains { $0.models.count > 1 } }
}

extension AI {
    init?(_ seat: Engines.Seat) { self.init(engine: seat.engine, model: seat.model) }
}
