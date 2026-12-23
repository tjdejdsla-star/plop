import SwiftUI

/// 작성칸의 틀. 유리 판 하나에 왼쪽 단추, 입력칸, 으뜸 단추를 놓는다. 글이 길어지면 위로 자라고 단추는 아래에 남는다.
/// `.bottomBar { Composer { GlassButton(.plus, "더하기") { … } } field: { Editor(…) } tail: { GlassButton(.send, "보내기", .main) { … } } }`
public struct Composer<Lead: View, Middle: View, Tail: View>: View {
    private let lead: Lead
    private let field: Middle
    private let tail: Tail

    public init(@ViewBuilder lead: () -> Lead, @ViewBuilder field: () -> Middle, @ViewBuilder tail: () -> Tail) {
        self.lead = lead()
        self.field = field()
        self.tail = tail()
    }

    public var body: some View {
        GlassPanel(radius: pick(21, 25)) {
            HStack(alignment: .bottom, spacing: pick(8, 5)) {
                HStack(spacing: 0) { lead }
                field.padding(.vertical, pick(5, 8)).frame(minHeight: pick(32, 44))
                HStack(spacing: 0) { tail }
            }
            .padding(pick(5, 3))
        }
        .frame(maxWidth: Extent.home)
        .padding(.horizontal, Extent.barSide)
        .padding(.bottom, pick(12, 6))
    }
}
