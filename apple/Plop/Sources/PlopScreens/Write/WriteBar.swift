import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 쓰는 칸. 모든 화면이 이것 하나를 쓴다. 쓰던 글은 `plop.pens[target]` 에 있어 화면을 옮겨도 남는다.
///
///     .bottomBar { WriteBar(.home) { line in water.sent(line.text) } }
///
/// `WaterStage` 안에 있으면 물방울이 쓰는 것과 목소리를 저절로 듣고, 글이 놓인 자리도 스스로 알린다.
public struct WriteBar: View {
    private let target: Target
    private let hint: String
    private let sent: (Line) -> Void
    @Environment(Plop.self) private var plop
    @Environment(WaterDirector.self) private var water: WaterDirector?

    /// sent 는 보낸 바로 그때 불린다. 말은 이미 가게에 넘어가 있다.
    public init(_ target: Target, _ hint: String? = nil, sent: @escaping (Line) -> Void = { _ in }) {
        self.target = target
        self.hint = hint ?? say("할 일을 적어 주세요")
        self.sent = sent
    }

    public var body: some View {
        @Bindable var pen = plop.pens[target]
        Composer {
            EmptyView()
        } field: {
            Editor($pen.text, hint, focus: $pen.isTyping) { send(pen) }
                .waterField(edges: EdgeInsets(), size: TypeStep.body.size)
        } tail: {
            GlassButton(.send, say("보내기"), .main) { send(pen) }.disabled(pen.text.isEmpty)
        }
        .onChange(of: pen.text) { water?.heard(pen.text) }
    }

    private func send(_ pen: Pen) {
        guard let line = pen.take() else { return }
        plop.send(line)
        sent(line)
    }
}
