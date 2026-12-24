#if os(macOS)
import PlopDesign
import SwiftUI

/// 창 위에 뜨는 "새 프로젝트". 만든 이름을 알려 주고, 그만두면 nil.
public struct ProjectMaker: View {
    private let done: (String?) -> Void

    public init(done: @escaping (String?) -> Void) { self.done = done }

    public var body: some View { NewProject(isFirst: false, done: done) }
}
#endif
