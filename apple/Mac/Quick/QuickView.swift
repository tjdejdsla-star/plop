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
            Slip(width: Self.width) { QuickFace(plop: plop, isShown: state.isShown) }
                .frame(maxHeight: .infinity, alignment: .top)
                .takesDrops(at: .home)
                .furnished(by: plop)
                .environment(\.go, Go { show($0) })
        }
    }
}

private struct QuickFace: View {
    let plop: Plop
    let isShown: Bool
    @State private var water = WaterDirector()
    /// 여기서 보낸 말들. 이 말의 답만 여기서 내쉰다.
    @State private var asked: [String] = []
    /// 스레드가 된 마지막 말.
    @State private var landed: Int?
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
        .onChange(of: isShown, initial: true) { turn() }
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
        let id: Int?, isDone: Bool
        init(_ talk: Talk?) { (id, isDone) = (talk?.id, talk?.isDone ?? false) }
    }

    private var isAnswering: Bool { !asked.isEmpty && (plop.home.isThinking || plop.home.answer?.isDone == false) }

    /// 닫혀 있는 동안에는 물을 돌리지 않는다. 다시 열면 지난 답은 치우고 새로 시작한다.
    private func turn() {
        guard isShown else { return water.leave() }
        water.forget()
        landed = nil
        water.sound = Taste.sound()
        water.appear()
    }

    private func sent(_ line: Line) {
        asked.append(line.id)
        landed = nil
        water.sent(line.text)
    }

    private func follow() {
        guard let id = asked.last(where: { plop.landed[$0] != nil }) else { return }
        landed = plop.landed[id]
        asked.removeAll { $0 == id }
        water.isThinking = isAnswering
    }

    private func tell() {
        guard let talk = plop.home.answer, talk.isDone, !talk.text.isEmpty, let mine = asked.first(where: { plop.reply(to: $0)?.id == talk.id }) else { return }
        asked.removeAll { $0 == mine }
        water.answer(talk.text, id: talk.id)
    }
}
