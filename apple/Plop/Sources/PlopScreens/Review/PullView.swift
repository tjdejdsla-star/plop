import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 그 일의 PR. 아직 없으면 올리기 앞의 제목과 설명을, 있으면 검사와 댓글과 다음에 할 하나를 보인다.
/// GitHub 에 보내는 것은 모두 사람이 단추를 누를 때만 한다.
struct PullView: View {
    let job: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        let pulls = plop.work.pulls(job: job)
        Leaf(say("PR"), kicker: plop.work.page(job: job).value?.job.title, width: Extent.reading) {
            Group {
                if let now = pulls.value {
                    PullPage(job: job, pulls: now)
                } else if case .refused(404, _) = pulls.fault {
                    PullForm(job: job)
                } else if let fault = pulls.fault {
                    Blank(fault.line, .retry) { GlassButton(say("다시 해 보기"), .retry) { pulls.refresh() } }
                } else {
                    SkeletonRows()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .task(id: ObjectIdentifier(pulls)) { await pulls.watch() }
        } tail: {
            if let pull = pulls.value?.first { PullMenu(job: job, pull: pull) }
        }
        .task { await plop.work.page(job: job).watch() }
    }
}

private struct PullMenu: View {
    let job: Int
    let pull: Pull
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.openURL) private var link

    var body: some View {
        BarMenu(.dots, say("더 보기")) {
            [
                pull.url.map { url in [MenuItem(say("GitHub에서 보기"), .web) { link(url) }] } ?? [],
                [MenuItem(say("바뀐 것 보기"), .text) { go(.changes(job)) }, MenuItem(say("가지와 기록"), .history) { go(.branch(job)) }],
                pull.isOpen ? [MenuItem(say("PR 닫기"), .close) { plop.closePull(job: job) }] : [],
            ]
        }
    }
}

extension Pull {
    var isOpen: Bool { state == .open || state == .draft }

    /// "PR #12 · 검사 3개 통과 · 댓글 1개"
    var headline: String {
        let rest: String? = switch state {
        case .merged: back?.isMerged == true ? say("되돌렸어요") : say("합쳤어요")
        case .closed: say("닫았어요")
        case .draft: [say("초안"), line].compactMap(\.self).joined(separator: " · ")
        case .open: line
        }
        return [say("PR #\(id)"), rest].compactMap(\.self).joined(separator: " · ")
    }
}

// MARK: - 올린 뒤

private struct PullPage: View {
    let job: Int
    let pulls: [Pull]
    @Environment(Plop.self) private var plop

    var body: some View {
        Column(width: Extent.reading, gap: Space.wide) {
            ForEach(pulls) { pull in
                PullTop(job: job, pull: pull)
                if !pull.jobs.isEmpty { PullChecks(job: job, pull: pull) }
                if pull.isOpen { PullSwitches(job: job, pull: pull) }
            }
            Remarks(job: job, isOpen: pulls.contains(where: \.isOpen))
        }
        .bottomBar { if let pull = pulls.first { PullActs(job: job, pull: pull) } }
    }
}

private struct PullTop: View {
    let job: Int
    let pull: Pull
    @State private var editing = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if editing { PullWords(job: job, pull: pull) { editing = false } } else { words }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var words: some View {
        Text(pull.title ?? say("PR #\(pull.id)")).type(.title).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
        Text(pull.headline).type(.row).foregroundStyle(Tone.muted)
        if let way { Text(way).type(.sub).foregroundStyle(Tone.faint) }
        if pull.review == .changes { Text(say("고쳐 달라는 검토가 있어요")).type(.sub).foregroundStyle(Tone.muted) }
        if pull.review == .approved { Text(say("검토에서 좋다고 했어요")).type(.sub).foregroundStyle(Tone.muted) }
        if let back = pull.back, !back.isMerged { Text(say("되돌리는 PR #\(back.number)을 만들어 두었어요")).type(.sub).foregroundStyle(Tone.muted) }
        if let text = pull.text { Text(text).type(.row).foregroundStyle(Tone.text).lineLimit(12).textSelection(.enabled).padding(.top, Space.small) }
        if pull.isOpen { WordButton(say("제목과 설명 고치기"), step: .sub) { editing = true } }
    }

    private var way: String? {
        guard let repo = pull.repo else { return nil }
        guard let branch = pull.branch, let base = pull.base else { return repo }
        return "\(repo) · \(branch) → \(base)"
    }
}

/// 제목과 설명 고치기.
private struct PullWords: View {
    let job: Int
    let pull: Pull
    let close: () -> Void
    @Environment(Plop.self) private var plop
    @State private var title = ""
    @State private var text = ""

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            WordsBox(title: $title, text: $text)
            HStack(spacing: Space.large) {
                Spacer(minLength: 0)
                WordButton(say("취소"), step: .sub, action: close)
                GlassButton(say("고치기"), nil, .main, size: .small) {
                    if Press.take() { plop.editPull(job: job, title: title, text: text) }
                    close()
                }
                .disabled(title.allSatisfy(\.isWhitespace))
            }
        }
        .onAppear { (title, text) = (pull.title ?? "", pull.text ?? "") }
    }
}

