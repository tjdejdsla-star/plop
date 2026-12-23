import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import PlopWater
import SwiftUI

/// 한 줄 창: 물방울, 그 아래에 내쉬는 답, 쓰는 칸.
struct QuickView: View {
    static let width: CGFloat = 560
    static let room = CGSize(width: width + Slip<EmptyView>.margin * 2, height: 620)

    let state: Quick.State
    let computers: Computers
    /// 이 창을 닫고 큰 창에서 연다.
    let show: (Place?) -> Void

    var body: some View {
        if let plop = computers.plop {
            Slip(width: Self.width) { QuickFace(plop: plop, state: state) }
                .frame(maxHeight: .infinity, alignment: .top)
                .takesDrops(at: .home)
                .furnished(by: plop)
                .environment(\.go, Go { show($0) })
        }
    }
}

private struct QuickFace: View {
    let plop: Plop
    let state: Quick.State
    @State private var water = WaterDirector()
    /// 스레드가 된 마지막 말.
    @State private var landed: Int?
    /// 아직 쓰이는 중인 답.
    @State private var growing: Int?
    @Environment(\.go) private var go

    var body: some View {
        WaterStage(water, paper: Tone.page) {
            VStack(spacing: 0) {
                WaterHome(radius: 26).padding(.vertical, Space.large)
                WaterAnswer { id in HomeSay(plop.home.talk(id), most: 320) }
                    .frame(maxWidth: 480)
                    .padding(.horizontal, Space.side)
                    .padding(.bottom, water.answer == nil ? 0 : Space.medium)
                VStack(spacing: Space.small) {
                    CoreLine().padding(.horizontal, Extent.barSide)
                    if let landed { threadLine(landed) }
                    HomeNotes(plop: plop)
                    WriteBar(.home) { sent($0) }
                }
            }
        }
        .animation(Move.small, value: landed)
        .animation(Move.small, value: water.answer)
        .onChange(of: state.isShown, initial: true) { turn() }
        .onChange(of: isAnswering) { water.isThinking = isAnswering }
        .onChange(of: Said(plop.home.answer)) { tell() }
        .onChange(of: plop.landed) { follow() }
    }

    private func threadLine(_ id: Int) -> some View {
        HStack(spacing: Space.small) {
            Text(say("새 스레드에서 하고 있어요")).type(.sub).foregroundStyle(Tone.muted)
            Spacer(minLength: Space.small)
            GlassButton(say("보기"), size: .small) { go(.thread(id)) }
        }
        .padding(.horizontal, Extent.barSide + Space.medium)
    }

    private struct Said: Equatable {
        let id: Int?, isDone: Bool, size: Int
        init(_ talk: Talk?) { (id, isDone, size) = (talk?.id, talk?.isDone ?? false, talk?.text.utf8.count ?? 0) }
    }

    private var isAnswering: Bool { !state.asked.isEmpty && growing == nil && (plop.home.isThinking || plop.home.answer?.isDone == false) }

    /// 닫혀 있는 동안에는 물을 돌리지 않는다. 다시 열면 지난 답은 치우고 새로 시작한다.
    private func turn() {
        guard state.isShown else { return water.leave() }
        water.forget()
        (landed, growing) = (nil, nil)
        water.sound = Taste.sound()
        water.appear()
    }

    private func sent(_ line: Line) {
        state.asked.append(line.id)
        landed = nil
        water.sent(line.text)
    }

    private func follow() {
        guard let id = state.asked.last(where: { plop.landed[$0] != nil }) else { return }
        landed = plop.landed[id]
        state.asked.removeAll { $0 == id }
        water.isThinking = isAnswering
    }

    private func tell() {
        if growing != nil { grow() }
        guard let talk = plop.home.answer, !talk.text.isEmpty, let mine = state.asked.first(where: { plop.reply(to: $0)?.id == talk.id }) else { return }
        if growing != talk.id, water.answer != talk.id {
            water.answer(talk.text, id: talk.id, isGrowing: !talk.isDone)
            growing = talk.isDone ? nil : talk.id
        }
        if talk.isDone { state.asked.removeAll { $0 == mine } }
    }

    /// 쓰이던 답이 말로 끝나지 않고 일이 되기도 한다. 그때도 거기서 그쳐야 말풍선이 언제까지나 남지 않는다.
    private func grow() {
        guard let id = growing else { return }
        let talk = plop.home.talk(id), isDone = talk?.isDone ?? true
        water.grow(talk?.text ?? "", id: id, isDone: isDone)
        if isDone { growing = nil }
    }
}
