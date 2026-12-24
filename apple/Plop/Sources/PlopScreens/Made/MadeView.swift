import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 만든 것: plop 이 만든 문서, 그림, 화면을 한데 모아 본다.
public struct MadeView: View {
    private let project: String?
    @AppStorage("made.look") private var look = MadeLook.wall
    @State private var part = MadePart.all
    @State private var word = ""
    @State private var isFinding = false
    @State private var isTyping = false
    @State private var all: [MadeItem] = []
    @State private var shown: [MadeItem] = []
    /// 앞의 것을 가져오는 중.
    @State private var isTurning = false
    @Environment(Plop.self) private var plop

    /// project 가 있으면 그 프로젝트의 것만.
    public init(in project: String? = nil) { self.project = project }

    public var body: some View {
        Leaf(project.map { say("\($0) · 만든 것") } ?? say("만든 것")) {
            Column {
                if all.isEmpty {
                    if plop.reach == .joining && plop.work.outcomes.isEmpty || isTurning { SkeletonRows() } else { none }
                } else {
                    if isFinding { find }
                    if kinds > 1, all.count > 8 { Chooser($part, MadePart.front.map { Choice($0, $0.name) }) }
                    list.id(part).transition(.opacity)
                    older
                }
            }
            .rises(when: project != nil)
            .slideRoom()
            .animation(.timingCurve(0.32, 0.72, 0, 1, duration: 0.32), value: part)
            .bottomBar { AskBar(project: project) }
        } tail: {
            if !all.isEmpty { BarMenu(.dots, say("더 보기")) { acts } }
        }
        .onChange(of: plop.work.outcomes, initial: true) { fill() }
        .onChange(of: plop.work.older) { fill() }
        // 요즘 결과에 만든 것이 적으면 앞의 것으로 첫 화면을 채운다
        .task(id: plop.work.outcomes.isEmpty) { await turn(until: { all.count >= 12 }) }
        .onChange(of: part) { sift() }
        .onChange(of: word) { sift() }
    }

    private var acts: [[MenuItem]] {
        [[
            MenuItem(say("찾기"), .search) { (isFinding, isTyping) = (true, true) },
            look == .wall ? MenuItem(say("줄로 보기"), .steps) { look = .lines } : MenuItem(say("그림으로 보기"), .grid) { look = .wall },
        ]] + rare
    }

    /// 드물게 만드는 종류. 위의 탭에는 없고 여기서 고른다.
    private var rare: [[MenuItem]] {
        let kinds = [(MadePart.film, Icon.play), (.file, .file)].filter { kind in all.contains { kind.0.holds($0) } }
        return kinds.isEmpty ? [] : [kinds.map { kind, icon in
            MenuItem(part == kind ? say("모두 보기") : say("\(kind.name)만 보기"), icon) { part = part == kind ? .all : kind }
        }]
    }

    /// 만든 것에 든 종류의 수. 하나뿐이면 고를 일이 없다.
    private var kinds: Int { MadePart.front.dropFirst().count { part in all.contains { part.holds($0) } } }

    private var find: some View {
        HStack(spacing: Space.small) {
            Field($word, say("이름이나 프로젝트로 찾기"), .search, focus: $isTyping)
            WordButton(say("닫기")) { (word, isFinding, isTyping) = ("", false, false) }
        }
        .padding(.bottom, Space.medium)
    }

    @ViewBuilder private var list: some View {
        if shown.isEmpty {
            Blank(word.isEmpty ? part.none : say("“\(word)”에 맞는 것이 없어요"), word.isEmpty ? part.icon : .search)
        } else if look == .wall {
            MadeWall(items: shown).padding(.top, 22)
        } else {
            VStack(spacing: 0) { ForEach(shown) { MadeRow(item: $0) } }
                .padding(.horizontal, pick(-10, -12)).padding(.top, 10)
        }
    }

    /// 본체는 요즘 결과 서른 개만 보내 준다. 그보다 앞의 것은 누를 때 가져온다.
    @ViewBuilder private var older: some View {
        if Novel.older.isIn, plop.work.hasOlder {
            WordButton(isTurning ? say("가져오는 중") : say("더 오래된 것")) {
                let now = shown.count
                Task { await turn(until: { shown.count > now }) }
            }
            .disabled(isTurning)
            .frame(maxWidth: .infinity, minHeight: Extent.touch)
            .padding(.top, 20)
        }
    }

    /// 바라는 만큼 보일 때까지 앞으로 넘긴다. 만든 것이 드물어도 한 번에 스무 묶음까지만 본다.
    private func turn(until isEnough: () -> Bool) async {
        guard !isTurning, plop.work.hasOlder, !isEnough() else { return }
        isTurning = true
        defer { isTurning = false }
        for _ in 0..<20 where plop.work.hasOlder && !isEnough() && !Task.isCancelled {
            guard await plop.turnBack() else { return }
            fill()
        }
    }

