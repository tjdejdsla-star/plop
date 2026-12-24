import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 결과 한 장. 대화 속에서도 결과 화면에서도 같은 것을 그린다.
///
///     ResultCard(finish, in: thread)      대화 안. "고칠 곳 말하기"가 그 대화의 쓰는 칸을 연다
public struct ResultCard: View {
    private let finish: Finish
    private let thread: Int?

    public init(_ finish: Finish, in thread: Int? = nil) {
        self.finish = finish
        self.thread = thread
    }

    public var body: some View {
        Card(pad: Space.large) { ResultFace(finish: finish, thread: thread, isPage: false) }
    }
}

/// 결과 카드의 속. 결과 화면은 판 없이 이것을 그대로 놓는다.
struct ResultFace: View {
    let finish: Finish
    let thread: Int?
    /// 결과 화면 안인가. 그러면 "크게 보기"가 필요 없고 과정이 따로 놓인다.
    let isPage: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            if isPage { words } else { Button { go(.result(finish.job)) } label: { words }.buttonStyle(DimStyle()) }
            let outcome = plop.work.outcome(of: finish.job)
            let tiles = tiles(outcome)
            let rows = rows(outcome, without: tiles)
            // 결과 화면에서는 시안과 글이 그 자리에 펼쳐진다. 같은 것을 두 번 보이지 않는다
            let isPicking = isPage && outcome?.drafts != nil
            if !tiles.isEmpty, !isPicking { ShowStrip(shows: tiles, bleed: isPage ? Space.side : Space.large) }
            if isPage, let drafts = outcome?.drafts { DraftPicker(drafts: drafts, job: finish.job) }
            if isPage, let doc = finish.shown(outcome).first(where: { $0.kind == .doc }) { DocInline(show: doc) }
            if !finish.preview.isEmpty, !isPage { preview }
            if !rows.isEmpty, !isPicking { VStack(alignment: .leading, spacing: 0) { ForEach(rows) { $0 } } }
            ForEach(finish.lines) { LineRow(line: $0, job: finish.job, thread: thread) }
            // 시안이 바로 위에 펼쳐져 있으면 그것을 보러 가는 단추는 군더더기다
            let next = isPicking ? finish.next.filter { if case .check = $0.act { false } else { true } } : finish.next
            if !next.isEmpty { NextRow(finish: finish, next: next, thread: thread) }
            ResultFoot(finish: finish, thread: thread, isPage: isPage)
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            Text(finish.head ?? finish.title ?? say("끝났어요")).type(isPage ? .body : .row).foregroundStyle(Tone.strong)
            if let missed = finish.missed { Text(say("못 한 것 · \(missed)")).type(.sub).foregroundStyle(Tone.muted) }
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }

    /// 그림으로 보일 것. 파일에만 이름이 적혀 있으면 옮겨 적는다.
    private func tiles(_ outcome: Outcome?) -> [Show] {
        finish.shown(outcome).filter(\.isPicture).map { show in
            var show = show
            show.name = show.name ?? finish.files.first(where: show.holds)?.name
            return show
        }
    }

    /// 그림이 없는 것과 파일은 줄로. 위에 그림으로 보인 것은 다시 적지 않는다.
    private func rows(_ outcome: Outcome?, without tiles: [Show]) -> [FileRow] {
        let shows = finish.shown(outcome)
        let files = finish.files.filter { file in !tiles.contains { $0.holds(file) } }.map { file in
            let known = shows.first { $0.holds(file) }
            return FileRow(icon: file.kind.icon, name: file.name, about: known?.caption, show: Show(file) ?? known)
        }
        let rest = shows.filter { show in
            // 글은 결과 화면에 펼쳐지고, 카드에는 첫 줄들이 보인다
            !show.isPicture && !finish.files.contains(where: show.holds) && !(show.kind == .doc && (isPage || !finish.preview.isEmpty))
        }
        return files + rest.map { FileRow(icon: $0.kind.icon, name: $0.name ?? $0.caption ?? $0.kind.name, about: $0.name == nil ? nil : $0.caption, show: $0) }
    }

    private var preview: some View {
        let text = finish.preview.joined(separator: "\n")
        return Snippet(Writing(Commas.table(text) ?? text), lines: 8) {
            go(finish.shown(plop.work.outcome(of: finish.job)).first { $0.kind == .doc }.map(Place.show) ?? .result(finish.job))
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(Space.medium)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
    }
}

