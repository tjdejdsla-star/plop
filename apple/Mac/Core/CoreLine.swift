import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 본체가 꺼져 있을 때의 까닭과 고치는 단추 하나. 잘 돌고 있으면 아무것도 놓지 않는다.
struct CoreLine: View {
    @Environment(Keeper.self) private var keeper: Keeper?
    @Environment(Updater.self) private var updater: Updater?

    var body: some View {
        if let keeper, let trouble = CoreTrouble(keeper) {
            Card(pad: Space.medium) {
                VStack(alignment: .leading, spacing: Space.small) {
                    Text(trouble.title).type(.row, .semibold).foregroundStyle(Tone.strong)
                    Text(trouble.words).type(.sub).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
                    GlassButton(trouble.label, nil, .main, size: .small, action: trouble.fix)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        } else if let updater, case .found(let new) = updater.state, updater.canSwap {
            HStack(spacing: Space.small) {
                Text(say("새 판 \(new.version.description)")).type(.sub, .medium).foregroundStyle(Tone.text)
                Spacer(minLength: Space.small)
                GlassButton(say("업데이트"), size: .small) { Task { await updater.take() } }
            }
            .padding(.leading, Space.tight)
        }
    }
}

/// 본체가 켜지지 않은 까닭을 사람의 말로.
struct CoreTrouble {
    let title: String
    let words: String
    let label: String
    let fix: () -> Void

    /// 켜져 있거나 켜는 중이면 nil.
    init?(_ keeper: Keeper) {
        switch keeper.state {
        case .on, .starting: return nil
        case .needsConsent:
            title = say("백그라운드 실행을 켜 주세요")
            words = say("창을 닫아도 맡긴 일을 이어서 하려면 필요해요. 시스템 설정에서 plop 을 켜면 바로 시작해요.")
            label = say("시스템 설정 열기")
            fix = { keeper.openSettings() }
        case .misplaced:
            title = say("응용 프로그램 폴더로 옮겨 주세요")
            words = say("지금 자리에서 켜면 다음에 켤 때 plop 을 찾을 수 없어요. 옮긴 뒤에 다시 열어 주세요.")
            label = say("Finder 에서 보기")
            fix = { NSWorkspace.shared.activateFileViewerSelecting([Bundle.main.bundleURL]) }
        case .stuck(let why):
            title = say("plop 이 켜지지 않았어요")
            words = why
            label = say("다시 켜기")
            fix = { Task { await keeper.restart() } }
        }
    }
}
