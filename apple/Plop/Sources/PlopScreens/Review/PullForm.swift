import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 올리기 앞. 제목과 설명은 plop 이 써 두고, 고칠 수 있다. 단추를 누르는 것이 곧 허락이다.
struct PullForm: View {
    let job: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        let draft = plop.work.draft(job: job)
        if case .refused(404, _) = draft.fault {
            none
        } else {
            Loaded(draft) { now in
                if now.places.contains(where: { $0.repo != nil }) { PullDraftForm(job: job, draft: now) } else { none }
            }
        }
    }

    private var none: some View { Blank(say("올릴 것이 없어요"), .link, sub: say("GitHub 저장소에서 코드를 고친 일만 PR로 올릴 수 있어요")) }
}

private struct PullDraftForm: View {
    let job: Int
    let draft: PullDraft
    @Environment(Plop.self) private var plop
    @State private var title: String
    @State private var text: String
    @State private var isDraft = false
    @State private var toParent = true
    @State private var busy = false

    init(job: Int, draft: PullDraft) {
        self.job = job
        self.draft = draft
        _title = State(initialValue: draft.title)
        _text = State(initialValue: draft.text)
    }

    var body: some View {
        let hub = plop.work.gitHub
        Column(width: Extent.reading, gap: Space.wide) {
            if let now = hub.value, now.state != .ready { GitHubCard() }
            VStack(alignment: .leading, spacing: 4) {
                ForEach(draft.places) { place in
                    Text(way(place)).type(.sub).foregroundStyle(Tone.muted)
                    if place.repo == nil { Hint(say("GitHub 저장소가 아니에요"), .info) }
                }
            }
            if parent != nil { Chooser($toParent, [Choice(true, say("원본에 내기")), Choice(false, say("내 저장소에 내기"))]) }
            WordsBox(title: $title, text: $text)
            Rows { SwitchRow(say("초안으로 올리기"), $isDraft, sub: say("아직 봐 달라고 하지 않아요")) }
            if let notice = draft.notice { Hint(notice, .info) }
        }
        .bottomBar {
            HStack(spacing: Space.medium) {
                if busy { ThinkingDots() }
                Spacer(minLength: 0)
                GlassButton(say("PR 만들기"), .send, .main, action: open).disabled(busy || !isReady(hub.value))
            }
            .frame(maxWidth: Extent.reading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, Space.small)
        }
        .watching(hub)
    }

    private var parent: String? { draft.places.compactMap(\.parent).first }

    private func isReady(_ hub: GitHub?) -> Bool {
        hub?.state == .ready && !title.allSatisfy(\.isWhitespace) && draft.places.contains { $0.repo != nil }
    }

    private func way(_ place: PullDraft.Place) -> String {
        let road = [place.branch, place.base].compactMap(\.self).joined(separator: " → ")
        // 옮겨 온 저장소면 어디에 내는지가 고른 것을 따라 바뀐다
        return [(toParent ? place.parent : nil) ?? place.repo ?? place.name, road, say("커밋 \(place.commits)개")].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    private func open() {
        guard Press.take() else { return }
        busy = true
        Task {
            _ = await plop.openPull(job: job, title: title, text: text, isDraft: isDraft, toParent: parent == nil ? nil : toParent)
            busy = false
        }
    }
}
