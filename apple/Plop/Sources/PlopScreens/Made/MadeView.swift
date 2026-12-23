import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 만든 것: plop 이 만든 웹 화면, 글, 그림, 영상, 파일을 한데 모아 본다.
public struct MadeView: View {
    private let project: String?
    @AppStorage("made.look") private var look = MadeLook.grid
    @State private var part = MadePart.all
    @State private var word = ""
    @State private var all: [MadeItem] = []
    @State private var shown: [MadeItem] = []
    /// 앞의 것을 가져오는 중.
    @State private var isTurning = false
    @Environment(Plop.self) private var plop

    /// project 가 있으면 그 프로젝트의 것만.
    public init(in project: String? = nil) { self.project = project }

    public var body: some View {
        Leaf(say("만든 것"), kicker: project) {
            if plop.reach == .joining && plop.work.outcomes.isEmpty || isTurning && all.isEmpty {
                LinesWait()
            } else if all.isEmpty {
                none
            } else {
                list.topBar { head }
            }
        } tail: {
            if !all.isEmpty {
                BarButton(look == .grid ? .steps : .grid, look == .grid ? say("줄로 보기") : say("격자로 보기")) { look = look == .grid ? .lines : .grid }
            }
        }
        .onChange(of: plop.work.outcomes, initial: true) { fill() }
        .onChange(of: plop.work.older) { fill() }
        // 요즘 결과에 만든 것이 적으면 앞의 것으로 첫 화면을 채운다
        .task(id: plop.work.outcomes.isEmpty) { await turn(until: { all.count >= 12 }) }
        .onChange(of: part) { sift() }
        .onChange(of: word) { sift() }
    }

    /// 갈래가 하나뿐이면 고를 것이 없다.
    @ViewBuilder private var head: some View {
        let parts = MadePart.allCases.filter { part in part == .all || all.contains { part.holds($0.show.kind) } }
        if parts.count > 2 {
            Chooser($part, parts.map { Choice($0, $0.name) })
                .frame(maxWidth: Extent.home, alignment: .leading)
                .padding(.horizontal, Space.side)
                .padding(.vertical, 6)
        }
    }

    @ViewBuilder private var list: some View {
        let field = Field($word, say("이름이나 프로젝트로 찾기"), .search)
        let nothing = Blank(say("“\(word)”에 맞는 것이 없어요"), .search)
        if look == .grid {
            Column(gap: Space.medium) {
                field
                LazyVGrid(columns: [GridItem(.adaptive(minimum: pick(210, 160)), spacing: Space.medium, alignment: .top)], alignment: .leading, spacing: Space.large) {
                    ForEach(shown) { MadeCell(item: $0, names: project == nil) }
                }
                if shown.isEmpty { nothing }
                older
            }
        } else {
            Lines {
                field.padding(.horizontal, Space.tight).padding(.bottom, Space.small)
                ForEach(shown) { MadeRow(item: $0, names: project == nil) }
                if shown.isEmpty { nothing }
                older.padding(.top, Space.small)
            }
        }
    }

    /// 본체는 요즘 결과 서른 개만 보내 준다. 그보다 앞의 것은 누를 때 가져온다.
    @ViewBuilder private var older: some View {
        if plop.work.hasOlder {
            GlassButton(isTurning ? say("가져오는 중") : say("더 오래된 것")) {
                let now = shown.count
                Task { await turn(until: { shown.count > now }) }
            }
            .disabled(isTurning)
            .frame(maxWidth: .infinity)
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
        shown = all.filter { item in part.holds(item.show.kind) && (sift?.finds(Sift.Hay(item.name, item.outcome.title, item.outcome.project)) ?? true) }
    }

    @Environment(\.go) private var go

    private var none: some View {
        Blank(say("아직 만든 것이 없어요"), .made, sub: say("plop 이 만든 웹 화면, 글, 그림, 영상이 여기에 모여요")) {
            GlassButton(say("만들어 달라고 하기"), .write, .main) { go(.newThread(project: project)) }
        }
        .frame(maxHeight: .infinity, alignment: .top)
    }
}

enum MadeLook: String { case grid, lines }

enum MadePart: String, CaseIterable {
    case all, web, text, picture, film, file

    var name: String {
        switch self {
        case .all: say("전체")
        case .web: say("웹 화면")
        case .text: say("글")
        case .picture: say("그림")
        case .film: say("영상")
        case .file: say("파일")
        }
    }

