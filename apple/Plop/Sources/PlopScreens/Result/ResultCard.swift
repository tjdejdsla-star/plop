import PlopData
import PlopDesign
import PlopStore
import PlopText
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
            let isPicking = isPage && outcome?.drafts != nil
            if !tiles.isEmpty, !isPicking { ShowStrip(shows: tiles) }
            if !finish.preview.isEmpty, !isPage { preview }
            if !rows.isEmpty, !isPicking { VStack(spacing: 6) { ForEach(rows) { $0 } } }
            ForEach(finish.lines) { LineRow(line: $0, job: finish.job, thread: thread) }
            // 시안이 바로 아래에 펼쳐져 있으면 그것을 보러 가는 단추는 군더더기다
            let next = isPicking ? finish.next.filter { if case .check = $0.act { false } else { true } } : finish.next
            if !next.isEmpty { NextRow(finish: finish, next: next, thread: thread) }
            if let closed = outcome?.closed?.text { Text(closed).type(.plain).foregroundStyle(CardInk.mute) }
            if foot.isShown { foot }
        }
        .padding(EdgeInsets(top: 17, leading: 18, bottom: foot.isShown ? 6 : 18, trailing: 18))
        .frame(maxWidth: .infinity, alignment: .leading)
        .askPlate(round: pick(16, 22))
        .accessibilityElement(children: .contain)
    }

    /// 카드에 바로 보일 것. 파일에만 이름이 적혀 있으면 옮겨 적는다. 문서는 아래 파일 줄에 놓인다.
    private var tiles: [Show] {
        finish.shows.filter { $0.isPicture && $0.kind != .pdf }.map { show in
            var show = show
            show.name = show.name ?? finish.files.first(where: show.holds)?.name
            return show
        }
    }

    /// 그림이 없는 것과 파일은 줄로. 위에 그림으로 보인 것은 다시 적지 않는다.
    private var rows: [FileRow] {
        let tiles = tiles
        let files = finish.files.filter { file in !tiles.contains { $0.holds(file) } }.map { file in
            FileRow(icon: file.kind.icon(file.name), name: file.name, show: Show(file) ?? finish.shows.first { $0.holds(file) })
        }
        let rest = finish.shows.filter { show in
            // 글은 결과 화면에 펼쳐지고, 카드에는 첫 줄들이 보인다
            !tiles.contains { $0.id == show.id } && !finish.files.contains(where: show.holds) && !(show.kind == .doc && (isPage || !finish.preview.isEmpty))
        }
        return files + rest.map { FileRow(icon: $0.kind.icon($0.name), name: $0.name ?? $0.caption ?? $0.kind.name, show: $0) }
    }

    private var preview: some View {
        let text = finish.preview.joined(separator: "\n")
        return Snippet(Writing(Commas.table(text) ?? text), lines: 8) {
            go(finish.shows.first { $0.kind == .doc }.map(Place.show) ?? .result(finish.job))
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(EdgeInsets(top: 12, leading: 14, bottom: 12, trailing: 14))
        .background(CardInk.fill, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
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
    @State private var more = false
    @State private var other = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .top, spacing: Space.small) {
                Text(finish.head ?? finish.title ?? say("끝났어요")).type(.ask).foregroundStyle(Tone.strong).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                if !menu.allSatisfy(\.isEmpty) { dots }
            }
            if let missed = finish.missed {
                Text(say("못 한 것 · \(missed)")).type(.plain).foregroundStyle(CardInk.mute).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .popup($other) { RetryMenu(job: finish.job) }
    }

    private var dots: some View {
        Button { more.toggle() } label: {
            Glyph(.dots, pick(13.5, 15), .medium).foregroundStyle(CardInk.mute).frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(say("더 보기"))
        .padding(.vertical, -12)
        .padding(.trailing, -13)
        .popup($more) { MenuList(menu) }
    }

    private var menu: [[MenuItem]] {
        let hand = NextHand(finish: finish, thread: thread, plop: plop, go: go, open: link, other: $other)
        let size = plop.work.outcome(of: finish.job)?.size
        let look = isPage ? [] : [MenuItem(say("크게 보기"), .widen) { go(.result(finish.job)) }]
        return (!Novel.menus.isIn ? [] : [
            look + (size.map { size in [MenuItem(say("바뀐 것 보기"), .text, sub: size.line) { go(.changes(finish.job)) }] } ?? []),
        ]) + [
            finish.more.map { next in MenuItem(next.label, Novel.menus.isIn ? next.act.icon : nil) { _ = hand(next) } },
        ]
    }
}

/// 만든 파일 한 줄. 누르면 크게 본다.
private struct FileRow: View, Identifiable {
    let icon: Icon
    let name: String
    let show: Show?
    @Environment(\.go) private var go

    var id: String { show?.id ?? name }

    var body: some View {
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
        case .page: .web
        case .image, .pair: .photo
        case .video: .film
        case .audio: .wave
        case .pdf: .rich
        case .doc: .text
        case .file: .file
        }
    }

    /// 표와 글은 본체가 그냥 파일이라고 알리므로 이름의 끝을 보고 안다.
    func icon(_ name: String?) -> Icon {
        guard self == .file else { return icon }
        return switch name?.split(separator: ".").last?.lowercased() {
        case "xlsx", "xls", "numbers": .table
        case "docx", "doc", "rtf": .text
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
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let isHeld = line.state == .held
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: Space.small) {
                sign.frame(width: 14, height: 18)
                Text(line.text).type(.plain, isHeld ? .semibold : .regular).foregroundStyle(isHeld ? Tone.strong : CardInk.mute)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if line.acts.count == 1 {
                    GlassButton(line.acts[0].label) { press(line.acts[0]) }.fixedSize()
                } else if let look {
                    GlassButton(look.name) { go(look.place) }.fixedSize()
                }
            }
            if let sub = line.line { Text(sub).type(.plain).foregroundStyle(CardInk.mute).fixedSize(horizontal: false, vertical: true).textSelection(.enabled) }
            if line.acts.count > 1 {
                ActRow(items: line.acts.enumerated().map { i, act in
                    .init(id: act.id, label: act.label, role: i == 0 ? .main : act.isOnce ? .near : .side) { press(act) }
                }).padding(.top, 5)
            }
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
        FlowRow(gap: Space.small, line: Space.small) {
            ForEach(next.prefix(3)) { next in
                GlassButton(sent == next.id ? say("보냈어요") : next.label) { press(next) }.opacity(sent == next.id ? 0.5 : 1)
            }
        }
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

/// 맨 아래 선과 걸린 시간·맡은 AI. 누르면 과정이 펼쳐진다. 결과 화면에서는 과정이 카드 밖에 있어 글만 남는다.
private struct ResultFoot: View {
    let finish: Finish
    let outcome: Outcome?
    let isPage: Bool
    @State private var open = false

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
        Button { withAnimation(Move.small) { open.toggle() } } label: {
            HStack(spacing: 5) {
                Spacer(minLength: 0)
                Text(finish.foot ?? say("과정 보기")).type(.aside)
                if opens { Glyph(.down, 10, .semibold).rotationEffect(.degrees(open ? 180 : 0)) }
            }
            .foregroundStyle(CardInk.mute)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!opens)
        .accessibilityHint(opens ? say("어떻게 했는지 펼쳐요") : "")
    }

    private var inside: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !rest.isEmpty { ShowStrip(shows: rest) }
            if let process = finish.process { ProcessFace(process: process) }
        }
    }
}

extension Outcome.Size {
    /// "파일 2개 +7 −4"
    var line: String { say("파일 \(files)개 +\(added) −\(removed)") }
}
