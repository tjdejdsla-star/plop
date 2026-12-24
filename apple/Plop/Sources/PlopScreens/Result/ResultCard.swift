import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 결과 한 장: 결론, 못 한 것, 미리보기, 파일, 원본에 들어갔는지, 다음 할 일, 맨 아래 걸린 시간. 대화와 결과 화면이 같은 것을 그린다.
///
///     ResultCard(finish, in: thread)      대화 안. "고칠 곳 말하기"가 그 대화의 쓰는 칸을 연다
public struct ResultCard: View {
    private let finish: Finish
    private let thread: Int?
    /// 결과 화면 안인가. 그러면 "크게 보기"가 필요 없고 과정과 시안이 따로 놓인다.
    private let isPage: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ finish: Finish, in thread: Int? = nil) {
        self.finish = finish
        self.thread = thread
        isPage = false
    }

    /// 결과 화면에 놓을 때.
    init(page finish: Finish) {
        self.finish = finish
        thread = nil
        isPage = true
    }

    public var body: some View {
        let outcome = plop.work.outcome(of: finish.job)
        let foot = ResultFoot(finish: finish, outcome: outcome, isPage: isPage)
        VStack(alignment: .leading, spacing: 14) {
            ResultHead(finish: finish, thread: thread, isPage: isPage)
            if !tiles.isEmpty { ShowStrip(shows: tiles, saves: false) }
            if !rows.isEmpty { VStack(spacing: 6) { ForEach(rows) { $0 } } }
            ForEach(finish.lines) { LineRow(line: $0, job: finish.job, thread: thread) }
            if !finish.next.isEmpty { NextRow(finish: finish, next: finish.next, thread: thread) }
            // 결과 화면에서는 아래의 한 줄이 말한다
            if !isPage, let closed = outcome?.closed?.text { Text(closed).type(.plain).foregroundStyle(CardInk.mute) }
            if foot.isShown { foot }
        }
        .padding(EdgeInsets(top: 17, leading: 18, bottom: foot.isShown ? 6 : 18, trailing: 18))
        .frame(maxWidth: .infinity, alignment: .leading)
        .askPlate(round: pick(16, 22))
        .accessibilityElement(children: .contain)
    }

    /// 카드에 바로 보일 것. 파일에만 이름이 적혀 있으면 옮겨 적는다.
    private var tiles: [Show] {
        finish.shows.filter { $0.kind != .file }.map { show in
            var show = show
            show.name = show.name ?? finish.files.first(where: show.holds)?.name
            return show
        }
    }

    /// 나머지는 파일 줄로. 위에 보인 것은 다시 적지 않는다.
    private var rows: [FileRow] {
        let tiles = tiles
        let files = finish.files.filter { file in !tiles.contains { $0.holds(file) } }.map { file in
            FileRow(icon: file.kind.icon(file.name), name: file.name, show: Show(file) ?? finish.shows.first { $0.holds(file) })
        }
        let rest = finish.shows.filter { show in show.kind == .file && !finish.files.contains(where: show.holds) }
        return files + rest.map { FileRow(icon: $0.kind.icon($0.name), name: $0.name ?? $0.caption ?? $0.kind.name, note: $0.name == nil ? nil : $0.caption, show: $0) }
    }
}

