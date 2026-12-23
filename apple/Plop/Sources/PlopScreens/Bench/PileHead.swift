import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 묶음의 이름 줄. 누르면 접히고 펴진다. 프로젝트면 이름은 그 방을 열고, 꺾쇠만 접는다.
struct PileHead: View {
    let pile: Bench.Pile
    let board: Board
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @State private var over = false

    var body: some View {
        let isFolded = board.isFolded(pile)
        HStack(spacing: Space.tight) {
            Button(action: open) {
                HStack(spacing: 6) {
                    if room != nil { Glyph(.folder, 13).foregroundStyle(Tone.muted).frame(width: PlopDesign.Mark.slot) }
                    Text(pile.name).type(.sub, .semibold).foregroundStyle(isHere || over ? Tone.strong : Tone.faint).lineLimit(1)
                    Text("\(pile.rows.count)").type(.sub).foregroundStyle(Tone.trace)
                    Spacer(minLength: 0)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            Button { withAnimation(Move.small) { board.fold(pile) } } label: {
                Glyph(.down, 10, .semibold)
                    .foregroundStyle(Tone.trace)
                    .rotationEffect(.degrees(isFolded ? -90 : 0))
                    .frame(width: Extent.touch, height: Extent.touch)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isFolded ? say("펼치기") : say("접기"))
        }
        .padding(.leading, room == nil ? Space.medium : Space.small)
        .frame(minHeight: Extent.touch)
        .padding(.top, Space.small)
        .background { RoundedRectangle(cornerRadius: Round.small, style: .continuous).fill(over ? Tone.hover : .clear) }
        .dropDestination(for: URL.self) { urls, _ in drop(urls) } isTargeted: { over = $0 }
        .accessibilityAddTraits(.isHeader)
    }

    private var room: String? { if case .project(let name) = pile.id { name } else { nil } }
    private var isHere: Bool { room.map { here == .room($0) } ?? false }

    private func open() {
        if let room { go(.room(room)) } else { withAnimation(Move.small) { board.fold(pile) } }
    }

    /// 끌어다 놓으면 그 프로젝트로 옮기거나 고정한다.
    private func drop(_ urls: [URL]) -> Bool {
        let threads = urls.compactMap { Place($0)?.thread }
        guard !threads.isEmpty else { return false }
        switch pile.id {
        case .project(let name): threads.forEach { plop.move(thread: $0, to: name) }
        case .pinned: threads.forEach { plop.pin(thread: $0, true) }
        default: return false
        }
        return true
    }
}