    func holds(_ kind: Show.Kind) -> Bool {
        switch self {
        case .all: true
        case .web: kind == .page
        case .text: kind == .doc || kind == .pdf
        case .picture: kind == .image || kind == .pair
        case .film: kind == .video || kind == .audio
        case .file: kind == .file
        }
    }
}

extension Outcome {
    /// 남은 것이 있는 결과인가. 말로만 끝난 일은 만든 것이 아니다.
    var isMade: Bool { !shows.isEmpty || file?.media != nil }
}

/// 만든 것 하나. 결과 하나에서 가장 앞에 둘 것으로 보인다.
struct MadeItem: Identifiable, Equatable {
    let outcome: Outcome
    let show: Show
    var id: Int { outcome.id }
    var name: String { show.name ?? outcome.file?.name ?? outcome.title }

    /// 새것부터. 같은 일을 여러 번 고쳤으면 마지막 것만 남긴다.
    static func all(_ outcomes: [Outcome], in project: String?) -> [MadeItem] {
        var seen: Set<Int> = []
        return outcomes.compactMap { outcome in
            guard project == nil || outcome.project == project, outcome.isMade else { return nil }
            if let job = outcome.job, !seen.insert(job).inserted { return nil }
            guard var show = outcome.shows.first ?? outcome.file.flatMap(Show.init) else { return nil }
            if show.thumb == nil { show.thumb = outcome.thumb }
            return MadeItem(outcome: outcome, show: show)
        }
    }
}

/// 격자의 한 칸: 첫 모습, 이름, 프로젝트.
private struct MadeCell: View {
    let item: MadeItem
    let names: Bool
    @Environment(\.go) private var go
    @State private var isLost = false

    var body: some View {
        Button { go(.show(item.show)) } label: {
            VStack(alignment: .leading, spacing: Space.small) {
                face
                VStack(alignment: .leading, spacing: 1) {
                    Text(item.name).type(.sub, .medium).foregroundStyle(Tone.strong).lineLimit(1).truncationMode(.middle)
                    Text(under).type(.sub).foregroundStyle(Tone.faint).lineLimit(1)
                }
                .padding(.horizontal, 2)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel("\(item.name), \(under)")
        .accessibilityHint(say("크게 봐요"))
        .modifier(MadeMenu(item: item))
    }

    /// 볼 그림이 없는 파일은 같은 크기의 자리에 갈래의 그림을 둔다. 격자가 들쭉날쭉하지 않는다.
    @ViewBuilder private var face: some View {
        if item.show.isPicture, !isLost {
            ShowFace(show: item.show, width: nil, height: pick(140, 120), isWide: false, isLost: $isLost)
        } else {
            Glyph(item.show.kind.icon, 30, .light).foregroundStyle(Tone.faint)
                .frame(maxWidth: .infinity)
                .frame(height: pick(140, 120))
                .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
        }
    }

    private var under: String { names ? item.outcome.project ?? item.outcome.title : item.outcome.title }
}

private struct MadeRow: View {
    let item: MadeItem
    let names: Bool
    @Environment(\.go) private var go

    var body: some View {
        Row(item.name, sub: names ? [item.outcome.project, item.outcome.title].compactMap(\.self).joined(separator: " · ") : item.outcome.title, action: { go(.show(item.show)) }) {
            MemoFace(icon: item.show.kind.icon, picture: item.show.isPicture ? Poster.address(item.show, wide: false) : nil)
        } tail: {
            EmptyView()
        }
        .modifier(MadeMenu(item: item))
    }
}

/// 만든 것에 하는 것. 격자와 줄이 같다.
private struct MadeMenu: ViewModifier {
    let item: MadeItem
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    func body(content: Content) -> some View {
        content.heldMenu { groups }
    }

    private var groups: [[MenuItem]] {
        let job = item.outcome.job
        return [
            [MenuItem(say("크게 보기"), .widen) { go(.show(item.show)) }]
                + (job.map { job in
                    [
                        MenuItem(say("결과 보기"), .text) { go(.result(job)) },
                        MenuItem(say("이어서 고치기"), .rename) {
                            plop.pens[.job(job)].isTyping = true
                            go(.result(job))
                        },
                    ]
                } ?? []),
            [
                MenuItem(say("다른 앱으로 보내기"), .share) { Task { await Sender.send(item.show, plop) } },
                MenuItem(say("저장"), .update) { Task { await Sender.save(item.show, plop) } },
            ],
        ]
    }
}
