import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 창 아래: 작업실이면 지금 도는 일과 새 결과, 오른쪽에 이어짐과 가장 많이 쓴 한도.
struct StatusLine: View {
    let studio: Studio
    @Environment(Plop.self) private var plop

    var body: some View {
        HStack(spacing: 14) {
            if studio.scene.menu == .bench { counts }
            ScreenMark()
            Spacer(minLength: 0)
            reach
            usage
        }
        .buttonStyle(DeskStyle(radius: 6, ink: Tone.faint))
        .type(12)
        .lineLimit(1)
        .padding(.leading, 20)
        .padding(.trailing, 12)
        .frame(height: 26)
    }

    @ViewBuilder private var counts: some View {
        let board = plop.threads.board
        count(.turn, say("내 차례"), plop.work.count) { studio.pick(.turns) }
        // 나무를 하는 중인 것으로 거르고, 다시 누르면 푼다
        count(.running, say("하는 중"), plop.threads.bench.value?.count { $0.phase == .working && !$0.isQueued } ?? 0) { board.only = board.only == .working ? nil : .working }
        count(.fresh, say("새 결과"), board.counts[.fresh] ?? 0) { studio.pick(.turns) }
    }

    @ViewBuilder private func count(_ mark: PlopDesign.Mark, _ words: String, _ number: Int, _ act: @escaping () -> Void) -> some View {
        if number > 0 {
            Button(action: act) {
                HStack(spacing: 6) {
                    mark.frame(width: 12, height: 12)
                    Text("\(words) \(number)").monospacedDigit()
                }
                .statusFace()
            }
        }
    }

    private var reach: some View {
        Button { if plop.reach == .live { studio.go(.settings(.mac)) } else { plop.wake(isNewPath: true) } } label: {
            HStack(spacing: 7) {
                Circle().fill(plop.reach == .away || plop.reach == .unpaired ? Tone.turn : Tone.muted).frame(width: 5, height: 5)
                Text(plop.reach.words)
            }
            .statusFace()
        }
        .help(plop.reach == .live ? "" : say("다시 잇기"))
    }

    private var usage: some View {
        Button { studio.go(.settings(.usage)) } label: {
            HStack(spacing: 6) {
                Text(say("사용량"))
                if let most = plop.settings.usage?.most {
                    EngineDot(most.ai.dot, side: 6)
                    Text(verbatim: "\(Int((most.share * 100).rounded()))%").monospacedDigit()
                }
            }
            .statusFace()
        }
        .help(plop.settings.usage?.lines ?? "")
    }
}

private extension View {
    func statusFace() -> some View { padding(.horizontal, 5).frame(height: 20) }
}

private extension Plop.Reach {
    var words: String {
        switch self {
        case .joining: say("불러오는 중")
        case .live: say("연결됨")
        case .away: say("연결 확인")
        case .unpaired: say("이어져 있지 않아요")
        }
    }
}

extension Usage {
    struct Most {
        let ai: AI
        let name: String
        let share: Double
    }

    /// 가장 많이 찬 한도. 한 모델만 따로 재는 것은 다른 모델로 이어 가면 되므로 세지 않는다.
    var most: Most? {
        guard !isOff else { return nil }
        return plans.flatMap { plan in plan.windows.filter { $0.group == nil }.map { Most(ai: plan.ai, name: $0.name, share: $0.share) } }.max { $0.share < $1.share }
    }

    /// AI 마다 한 줄씩.
    var lines: String {
        plans.filter { !$0.windows.isEmpty }
            .map { plan in "\(plan.name): " + plan.windows.map { "\($0.name) \(Int(($0.share * 100).rounded()))%" }.joined(separator: ", ") }
            .joined(separator: "\n")
    }
}
