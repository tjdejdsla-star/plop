import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 결과 한 장. 대화 속에서도 결과 화면에서도 같은 것을 그린다.
///
///     ResultCard(finish, in: thread)
public struct ResultCard: View {
    private let finish: Finish
    private let thread: Int?
    @Environment(\.go) private var go

    public init(_ finish: Finish, in thread: Int? = nil) {
        self.finish = finish
        self.thread = thread
    }

    public var body: some View {
        Card(pad: Space.large) {
            VStack(alignment: .leading, spacing: Space.small) {
                if let head = finish.head { Text(head).type(.row).foregroundStyle(Tone.strong) }
                if let foot = finish.checking ?? finish.foot { Text(foot).type(.sub).foregroundStyle(Tone.faint) }
            }
        }
        .onTapGesture { go(.result(finish.job)) }
    }
}