    private func fill() {
        all = MadeItem.all(plop.work.outcomes + plop.work.older, in: project)
        sift()
    }

    private func sift() {
        let sift = Sift(word)
        shown = all.filter { item in part.holds(item) && (sift?.finds(Sift.Hay(item.name, item.outcome.title, item.outcome.project)) ?? true) }
    }

    private var none: some View {
        Blank(say("아직 만든 것이 없어요"), .copies, sub: say("plop 이 만든 문서·그림·화면이 여기에 모여요")).padding(.top, pick(0, 18))
    }
}

enum MadeLook: String { case wall, lines }

enum MadePart: String, CaseIterable {
    case all, text, picture, web, film, file

    /// 위의 탭에 두는 것.
    static let front: [MadePart] = [.all, .text, .picture, .web]

    var name: String {
        switch self {
        case .all: say("전체")
        case .text: say("문서")
        case .picture: say("그림")
        case .web: say("화면")
        case .film: say("영상")
        case .file: say("파일")
        }
    }

    /// 이 종류로 만든 것이 하나도 없을 때.
    var none: String {
        switch self {
        case .all: say("아직 만든 것이 없어요")
        case .text: say("문서는 아직 없어요")
        case .picture: say("그림은 아직 없어요")
        case .web: say("화면은 아직 없어요")
        case .film: say("영상은 아직 없어요")
        case .file: say("파일은 아직 없어요")
        }
    }

    var icon: Icon {
        switch self {
        case .all: .made
        case .text: Show.Kind.doc.icon
        case .picture: Show.Kind.image.icon
        case .web: Show.Kind.page.icon
        case .film: Show.Kind.video.icon
        case .file: Show.Kind.file.icon
        }
    }

    func holds(_ item: MadeItem) -> Bool {
        switch self {
        case .all: true
        case .web: item.kind == .page
        case .text: item.kind == .doc || item.kind == .pdf || item.isTable
        case .picture: item.kind == .image || item.kind == .pair
        case .film: item.kind == .video || item.kind == .audio
        case .file: item.kind == .file && !item.isTable
        }
    }
}

extension Outcome {
    /// 남은 것이 있는 결과인가. 말로만 끝난 일은 만든 것이 아니다.
    var isMade: Bool { thumb != nil || file?.media != nil }

    /// 가장 앞에 둘 것. 만든 파일이 있으면 그 파일이고, 없으면 첫 그림이다.
    public var lead: Show? { file.flatMap(Show.init) ?? shows.first }
}

/// 만든 것 하나. 결과 하나에서 가장 앞에 둘 것으로 보인다.
struct MadeItem: Identifiable, Equatable {
    let outcome: Outcome
    let show: Show
    var id: Int { outcome.id }
    var name: String { outcome.file == nil ? outcome.title : show.name ?? outcome.file?.name ?? outcome.title }
    /// 파일이 없는 결과와 글을 담은 파일은 글로 본다.
    var kind: Show.Kind { outcome.file == nil || show.kind == .file && Self.papers.contains(ending) ? .doc : show.kind }
    private var ending: String { ((outcome.file?.name ?? "") as NSString).pathExtension.lowercased() }
    private static let papers: Set = ["", "md", "markdown", "txt", "doc", "docx", "rtf"]
    var isTable: Bool { kind.icon(show.title) == .table }

    /// 새것부터. 같은 일을 여러 번 고쳤으면 마지막 것만 남긴다.
    static func all(_ outcomes: [Outcome], in project: String?) -> [MadeItem] {
        var seen: Set<Int> = []
        return outcomes.compactMap { outcome in
            guard project == nil || outcome.project == project, outcome.isMade else { return nil }
            if let job = outcome.job, !seen.insert(job).inserted { return nil }
            guard var show = outcome.lead else { return nil }
            if show.thumb == nil { show.thumb = outcome.thumb }
            return MadeItem(outcome: outcome, show: show)
        }
    }
}

/// 만든 것에 하는 것. 격자와 줄이 같다.
struct MadeMenu: ViewModifier {
    let item: MadeItem
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    func body(content: Content) -> some View {
        content.heldMenu { groups }
    }

    private var groups: [[MenuItem]] {
        // Mac 은 줄을 누르면 곁에 결과와 "이어서 부탁하기"가 있다
        let job = isMac ? nil : item.outcome.job
        return [
            (job.map { job in [MenuItem(say("결과 보기"), .result) { go(.result(job)) }] } ?? [])
                + [MenuItem(say("바로 열기"), .widen) { go(.show(item.show)) }],
            (job.map { job in
                [
                    MenuItem(say("이어서 고치기"), .rename) {
                        plop.pens[.job(job)].isTyping = true
                        go(.result(job))
                    },
                ]
            } ?? []) + [
                MenuItem(say("다른 앱으로 보내기"), .share) { Task { await Sender.send(item.show, plop) } },
                MenuItem(say("저장"), .update) { Task { await Sender.save(item.show, plop) } },
            ],
        ]
    }
}
