import PlopDesign
import PlopStore
import SwiftUI

/// 여러 개를 고르는 동안 아래에 뜨는 단추들.
struct PickBar: View {
    let picked: Set<Int>
    let hand: Hand
    @Environment(Plop.self) private var plop

    var body: some View {
        GlassGroup {
            GlassButton(.pin, say("고정")) { finish { picked.forEach { plop.pin(thread: $0, true) } } }
            BarMenu(.move, say("프로젝트로 옮기기")) { projects }
            GlassButton(.archive, say("보관")) { finish { plop.archive(threads: Array(picked)) } }
            GlassButton(.trash, say("지우기")) { finish { plop.delete(threads: Array(picked)) } }
        }
        .disabled(picked.isEmpty)
        .padding(.vertical, Space.small)
        .task { await plop.projects.cards.watch() }
    }

    private var projects: [[MenuItem]] {
        [
            (plop.projects.cards.value ?? []).map { one in MenuItem(one.name, .folder) { move(to: one.name) } },
            [MenuItem(say("프로젝트 없음"), .none) { move(to: nil) }],
        ]
    }

    private func move(to name: String?) { finish { picked.forEach { plop.move(thread: $0, to: name) } } }

    private func finish(_ act: () -> Void) {
        act()
        hand.picked = nil
    }
}
