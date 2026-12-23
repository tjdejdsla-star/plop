import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 오른쪽 살펴보기 칸: 결과 미리보기, 바뀐 것, 작업 폴더, 터미널. 그 위에 연 것이 있으면 그것을 보인다.
struct AsidePane: View {
    let studio: Studio
    let part: Aside.Part?
    @Environment(Plop.self) private var plop

    var body: some View {
        let look = studio.aside.look(studio.thread)
        VStack(spacing: 0) {
            if let thread = studio.thread { head(thread, isOver: !look.stack.isEmpty) }
            if let top = look.stack.last {
                PlaceView(top).id(top)
                    .environment(\.leave, canLeave(look) ? Leave { studio.aside.back(studio.thread) } : nil)
            } else if let thread = studio.thread, let part {
                AsidePart(part: part, thread: thread, latest: studio.aside.latest, terminal: look.terminal).id(part)
                    .environment(\.leave, nil)
            }
        }
        .environment(\.go, Go { studio.goFromAside($0) })
    }

    private func head(_ thread: Int, isOver: Bool) -> some View {
        HStack(spacing: Space.small) {
            Chooser(
                Binding { isOver ? nil : part } set: { if let new = $0 { studio.aside.pick(new, thread) } },
                Aside.Part.allCases.map { Choice($0, $0.title) }
            )
            Spacer(minLength: 0)
            GlassButton(.close, say("살펴보기 닫기"), size: .small, keys: Deed.aside.sign) {
                studio.aside.close(thread)
                studio.keep()
            }
        }
        .padding(.horizontal, Space.medium)
        .padding(.top, Space.small)
        .padding(.bottom, 2)
    }

    /// 뒤에 돌아갈 것이 있을 때만. 스레드 옆이 아니면 뒤로 가는 것이 곧 닫는 것이다.
    private func canLeave(_ look: Aside.Look) -> Bool { look.stack.count > 1 || part != nil || studio.thread == nil }
}

private extension Aside.Part {
    var title: String {
        switch self {
        case .preview: say("미리보기")
        case .changes: say("변경")
        case .files: say("파일")
        case .terminal: say("터미널")
        }
    }
}

private struct AsidePart: View {
    let part: Aside.Part
    let thread: Int
    let latest: Aside.Latest?
    let terminal: String?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        switch part {
        case .preview:
            if let show = latest?.show { ShowView(show).id(show) } else if let latest { ResultView(job: latest.job).id(latest.job) } else { none(.web) }
        case .changes:
            if let latest { ChangesView(job: latest.job).id(latest.job) } else { none(.text) }
        case .files:
            FolderView("", in: "thread:\(thread)")
        case .terminal:
            if let terminal { TerminalView(terminal).id(terminal) } else { start }
        }
    }

    private func none(_ icon: Icon) -> some View {
        Blank(say("아직 결과가 없어요"), icon, sub: say("일이 끝나면 여기에서 볼 수 있어요"))
    }

    @ViewBuilder private var start: some View {
        if let latest {
            Blank(say("터미널에서 이어 하기"), .web, sub: say("일하던 AI 와 그 자리에서 이어서 말해요")) {
                GlassButton(say("터미널 열기"), nil, .main) {
                    Task { if let name = await plop.terminal(job: latest.job) { go(.terminal(name)) } }
                }
            }
        } else {
            Blank(say("아직 결과가 없어요"), .web, sub: say("일이 끝나면 터미널에서 이어 할 수 있어요"))
        }
    }
}
