import PlopStore
import SwiftUI

public extension View {
    /// 창 어디에 파일을 놓아도 지금 화면의 쓰는 칸에 붙는다. 쓰는 칸이 없는 화면에서는 받지 않는다.
    func takesDrops(at place: Place?) -> some View { modifier(WindowDrop(target: place?.target)) }
}

private struct WindowDrop: ViewModifier {
    let target: Target?
    @Environment(Plop.self) private var plop: Plop?

    func body(content: Content) -> some View {
        content.takesDrops(target.flatMap { target in plop?.pens[target] }, plop)
    }
}

private extension Place {
    /// 그 화면의 쓰는 칸.
    var target: Target? {
        switch self {
        case .home: .home
        case .thread(let id, _): .thread(id)
        case .newThread(let project): .new(project: project)
        case .room(let name, _): .room(name)
        case .result(let id), .job(let id): .job(id)
        case .memo(let id): .memo(id)
        default: nil
        }
    }
}
