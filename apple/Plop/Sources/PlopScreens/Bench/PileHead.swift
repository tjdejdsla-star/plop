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
        face
            .background { RoundedRectangle(cornerRadius: Round.small, style: .continuous).fill(over ? Tone.hover : .clear) }
            .dropDestination(for: URL.self) { urls, _ in drop(urls) } isTargeted: { over = $0 }
            .accessibilityAddTraits(.isHeader)
    }

    private var room: String? { if case .project(let name) = pile.id { name } else { nil } }
    private var isHere: Bool { room.map { here == .room($0) } ?? false }

    #if os(macOS)
    private var face: some View {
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
            Button(action: fold) { chevron(10, Tone.trace).frame(width: Extent.touch, height: Extent.touch).contentShape(Rectangle()) }
                .buttonStyle(.plain)
                .accessibilityLabel(board.isFolded(pile) ? say("펼치기") : say("접기"))
        }
        .padding(.leading, room == nil ? Space.medium : Space.small)
        .frame(minHeight: Extent.touch)
        .padding(.top, Space.small)
    }
    #else
    private var face: some View {
        HStack(spacing: 0) {
            if room == nil {
                Button(action: fold) {
                    HStack(spacing: 6) {
                        name
                        chevron(11, Tone.faint)
                    }
                    .frame(maxWidth: .infinity, minHeight: Extent.touch, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .accessibilityValue(board.isFolded(pile) ? say("접힘") : say("펼침"))
            } else {
                Button(action: open) { name.frame(minHeight: Extent.touch).contentShape(Rectangle()) }
                Button(action: fold) { chevron(11, Tone.faint).frame(width: Extent.touch, height: Extent.touch, alignment: .leading).contentShape(Rectangle()) }
                    .padding(.leading, 6)
                    .accessibilityLabel(board.isFolded(pile) ? say("펼치기") : say("접기"))
                Spacer(minLength: 0)
            }
        }
        .buttonStyle(DimStyle())
        .padding(.leading, Space.medium)
    }

    private var name: some View { PileName(name: title, count: pile.rows.count) }

    /// 머리만 보고도 무엇이 모였는지 알게 적는다.
    private var title: String {
        switch pile.id {
        case .pinned: say("고정됨")
        case .phase(.done): say("지난 스레드")
        default: pile.name
        }
    }
    #endif

    private func chevron(_ size: CGFloat, _ tone: Color) -> some View {
        Glyph(.down, size, .semibold).foregroundStyle(tone).rotationEffect(.degrees(board.isFolded(pile) ? -90 : 0))
    }

    private func fold() { withAnimation(Taste.isMac ? Move.small : .snappy(duration: 0.25)) { board.fold(pile) } }

    private func open() { if let room { go(.room(room)) } else { fold() } }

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

/// 아이폰의 묶음 이름: "내 차례 · 7"
struct PileName: View {
    let name: String
    let count: Int

    var body: some View { Text("\(name) · \(count)").type(.sub, .medium).foregroundStyle(Tone.faint).lineLimit(1) }
}
