import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 어디에 쓰는 말인가.
public nonisolated enum Target: Hashable, Sendable {
    /// 첫 화면. 어디로 갈지는 plop 이 정한다.
    case home
    case thread(Int)
    case room(String)
    /// 그 일이나 결과에 대해서.
    case job(Int)
    case memo(Int)
}

/// 쓰는 칸. 모든 화면이 이것 하나를 쓴다.
///
///     .bottomBar { WriteBar(.home) { line in water.sent(line.text) } }
public struct WriteBar: View {
    private let target: Target
    private let hint: String
    private let sent: (Line) -> Void
    @State private var text = ""
    @Environment(Plop.self) private var plop

    /// sent 는 보낸 바로 그때 불린다. 말은 이미 가게에 넘어가 있다.
    public init(_ target: Target, _ hint: String? = nil, sent: @escaping (Line) -> Void = { _ in }) {
        self.target = target
        self.hint = hint ?? say("할 일을 적어 주세요")
        self.sent = sent
    }

    public var body: some View {
        Composer {
            EmptyView()
        } field: {
            Editor($text, hint) { send() }
        } tail: {
            GlassButton(.send, say("보내기"), .main) { send() }.disabled(text.isEmpty)
        }
    }

    private func send() {
        guard !text.isEmpty else { return }
        var line = Line(text)
        switch target {
        case .home: break
        case .thread(let id): line.thread = id
        case .room(let name): line.project = name
        case .job(let id): line.job = id
        case .memo(let id): line.refs = ["memo:\(id)"]
        }
        plop.send(line)
        sent(line)
        text = ""
    }
}
