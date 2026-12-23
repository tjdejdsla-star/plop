#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 앱의 새 판. 배포한 앱만 스스로 바뀌므로, 직접 지은 앱에서는 지금 판만 보인다.
struct MacNews: View {
    let update: Update
    @State private var isAsking = false
    @Environment(Updater.self) private var updater: Updater?

    var body: some View {
        SettingGroup(say("지금 쓰는 판"), hint: looked) {
            if let updater, updater.canSwap {
                news(updater)
                if let last = updater.last { undo(updater, to: last) }
            } else {
                Row(say("plop 앱")) {} tail: { Text(Bundle.main.version).type(.sub).foregroundStyle(Tone.faint) }
            }
        }
        .here("now")
    }

    private var looked: String? {
        updater.flatMap { $0.canSwap ? $0.looked : nil }.map { say("\(Moment.ago($0)) 확인했어요") }
    }

    @ViewBuilder private func news(_ updater: Updater) -> some View {
        let now = updater.current.description
        switch updater.state {
        case .idle:
            LongRow(say("가장 새 판이에요"), say("지금 판 \(now)")) { look(updater) }
        case .looking:
            LongRow(say("새 판이 있는지 보고 있어요"), say("지금 판 \(now)")) { PlopDesign.Mark.running }
        case .found(let new):
            LongRow(say("새 판이 나왔어요"), say("지금 판 \(now) · 새 판 \(new.version.description)")) {
                GlassButton(say("올리기"), nil, .main, size: .small) { Task { await updater.take() } }
            }
            if !new.notes.isEmpty { UpdateNotes(notes: new.notes) }
        case .taking(let new, let part):
            LongRow(say("새 판 \(new.version.description) 을 받고 있어요"), say("받는 동안 그대로 쓰셔도 돼요")) {
                Text(part.formatted(.percent.precision(.fractionLength(0)))).type(.sub).foregroundStyle(Tone.muted).monospacedDigit()
            }
        case .swapping(let new):
            LongRow(say("새 판 \(new.version.description) 으로 바꾸고 있어요"), say("곧 앱이 다시 켜져요")) { PlopDesign.Mark.running }
        case .failed(let line):
            LongRow(say("새 판을 확인하지 못했어요"), line) { look(updater) }
        }
    }

    private func look(_ updater: Updater) -> some View {
        GlassButton(say("확인하기"), size: .small) { Task { await updater.look(takesPreview: update.isBeta) } }
    }

    private func undo(_ updater: Updater, to last: Version) -> some View {
        LongRow(say("앞 판으로 되돌리기"), say("새 판이 이상할 때만 써요. 기록은 그대로예요")) {
            GlassButton(say("되돌리기"), size: .small) { isAsking = true }.disabled(updater.isBusy)
        }
        .confirm($isAsking, say("앱이 \(last.description) 판으로 다시 켜져요"), yes: say("되돌리기")) { updater.undo() }
    }
}
#endif