/// 만든 파일 한 줄. 누르면 크게 본다.
private struct FileRow: View, Identifiable {
    let icon: Icon
    let name: String
    let about: String?
    let show: Show?
    @Environment(\.go) private var go

    var id: String { show?.id ?? name }

    var body: some View {
        Button { if let show { go(.show(show)) } } label: {
            HStack(spacing: Space.small) {
                Glyph(icon, 14).foregroundStyle(Tone.muted).frame(width: 18)
                Text(name).type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(1).truncationMode(.middle).layoutPriority(1)
                if let about { Text(about).type(.sub).foregroundStyle(Tone.faint).lineLimit(1) }
                Spacer(minLength: 0)
            }
            .frame(minHeight: Extent.touch)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .disabled(show == nil)
    }
}

private nonisolated extension Show {
    /// 이 파일을 보여 주는 것인가. 본체에 따라 파일의 자리를 주지 않고 이름만 줄 때도 있다.
    func holds(_ file: Made) -> Bool { file.media.map { $0 == media } ?? (file.name == name) }
}

extension Finish {
    /// 카드에 그림을 싣지 않는 본체도 있다. 그때는 끝난 일의 것을 쓴다.
    func shown(_ outcome: Outcome?) -> [Show] { shows.isEmpty ? outcome?.shows ?? [] : shows }
}

nonisolated extension Show.Kind {
    var icon: Icon {
        switch self {
        case .page: .web
        case .image, .pair: .photo
        case .video: .camera
        case .audio: .wave
        case .pdf: .rich
        case .doc: .text
        case .file: .file
        }
    }

    /// 이름이 없을 때 부르는 말.
    var name: String {
        switch self {
        case .page: say("웹 화면")
        case .image: say("그림")
        case .pair: say("바꾸기 전과 뒤")
        case .video: say("영상")
        case .audio: say("소리")
        case .pdf: say("PDF")
        case .doc: say("글")
        case .file: say("파일")
        }
    }
}

/// 결과 아래의 한 줄: 원본에 들어갔는지, 건너뛴 일, PR. 단추가 하나면 같은 줄에, 둘이면 아래에.
struct LineRow: View {
    let line: Finish.Line
    let job: Int
    let thread: Int?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                sign.frame(width: 14).alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + 4 }
                VStack(alignment: .leading, spacing: 1) {
                    Text(line.text).type(.sub, .medium).foregroundStyle(line.state == .off ? Tone.faint : Tone.text)
                    if let sub = line.line { Text(sub).type(.sub).foregroundStyle(Tone.faint) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if line.acts.count == 1 {
                    WordButton(line.acts[0].label, step: .sub) { press(line.acts[0]) }
                } else if let look {
                    WordButton(look.name, .next, step: .sub) { go(look.place) }
                }
            }
            if line.acts.count > 1 {
                ActRow(
                    items: line.acts.enumerated().map { i, act in
                        .init(id: act.id, label: act.label, role: i == 0 ? .main : act.isOnce ? .near : .side) { press(act) }
                    }, size: .small)
            }
        }
    }

    @ViewBuilder private var sign: some View {
        switch line.state {
        case .landed: Glyph(.check, 11, .semibold).foregroundStyle(Tone.strong)
        case .held: PlopDesign.Mark.turn.frame(width: 8, height: 8)
        case .run: PlopDesign.Mark.running.frame(width: 10, height: 10)
        case .off: Glyph(.undo, 11).foregroundStyle(Tone.faint)
        }
    }

    /// 더 볼 것이 있는 줄: 올린 PR, 원본과 겹친 자리.
    private var look: (name: String, place: Place)? {
        if line.id.hasPrefix("pr") { return (say("PR 보기"), .pull(job)) }
        return line.id.hasPrefix("merge") && line.state == .held ? (say("겹친 자리"), .clash(job)) : nil
    }

    private func press(_ act: Need.Act) { if Press.take() { plop.press(act, job: job, thread: thread) } }
}