/// 제목 한 줄과 설명 여러 줄.
struct WordsBox: View {
    @Binding var title: String
    @Binding var text: String

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Field($title, say("제목"))
            Editor($text, say("설명"), lines: 4...14, step: .row)
                .padding(12)
                .background(Tone.hover, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
        }
    }
}

// MARK: - 검사

private struct PullChecks: View {
    let job: Int
    let pull: Pull
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var link

    var body: some View {
        let why = pull.checks == .fail ? plop.work.whys(job: job).value?.first { $0.id == pull.id }?.text : nil
        VStack(alignment: .leading, spacing: 0) {
            SectionHead(say("검사"), count: pull.jobs.count)
            Rows(icons: true) {
                // 안 된 것을 먼저 본다
                ForEach(pull.jobs.sorted { $0.state.order < $1.state.order }) { check in
                    Row(
                        check.name, sub: check.state == .fail ? why : nil, note: check.state.words, opens: check.url != nil,
                        action: check.url.map { url in { link(url) } }
                    ) { check.state.sign } tail: { EmptyView() }
                }
            }
        }
        .task(id: pull.checks) { if pull.checks == .fail { await plop.work.whys(job: job).watch() } }
    }
}

private extension Pull.Check.State {
    var order: Int {
        switch self {
        case .fail: 0
        case .running: 1
        case .pass: 2
        case .skip: 3
        }
    }

    var words: String {
        switch self {
        case .pass: say("통과")
        case .fail: say("실패")
        case .running: say("도는 중")
        case .skip: say("건너뜀")
        }
    }

    @ViewBuilder var sign: some View {
        switch self {
        case .pass: Glyph(.check, 12, .semibold).foregroundStyle(Tone.strong)
        case .fail: Mark.turn.frame(width: 8, height: 8)
        case .running: Mark.running.frame(width: 10, height: 10)
        case .skip: Glyph(.next, 11).foregroundStyle(Tone.faint)
        }
    }
}

/// 자리를 비운 동안 할 것. 처음에는 꺼져 있다. 고친 것을 저절로 올리지는 않는다.
private struct PullSwitches: View {
    let job: Int
    let pull: Pull
    @Environment(Plop.self) private var plop

    var body: some View {
        Rows {
            // 이미 통과했으면 아래의 합치기 단추가 그 일을 한다
            if pull.checks != .pass || pull.merges {
                SwitchRow(say("통과하면 합치기"), Binding { pull.merges } set: { plop.setPull(job: job, merges: $0) })
            }
            SwitchRow(
                say("실패하면 고치기"), Binding { pull.fixes } set: { plop.setPull(job: job, fixes: $0) },
                sub: say("고친 것은 올리기 전에 물어봐요"))
        }
    }
}

// MARK: - 다음에 할 하나

/// 지금 할 것 하나만 으뜸 단추로. 나머지는 옆의 글이나 위의 "더 보기"에 있다.
private struct PullActs: View {
    let job: Int
    let pull: Pull
    @Environment(Plop.self) private var plop
    @State private var ask: String?
    @State private var busy = false

    var body: some View {
        let items = items
        if ask != nil || !items.isEmpty {
            VStack(alignment: .leading, spacing: Space.small) {
                if let ask {
                    Confirm(ask, yes: say("그래도 합치기"), accept: { merge(showsMail: true) }, no: { self.ask = nil })
                } else {
                    ActRow(items: items).disabled(busy)
                }
            }
            .frame(maxWidth: Extent.reading, alignment: .leading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, Space.small)
        }
    }

    private var items: [ActRow.Item] {
        switch pull.state {
        case .merged: pull.back?.isMerged == true ? [] : [item("revert", say("합친 것 되돌리기"), .near) { plop.revertPull(job: job) }]
        case .closed: [item("reopen", say("다시 열기"), .near) { plop.reopenPull(job: job) }]
        case .open, .draft: open
        }
    }

    private var open: [ActRow.Item] {
        if pull.isBehind {
            return [item("push", say("고친 것 올리기"), .main, push)]
        }
        if pull.checks == .fail {
            return [
                item("fix", say("고치게 하기"), .main) { plop.fixPull(job: job) },
                item("rerun", say("검사 다시 돌리기"), .side) { plop.rerunPull(job: job) },
            ]
        }
        if pull.state == .draft { return [item("ready", say("검토 받기"), .main) { plop.readyPull(job: job) }] }
        return pull.checks == .running ? [item("merge", say("지금 합치기"), .side) { merge(showsMail: false) }] : [item("merge", say("합치기"), .main) { merge(showsMail: false) }]
    }

    private func item(_ id: String, _ label: String, _ role: ActRow.Role, _ run: @escaping () -> Void) -> ActRow.Item {
        .init(id: id, label: label, role: role) { if Press.take() { run() } }
    }

    private func push() {
        busy = true
        Task {
            _ = await plop.openPull(job: job)
            busy = false
        }
    }

    private func merge(showsMail: Bool) {
        (ask, busy) = (nil, true)
        Task {
            ask = await plop.mergePull(job: job, showsMail: showsMail)
            busy = false
        }
    }
}
