import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 볼 때 가져오는 것 하나를 그린다. 보이는 동안 새것으로 맞춘다.
/// 아직이면 뼈대, 못 가져왔으면 까닭과 다시 하기, 가진 것이 있으면 언제나 그것부터.
///
///     Loaded(plop.memos.page) { page in … }
public struct Loaded<Value: Sendable & Equatable, Content: View, Wait: View>: View {
    private let shelf: Shelf<Value>
    private let content: (Value) -> Content
    private let wait: Wait
    private let lost: String?
    private let asLine: CGFloat?

    /// lost 는 대화 옆의 좁은 칸에서 못 가져왔을 때의 짧은 말. asLine 을 주면 목록과 대화처럼 화면을 갈지 않고 그 자리의 한 줄로 말한다. 값은 양옆의 여백이다.
    public init(
        _ shelf: Shelf<Value>, lost: String? = nil, asLine: CGFloat? = nil,
        @ViewBuilder content: @escaping (Value) -> Content, @ViewBuilder wait: () -> Wait = { SkeletonRows() }
    ) {
        self.shelf = shelf
        self.content = content
        self.wait = wait()
        self.lost = lost
        self.asLine = asLine
    }

    public var body: some View {
        Group {
            if let value = shelf.value {
                content(value)
            } else if let asLine, shelf.fault != nil {
                MissedLine { await shelf.reload() }.padding(.horizontal, asLine).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            } else if let fault = shelf.fault {
                missed(fault)
            } else {
                wait
            }
        }
        .task(id: ObjectIdentifier(shelf)) { await shelf.watch() }
    }

    @ViewBuilder private func missed(_ fault: Fault) -> some View {
        #if os(macOS)
        if let lost { DeskEmpty(lost, .noteSide, say("다시 시도")) { shelf.refresh() } } else { whole(fault) }
        #else
        whole(fault)
        #endif
    }

    private func whole(_ fault: Fault) -> some View {
        Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { shelf.refresh() } }
    }
}