/// 결과에서 이어서 할 것. 누른 것은 잠기고 "보냈어요"로 바뀐다.
private struct NextRow: View {
    let finish: Finish
    let next: [Next]
    let thread: Int?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.openURL) private var link
    @State private var sent: String?
    @State private var other = false

    var body: some View {
        ActRow(
            items: next.prefix(3).map { next in
                .init(id: next.id, label: sent == next.id ? say("보냈어요") : next.label, role: next.isMain ? .main : .near) { press(next) }
            }, size: .small
        )
        .disabled(sent != nil)
        // 본체가 받지 않았으면 다시 누를 수 있어야 한다
        .onChange(of: plop.word) { _, word in if word?.kind == .fault { sent = nil } }
        .popup($other) { RetryMenu(job: finish.job) }
    }

    private var hand: NextHand { NextHand(finish: finish, thread: thread, plop: plop, go: go, open: link, other: $other) }

    private func press(_ next: Next) {
        guard Press.take() else { return }
        if hand(next) { withAnimation(Move.small) { sent = next.id } }
    }
}

/// 맨 아래: 걸린 시간과 맡은 AI, 바뀐 파일 수, "…". 누르면 과정이 펼쳐진다.
private struct ResultFoot: View {
    let finish: Finish
    let thread: Int?
    let isPage: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.openURL) private var link
    @State private var opened: Bool?
    @State private var more = false
    @State private var other = false

    /// 결과 화면은 설정에서 고른 대로 과정을 펼친 채 연다.
    private var open: Bool { opened ?? (isPage && Taste.opensSteps) }

    var body: some View {
        let outcome = plop.work.outcome(of: finish.job)
        let closed = outcome?.closed?.text
        if closed != nil || hasLine(outcome) {
            VStack(alignment: .leading, spacing: Space.medium) {
                if let closed { Hint(closed) }
                if hasLine(outcome) { line(outcome) }
                if open, let process = finish.process { ProcessFace(process: process) }
            }
        }
    }

    /// 결과 화면에는 "…" 이 위에 있어서, 적을 것이 없으면 줄을 두지 않는다.
    private func hasLine(_ outcome: Outcome?) -> Bool {
        !isPage || finish.foot != nil || finish.process != nil || finish.checking != nil || outcome?.size != nil
    }

    private func line(_ outcome: Outcome?) -> some View {
        HStack(spacing: Space.medium) {
            lead
            if let size = outcome?.size, finish.checking == nil {
                WordButton(size.line, step: .sub) { go(.changes(finish.job)) }.monospacedDigit()
            }
            Spacer(minLength: 0)
            if !isPage { dots }
        }
        .frame(minHeight: 22)
        .padding(.vertical, -Space.tight)
    }

    private var hand: NextHand { NextHand(finish: finish, thread: thread, plop: plop, go: go, open: link, other: $other) }

    /// 결과 화면은 맨 위에 맡은 AI 를 적는다. 아래에서 다른 이름으로 또 부르지 않는다.
    private var foot: String? { isPage ? finish.foot?.components(separatedBy: " · ").first : finish.foot }

    @ViewBuilder private var lead: some View {
        if let checking = finish.checking {
            HStack(spacing: Space.tight) {
                PlopDesign.Mark.running
                Text(checking).type(.sub).foregroundStyle(Tone.muted)
            }
        } else if finish.process != nil {
            WordButton(foot ?? say("과정 보기"), .down, step: .sub) { withAnimation(Move.small) { opened = !open } }
                .accessibilityHint(say("어떻게 했는지 펼쳐요"))
        } else if let foot {
            Text(foot).type(.sub).foregroundStyle(Tone.faint)
        }
    }

    private var dots: some View {
        Button { more.toggle() } label: {
            Glyph(.dots, 14, .semibold).foregroundStyle(Tone.muted).frame(width: Extent.touch, height: Extent.touch).contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(say("더 보기"))
        .padding(.vertical, (22 - Extent.touch) / 2)
        .padding(.trailing, (18 - Extent.touch) / 2)
        .popup($more) { MenuList(menu) }
        .popup($other) { RetryMenu(job: finish.job) }
    }

    private var menu: [[MenuItem]] {
        [
            [MenuItem(say("크게 보기"), .widen) { go(.result(finish.job)) }],
            finish.more.map { next in MenuItem(next.label, next.act.icon) { _ = hand(next) } },
        ]
    }
}

extension Outcome.Size {
    /// "파일 2개 +7 −4"
    var line: String { say("파일 \(files)개 +\(added) −\(removed)") }
}
