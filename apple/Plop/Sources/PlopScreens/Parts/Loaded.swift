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

    public init(
        _ shelf: Shelf<Value>, @ViewBuilder content: @escaping (Value) -> Content, @ViewBuilder wait: () -> Wait = { SkeletonRows() }
    ) {
        self.shelf = shelf
        self.content = content
        self.wait = wait()
    }

    public var body: some View {
        Group {
            if let value = shelf.value {
                content(value)
            } else if let fault = shelf.fault {
                Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { shelf.refresh() } }
            } else {
                wait
            }
        }
        .task(id: ObjectIdentifier(shelf)) { await shelf.watch() }
    }
}