/// 결론 한 줄과 "…", 못 한 것.
private struct ResultHead: View {
    let finish: Finish
    let thread: Int?
    let isPage: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.openURL) private var link
    @Environment(\.ask) private var ask

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .top, spacing: Space.small) {
                title.foregroundStyle(Tone.strong).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                if !menu.allSatisfy(\.isEmpty) { dots }
            }
            if let missed = finish.missed {
                Text(say("못 한 것 · \(missed)")).type(.plain).foregroundStyle(CardInk.mute).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private var title: some View {
        let words = Text(finish.head ?? finish.title ?? say("끝났어요")).lineSpacing(5)
        #if os(macOS)
        return words.type(15.5, .semibold)
        #else
        return words.type(.ask)
        #endif
    }

    private var dots: some View {
        Menu { MenuLines(menu) } label: {
            Glyph(.dots, pick(13.5, 15), .medium).foregroundStyle(CardInk.mute).frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(say("더 보기"))
        .padding(.vertical, -12)
        .padding(.trailing, -13)
    }

    private var menu: [[MenuItem]] {
        let hand = NextHand(finish: finish, thread: thread, plop: plop, go: go, open: link, ask: ask)
        let size = plop.work.outcome(of: finish.job)?.size
        let look = isPage ? [] : [MenuItem(say("크게 보기")) { go(.result(finish.job)) }]
        return [
            finish.more.map { next in MenuItem(next.label) { hand(next) } },
            look + (size.map { size in [MenuItem(say("바뀐 것 보기"), sub: size.line) { go(.changes(finish.job)) }] } ?? []),
        ]
    }
}

/// 만든 파일 한 줄. 누르면 크게 본다.
private struct FileRow: View, Identifiable {
    let icon: Icon
    let name: String
    /// 무엇인지 적은 말.
    var note: String?
    let show: Show?
    @Environment(\.go) private var go

    var id: String { show?.id ?? name }

    var body: some View {
        if let note {
            VStack(alignment: .leading, spacing: 7) {
                row
                Text(note).type(.sub).foregroundStyle(Tone.text).fixedSize(horizontal: false, vertical: true)
            }
        } else {
            row
        }
    }

    private var row: some View {
        Button { if let show { go(.show(show)) } } label: {
            HStack(spacing: 10) {
                Glyph(icon, pick(13.5, 15)).foregroundStyle(CardInk.mute).frame(width: 18)
                Text(name).type(.plain, .medium).foregroundStyle(Tone.strong).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 6)
                if show != nil { Glyph(.next, 10.5, .semibold).foregroundStyle(CardInk.dim) }
            }
            .padding(.horizontal, 14)
            .frame(minHeight: 44)
            .background(CardInk.fill, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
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

nonisolated extension Show.Kind {
    var icon: Icon {
        switch self {
        case .page: .page
        case .image, .pair: .photo
        case .video: .video
        case .audio: .wave
        case .pdf, .doc, .file: .text
        }
    }

    /// 표와 코드는 본체가 글이나 그냥 파일이라고 알리므로 이름의 끝을 보고 안다.
    func icon(_ name: String?) -> Icon {
        guard self == .file || self == .doc else { return icon }
        return switch name?.split(separator: ".").last?.lowercased() {
        case "csv", "tsv", "xlsx", "xls", "numbers": .table
        case "js", "ts", "css", "py", "swift", "sh", "json": .code
        default: icon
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
    /// 눌러 두고 본체의 답을 기다린다.
    @State private var isBusy = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let isHeld = line.state == .held
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: Space.small) {
                sign.frame(width: 14, height: 18)
                Text(line.text).type(.plain, isHeld ? .semibold : .regular, tight: true).foregroundStyle(isHeld ? Tone.strong : CardInk.mute)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.trailing, 16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if line.acts.count == 1 {
                    GlassButton(line.acts[0].label) { press(line.acts[0]) }.fixedSize()
                } else if let look {
                    GlassButton(look.name) { go(look.place) }.fixedSize()
                }
            }
            if let sub = line.line { Text(sub).type(.plain).foregroundStyle(CardInk.mute).fixedSize(horizontal: false, vertical: true).textSelection(.enabled) }
            if line.acts.count > 1 {
                // 버리는 것은 으뜸이 되지 않는다
                let lead = line.acts.first { $0.id != "drop" }?.id
                ActRow(items: line.acts.map { act in .init(id: act.id, label: act.label, role: act.id == lead ? .main : .side) { press(act) } }).padding(.top, 5)
            }
        }
        .opacity(isBusy ? 0.45 : 1)
        .allowsHitTesting(!isBusy)
        .animation(Move.small, value: isBusy)
        .onChange(of: line) { isBusy = false }
        .onChange(of: plop.word) { _, word in if word?.kind == .fault { isBusy = false } }
        .task(id: isBusy) {
            guard isBusy else { return }
            // 본체가 받았는데 줄이 그대로면 다시 누를 수 있어야 한다
            try? await Task.sleep(for: .seconds(8))
            if !Task.isCancelled { isBusy = false }
        }
    }

    @ViewBuilder private var sign: some View {
        switch line.state {
        case .landed: Glyph(.check, pick(11.5, 12.5), .semibold).foregroundStyle(CardInk.mute)
        case .held: PlopDesign.Mark.turn
        case .run: PlopDesign.Mark.running
        case .off: Circle().strokeBorder(CardInk.dim, lineWidth: 1.3).frame(width: 9, height: 9)
        }
    }

    /// 더 볼 것이 있는 줄: 올린 PR, 원본과 겹친 자리.
    private var look: (name: String, place: Place)? {
        guard Novel.review.isIn else { return nil }
        if line.id.hasPrefix("pr") { return (say("PR 보기"), .pull(job)) }
        return line.id.hasPrefix("merge") && line.state == .held ? (say("겹친 자리"), .clash(job)) : nil
    }

    private func press(_ act: Need.Act) {
        guard Press.take() else { return }
        isBusy = true
        plop.press(act, job: job, thread: thread)
    }
}

/// 결과에서 이어서 할 것. 누른 것은 잠기고 "보냈어요"로 바뀐다.
private struct NextRow: View {
    let finish: Finish
    let next: [Next]
    let thread: Int?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.openURL) private var link
    @Environment(\.ask) private var ask
    /// 보낸 것들. 보낸 것만 잠기고 나머지는 그대로 누를 수 있다.
    @State private var sent: Set<String> = []

    var body: some View {
        FlowRow(gap: Space.small, line: Space.small) {
            ForEach(next.prefix(3)) { next in
                let isSent = sent.contains(next.id)
                GlassButton(isSent ? say("보냈어요") : next.label) { press(next) }.disabled(isSent).opacity(isSent ? 0.5 : 1)
            }
        }
        // 본체가 받지 않았으면 다시 누를 수 있어야 한다
        .onChange(of: plop.word) { _, word in if word?.kind == .fault { sent = [] } }
    }

    private var hand: NextHand { NextHand(finish: finish, thread: thread, plop: plop, go: go, open: link, ask: ask) }

    private func press(_ next: Next) {
        guard Press.take() else { return }
        hand(next) { withAnimation(Move.small) { _ = sent.insert(next.id) } }
    }
}

/// 맨 아래 선과 걸린 시간·맡은 AI. 누르면 과정이 펼쳐진다. 결과 화면에서는 과정이 카드 밖에 있어 글만 남는다.
private struct ResultFoot: View {
    let finish: Finish
    let outcome: Outcome?
    let isPage: Bool
    @State private var open = false
    @Environment(\.unfold) private var unfold

    var isShown: Bool { finish.checking != nil || finish.foot != nil || opens }
    private var opens: Bool { !isPage && (finish.process != nil || !rest.isEmpty) }
    /// 카드에는 실리지 않았지만 끝난 일에 남아 있는 미리보기.
    private var rest: [Show] { finish.shows.isEmpty ? outcome?.shows.filter(\.isPicture) ?? [] : [] }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(CardInk.edge).frame(height: 1).accessibilityHidden(true)
            if let checking = finish.checking {
                HStack(spacing: Space.small) {
                    PlopDesign.Mark.running.frame(width: 14, height: 18)
                    Text(checking).type(.aside).foregroundStyle(CardInk.mute)
                }
                .frame(minHeight: 44)
            } else {
                line
                if open { inside.padding(.bottom, 10).transition(.opacity) }
            }
        }
    }

    private var line: some View {
        Button { unfold { open.toggle() } } label: {
            HStack(spacing: 5) {
                Spacer(minLength: 0)
                Text(finish.foot ?? say("과정 보기")).type(.aside).monospacedDigit()
                if opens { Glyph(.down, 10, .semibold).rotationEffect(.degrees(open ? 180 : 0)) }
            }
            .foregroundStyle(CardInk.mute)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .feel(open)
        .disabled(!opens)
        .accessibilityHint(opens ? say("어떻게 했는지 펼쳐요") : "")
    }

    private var inside: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !rest.isEmpty { ShowStrip(shows: rest, saves: false) }
            if let process = finish.process { ProcessFace(process: process, job: finish.job) }
        }
    }
}

extension Outcome.Size {
    /// "파일 2개 +7 −4"
    var line: String { say("파일 \(files)개 +\(added) −\(removed)") }
}
