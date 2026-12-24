import PlopData
import PlopDesign
import PlopStore
import SwiftUI

public extension View {
    /// 앱을 보고 있는 동안 생긴 일(끝남, 멈춤, 새 소식, 한도)을 아래 알림 줄로 말한다. 창 가운데 하나에만 붙인다.
    func tellsHappenings() -> some View { modifier(Happenings()) }
}

private struct Happenings: ViewModifier {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    /// 같은 한도는 앱을 다시 켜도 한 번만 말한다.
    @AppStorage("limit.told") private var limit = ""
    @AppStorage("phone.told") private var hasToldPhone = false
    /// 지금 떠 있는 줄과 그 급한 정도.
    @State private var shown: (word: Int, level: Int)?

    func body(content: Content) -> some View {
        content.onChange(of: plop.happened) { _, new in if let new { tell(new) } }
    }

    private func tell(_ new: Happening) {
        switch new.way {
        case .usage:
            guard let now = plop.work.limit, now.id != limit else { return }
            limit = now.id
        case .phone:
            guard isMac, !hasToldPhone else { return }
            hasToldPhone = true
        case .job, .result, .record, .news, .keep: break
        }
        Task {
            // 되돌리기를 누를 틈은 뺏지 않는다
            for _ in 0..<30 where plop.word?.kind == .undo { try? await Task.sleep(for: .milliseconds(300)) }
            if let shown, plop.word?.id == shown.word, shown.level < new.level { return }
            let place = place(new.way)
            plop.tell(new.words, button(new.way), isWay: place != nil) { if let place { go(place) } else { keep(new.way) } }
            shown = plop.word.map { ($0.id, new.level) }
        }
    }

    private func place(_ way: Happening.Way) -> Place? {
        switch way {
        case .job(let id): .job(id)
        case .result(let id): .result(id)
        case .record: .record
        case .news: .turns
        case .usage: .settings(.usage)
        case .phone: .settings(.phones)
        case .keep: nil
        }
    }

    private func button(_ way: Happening.Way) -> String {
        switch way {
        case .job, .result, .record, .news, .usage: say("보기")
        case .phone: say("잇기")
        case .keep: say("저장해 두기")
        }
    }

    private func keep(_ way: Happening.Way) { if case .keep(let text, let project) = way { plop.keep(habit: text, project: project) } }
}
