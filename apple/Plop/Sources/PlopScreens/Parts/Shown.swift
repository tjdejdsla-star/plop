import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 자료의 뜻을 디자인의 그림으로.
public extension AI {
    var dot: PlopDesign.Engine {
        switch self {
        case .claude: .claude
        case .codex: .codex
        case .gemini: .gemini
        case .local: .local
        }
    }
}

public extension PlopData.Mark {
    var sign: PlopDesign.Mark {
        switch self {
        case .working: .running
        case .mine: .turn
        case .fresh: .fresh
        case .rest: .waiting
        }
    }
}

/// 방금 한 일을 아래에 잠깐 알린다. 앱의 틀에서 한 번, 되돌리기까지 여기서 한다.
public extension View {
    func words(of plop: Plop) -> some View { modifier(Words(plop: plop)) }
}

private struct Words: ViewModifier {
    let plop: Plop
    @State private var toasts = Toasts()

    func body(content: Content) -> some View {
        content
            .toasts(toasts)
            .onChange(of: plop.word) { _, word in
                guard let word else { return toasts.hide() }
                if let button = word.button {
                    toasts.show(word.text, button.title, isWay: button.isWay, press: button.press)
                } else {
                    toasts.show(word.text, undo: word.kind == .undo ? { plop.undo() } : nil)
                }
            }
    }
}
